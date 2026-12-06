/**
 * The game screen: HUD panels around the map. It only talks to a `GameSession` and to the
 * `MapViewController`; all text comes from the translator, all numbers from the engine.
 */
import { CanvasMapRenderer, PLAYER_COLORS } from './canvas-renderer';
import { emblem, interstellarIcon, odysseyIcon, resourceIcon } from './art';
import { svgPoints } from './building-shapes';
import { soundForTurn, type SoundName } from './audio';
import { DepositKind, Light, Terrain, type Tile } from './core';
import { byId, h, put, svg, type Child } from './dom';
import { describeEvent, isLogged, severity, summarizeTurn } from './events';
import type { MessageKey, Translator } from './i18n';
import { MapViewController } from './map-view';
import {
  ASI_PLAYER_ID,
  ASTROBIOLOGY_PILLAR_KEYS,
  BUILDING_KEYS,
  LIFE_SUPPORT_KEYS,
  NODE_KEYS,
  RESOURCE_KEYS,
  SATELLITE_KEYS,
  type BuildingKey,
  type CeresHazardKey,
  type CommsSourceMsg,
  type EuropaCycleKey,
  type GameEvent,
  type NodeKey,
  type Order,
  type PlayerViewMsg,
  type ResourceKey,
  type RelationKey,
  type RulesMsg,
  type SatelliteKey,
  type Stock,
  type SurfaceLayerKey,
  type TurnResolvedMsg,
} from './protocol';
import { EngineError } from './core-game';
import type { GameSession, SessionStatus } from './session';
import type { Settings } from './settings';
import {
  budgetAfter,
  buildTurns,
  ceresGoals,
  ceresMapFromView,
  ceresOverlayFromView,
  covers,
  europaGoals,
  europaMapFromView,
  europaOverlayFromView,
  goalStatuses,
  launchCapacity,
  layerAlerts,
  mapFromView,
  marsGoals,
  marsMapFromView,
  marsOverlayFromView,
  nodeUsage,
  orderCost,
  overlayFromView,
  ownStructures,
  plutoGoals,
  plutoMapFromView,
  plutoOverlayFromView,
  projectedCeresNet,
  projectedEuropaNet,
  projectedMarsNet,
  projectedNet,
  projectedTitanNet,
  titanGoals,
  titanMapFromView,
  titanOverlayFromView,
} from './view-model';
import type { MapData } from './core';

const TERRAIN_KEYS: Record<Terrain, MessageKey> = {
  [Terrain.Plain]: 'terrain.plain',
  [Terrain.Highland]: 'terrain.highland',
  [Terrain.CraterFloor]: 'terrain.crater_floor',
  [Terrain.CraterRim]: 'terrain.crater_rim',
  [Terrain.Peak]: 'terrain.peak',
  [Terrain.HydrocarbonSea]: 'terrain.hydrocarbon_sea',
  [Terrain.ChaosIce]: 'terrain.chaos_ice',
  [Terrain.NitrogenGlacier]: 'terrain.nitrogen_glacier',
};
const LIGHT_KEYS: Record<Light, MessageKey> = {
  [Light.Variable]: 'light.variable',
  [Light.EternalLight]: 'light.eternal_light',
  [Light.PermanentShadow]: 'light.permanent_shadow',
  [Light.DenseHaze]: 'light.dense_haze',
  [Light.DimSolar]: 'light.dim_solar',
  [Light.JovianDim]: 'light.jovian_dim',
  [Light.DeepFreeze]: 'light.deep_freeze',
};
const DEPOSIT_KEYS: Record<DepositKind, MessageKey> = {
  [DepositKind.WaterIce]: 'deposit.water_ice',
  [DepositKind.Helium3]: 'deposit.helium3',
  [DepositKind.Minerals]: 'deposit.minerals',
  [DepositKind.Geothermal]: 'deposit.geothermal',
  [DepositKind.HydrocarbonLake]: 'deposit.hydrocarbon_lake',
  [DepositKind.TholinDunes]: 'deposit.tholin_dunes',
  [DepositKind.CryoVent]: 'deposit.cryo_vent',
  [DepositKind.BrineFacula]: 'deposit.brine_facula',
  [DepositKind.OrganicClay]: 'deposit.organic_clay',
  [DepositKind.LineaeCrack]: 'deposit.lineae_crack',
  [DepositKind.PlumeVent]: 'deposit.plume_vent',
  [DepositKind.NitrogenIce]: 'deposit.nitrogen_ice',
  [DepositKind.DeepTholin]: 'deposit.deep_tholin',
  [DepositKind.CryoCaldera]: 'deposit.cryo_caldera',
};

const LOG_TURNS = 12;

export interface GameScreenHooks {
  /** Called after every resolved turn (autosave). Failures are shown, never fatal. */
  onTurnResolved(session: GameSession): Promise<void>;
  /** Called after every render with what a tutorial may observe. */
  onUpdate?(view: PlayerViewMsg, draft: readonly Order[], kindSelected: boolean): void;
  /** Plays a sound effect (a no-op unless the player enabled sound). */
  onSound?(name: SoundName): void;
  /** Called whenever the active planetary surface layer changes. */
  onLayerChange?(layer: SurfaceLayerKey): void;
  /** Opens the lazily loaded 3D orbit view. */
  onOpenOrbit(view: PlayerViewMsg): void;
}

interface LogTurn {
  turn: number;
  events: GameEvent[];
}

export class GameScreen {
  private session: GameSession | undefined;
  private rules: RulesMsg | undefined;
  private view: PlayerViewMsg | undefined;
  private map: MapData | undefined;
  private draft: Order[] = [];
  private redoStack: Order[] = [];
  private kind: BuildingKey | null = null;
  private sites: [number, number][] = [];
  private selected: { q: number; r: number } | null = null;
  private log: LogTurn[] = [];
  private busy = false;
  private pings: { q: number; r: number; owner: number; until: number }[] = [];
  private net: SessionStatus | undefined;
  private netTimer: ReturnType<typeof setInterval> | undefined;
  private layer: SurfaceLayerKey = 'moon';
  private lastReportedLayer: SurfaceLayerKey | undefined;
  private launchNode: NodeKey = 'l1';
  private launchKind: SatelliteKey = 'solar_shade';
  private readonly mapView: MapViewController;
  private readonly hoverTip: HTMLElement;
  private hoverTile: Tile | null = null;

  constructor(
    private tr: Translator,
    private readonly hooks: GameScreenHooks,
  ) {
    this.mapView = new MapViewController(byId('map'), new CanvasMapRenderer(), {
      onHover: (tile) => {
        this.hoverTile = tile;
        this.renderHoverTip();
      },
      onSelect: (tile) => this.onSelectTile(tile),
    });
    this.hoverTip = h('div', { class: 'hover-tip', role: 'tooltip' });
    this.hoverTip.hidden = true;
    byId('map').append(this.hoverTip);
    byId('map').addEventListener('keydown', this.onKey);
    byId('end-turn').addEventListener('click', () => void this.endTurn());
    byId('clear-orders').addEventListener('click', () => {
      this.draft = [];
      this.redoStack = [];
      void this.selectKind(this.kind);
    });
    byId('rotate-left').addEventListener('click', () => this.mapView.rotate(-1));
    byId('rotate-right').addEventListener('click', () => this.mapView.rotate(1));
    byId('undo-order').addEventListener('click', () => this.undo());
    byId('redo-order').addEventListener('click', () => this.redo());
    document.addEventListener('keydown', this.onShortcut);
  }

  /** Applies the camera and surface display preferences. */
  setMapOptions(options: Pick<Settings, 'perspective' | 'grid' | 'terrainTextures'>): void {
    this.mapView.setPerspective(options.perspective);
    this.mapView.setGrid(options.grid);
    this.mapView.setTerrainTextures(options.terrainTextures);
  }

  setTranslator(tr: Translator): void {
    this.tr = tr;
    this.renderAll();
  }

  get currentView(): PlayerViewMsg | undefined {
    return this.view;
  }

  /** Attaches a session (new or loaded) and shows its current state. */
  async start(session: GameSession, restoredLog?: LogTurn[]): Promise<void> {
    this.session?.close();
    clearInterval(this.netTimer);
    this.net = undefined;
    this.session = session;
    session.onPush?.((res) => void this.onPushed(res));
    this.pings = [];
    session.onPing?.((from, q, r) => {
      this.pings.push({ q, r, owner: from, until: Date.now() + 6000 });
      this.hooks.onSound?.('ping');
      this.renderAll();
    });
    session.onStatus?.((st) => {
      this.net = st;
      this.renderNet();
    });
    this.netTimer = setInterval(() => {
      this.renderNet();
      const live = this.pings.filter((p) => p.until > Date.now());
      if (live.length !== this.pings.length) {
        this.pings = live;
        this.renderAll();
      }
    }, 1000);
    this.rules = await session.rules();
    this.draft = [];
    this.kind = null;
    this.sites = [];
    this.selected = null;
    this.layer = 'moon';
    this.lastReportedLayer = undefined;
    this.log = restoredLog ?? [];
    await this.refresh(true);
    if (this.view?.victory_mode === 'titan_scenario' && this.view.titan !== null) {
      this.layer = 'titan';
      this.map = this.currentMap(this.view);
      this.mapView.setMap(this.map);
      const colony = this.view.titan.colonies.find((c) => c.owner === this.view?.viewer);
      if (colony) {
        this.selected = { q: colony.q, r: colony.r };
        this.mapView.centerOn(colony.q, colony.r, 3.2);
      }
      this.renderAll();
      return;
    }
    if (this.view?.victory_mode === 'pluto_scenario' && this.view.outer_surfaces?.pluto) {
      this.layer = 'pluto';
      this.map = this.currentMap(this.view);
      this.mapView.setMap(this.map);
      const colony = this.view.outer_surfaces.pluto.colonies.find(
        (c) => c.owner === this.view?.viewer,
      );
      if (colony) {
        this.selected = { q: colony.q, r: colony.r };
        this.mapView.centerOn(colony.q, colony.r, 3.2);
      }
      this.renderAll();
      return;
    }
    if (this.view?.victory_mode === 'europa_scenario' && this.view.outer_surfaces?.europa) {
      this.layer = 'europa';
      this.map = this.currentMap(this.view);
      this.mapView.setMap(this.map);
      const colony = this.view.outer_surfaces.europa.colonies.find(
        (c) => c.owner === this.view?.viewer,
      );
      if (colony) {
        this.selected = { q: colony.q, r: colony.r };
        this.mapView.centerOn(colony.q, colony.r, 3.2);
      }
      this.renderAll();
      return;
    }
    if (this.view?.victory_mode === 'ceres_scenario' && this.view.outer_surfaces?.ceres) {
      this.layer = 'ceres';
      this.map = this.currentMap(this.view);
      this.mapView.setMap(this.map);
      const colony = this.view.outer_surfaces.ceres.colonies.find(
        (c) => c.owner === this.view?.viewer,
      );
      if (colony) {
        this.selected = { q: colony.q, r: colony.r };
        this.mapView.centerOn(colony.q, colony.r, 3.2);
      }
      this.renderAll();
      return;
    }
    if (this.view?.victory_mode === 'mars_scenario' && this.view.mars !== null) {
      this.layer = 'mars';
      this.map = this.currentMap(this.view);
      this.mapView.setMap(this.map);
      const colony = this.view.mars.colonies.find((c) => c.owner === this.view?.viewer);
      if (colony) {
        this.selected = { q: colony.q, r: colony.r };
        this.mapView.centerOn(colony.q, colony.r, 3.2);
      }
      this.renderAll();
      return;
    }
    // Start the keyboard cursor on the player's own base.
    const base = this.view?.structures.find(
      (x) => x.owner === this.view?.viewer && x.kind === 'base',
    );
    if (base) {
      this.selected = { q: base.q, r: base.r };
      this.renderAll();
    }
  }

  private availableLayers(v: PlayerViewMsg): SurfaceLayerKey[] {
    const layers: SurfaceLayerKey[] = ['moon'];
    if (v.mars !== null) layers.push('mars');
    if (v.outer_surfaces?.ceres) layers.push('ceres');
    if (v.outer_surfaces?.europa) layers.push('europa');
    if (v.titan !== null) layers.push('titan');
    if (v.outer_surfaces?.pluto) layers.push('pluto');
    return layers;
  }

  private activeLayer(v: PlayerViewMsg): SurfaceLayerKey {
    if (this.layer === 'titan' && v.titan !== null) return 'titan';
    if (this.layer === 'pluto' && v.outer_surfaces?.pluto) return 'pluto';
    if (this.layer === 'europa' && v.outer_surfaces?.europa) return 'europa';
    if (this.layer === 'ceres' && v.outer_surfaces?.ceres) return 'ceres';
    if (this.layer === 'mars' && v.mars !== null) return 'mars';
    return 'moon';
  }

  private selectLayer(next: SurfaceLayerKey): void {
    if (!this.view || next === this.activeLayer(this.view)) return;
    this.layer = next;
    this.selected = null;
    void this.selectKind(null).then(() => {
      if (this.view) this.map = this.currentMap(this.view);
      if (this.map) this.mapView.setMap(this.map);
      this.renderAll();
    });
  }

  private toggleLayer(): void {
    if (!this.view) return;
    const avail = this.availableLayers(this.view);
    if (avail.length <= 1) return;
    const cur = this.activeLayer(this.view);
    this.selectLayer(avail[(avail.indexOf(cur) + 1) % avail.length] ?? 'moon');
  }

  /** A turn resolved without this player pressing End turn (timer, or caught up after a reconnect). */
  private async onPushed(res: TurnResolvedMsg): Promise<void> {
    if (!this.session) return;
    const mine = (res.events[String(this.session.seat)] ?? []).filter(isLogged);
    this.log.unshift({ turn: res.resolved, events: mine });
    this.log = this.log.slice(0, LOG_TURNS);
    this.draft = [];
    this.hooks.onSound?.(
      soundForTurn(
        mine.map((e) => e.type),
        mine.map(severity),
      ),
    );
    try {
      await this.refresh(false);
      await this.hooks.onTurnResolved(this.session);
    } catch (e) {
      this.showEngineError(e);
    }
  }

  private renderNet(): void {
    const box = byId('net-status');
    const st = this.net;
    if (!st) {
      box.textContent = '';
      return;
    }
    const parts: string[] = [];
    if (st.connection !== 'open') parts.push(this.tr.t('net.reconnecting'));
    else if (!st.hostOnline) parts.push(this.tr.t('net.host_offline'));
    else if (st.waiting !== null && st.waiting > 0)
      parts.push(this.tr.t('net.waiting', { count: st.waiting }));
    if (st.deadline !== null) {
      const left = Math.max(0, Math.round((st.deadline - Date.now()) / 1000));
      const time =
        left >= 3600
          ? `${Math.floor(left / 3600)}h ${Math.floor((left % 3600) / 60)}m`
          : `${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`;
      parts.push(this.tr.t('net.deadline', { time }));
    }
    box.textContent = parts.join(' · ');
  }

  showBanner(key: MessageKey | undefined, tone: 'error' | 'ok' = 'error'): void {
    const box = byId('banner');
    box.hidden = key === undefined;
    box.textContent = key === undefined ? '' : this.tr.t(key);
    box.className = tone === 'error' ? 'banner error' : 'banner ok';
  }

  showEngineError(e: unknown): void {
    if (e instanceof EngineError) this.showBanner(`error.${e.code}`);
    else this.showBanner('error.engine.unexpected');
  }

  // ---- data flow -------------------------------------------------------

  /** The map of the layer on screen (falls back to the Moon if Mars/Ceres/Europa/Titan is not available). */
  private currentMap(v: PlayerViewMsg): MapData {
    if (this.layer === 'titan') {
      const titan = titanMapFromView(v);
      if (titan) return titan;
      this.layer = 'moon';
    }
    if (this.layer === 'pluto') {
      const pluto = plutoMapFromView(v);
      if (pluto) return pluto;
    }
    if (this.layer === 'europa') {
      const europa = europaMapFromView(v);
      if (europa) return europa;
      this.layer = 'moon';
    }
    if (this.layer === 'ceres') {
      const ceres = ceresMapFromView(v);
      if (ceres) return ceres;
      this.layer = 'moon';
    }
    if (this.layer === 'mars') {
      const mars = marsMapFromView(v);
      if (mars) return mars;
      this.layer = 'moon';
    }
    return mapFromView(v);
  }

  private async refresh(refit: boolean): Promise<void> {
    if (!this.session) return;
    this.view = await this.session.view();
    this.map = this.currentMap(this.view);
    if (refit) {
      this.mapView.setMap(this.map);
      const base = this.view.structures.find(
        (x) => x.owner === this.view?.viewer && x.kind === 'base',
      );
      if (base) this.mapView.centerOn(base.q, base.r, 3.2);
    }
    const layer = this.activeLayer(this.view);
    this.sites = this.kind
      ? await this.session.validSites(this.kind, layer === 'moon' ? undefined : layer)
      : [];
    this.renderAll();
  }

  private async endTurn(): Promise<void> {
    if (!this.session || this.busy) return;
    this.busy = true;
    this.renderTurnBar();
    try {
      const res = await this.session.endTurn(this.draft);
      const mine = (res.events[String(this.session.seat)] ?? []).filter(isLogged);
      this.log.unshift({ turn: res.resolved, events: mine });
      this.log = this.log.slice(0, LOG_TURNS);
      this.draft = [];
      this.redoStack = [];
      this.showBanner(undefined);
      this.hooks.onSound?.(
        soundForTurn(
          mine.map((e) => e.type),
          mine.map(severity),
        ),
      );
      await this.refresh(false);
      await this.hooks.onTurnResolved(this.session);
    } catch (e) {
      this.showEngineError(e);
    } finally {
      this.busy = false;
      this.renderTurnBar();
    }
  }

  // ---- interaction -----------------------------------------------------

  private onSelectTile(tile: Tile | null): void {
    if (!tile || !this.view || !this.rules) return;
    const here = { q: tile.q, r: tile.r };
    if (this.kind && this.sites.some(([q, r]) => q === tile.q && r === tile.r)) {
      this.queueBuild(this.kind, tile.q, tile.r);
      return;
    }
    this.selected = here;
    this.renderAll();
  }

  private queueBuild(kind: BuildingKey, q: number, r: number): void {
    if (!this.view || !this.rules) return;
    const layer = this.activeLayer(this.view);
    const already = this.draft.some((o) =>
      layer === 'ceres' || layer === 'europa' || layer === 'pluto'
        ? o.type === 'build_surface' && o.layer === layer && o.q === q && o.r === r
        : o.type ===
            (layer === 'titan' ? 'build_titan' : layer === 'mars' ? 'build_mars' : 'build') &&
          o.q === q &&
          o.r === r,
    );
    if (already) return;
    const order: Order =
      layer === 'ceres' || layer === 'europa' || layer === 'pluto'
        ? { type: 'build_surface', layer, kind, q, r }
        : layer === 'titan'
          ? { type: 'build_titan', kind, q, r }
          : layer === 'mars'
            ? { type: 'build_mars', kind, q, r }
            : { type: 'build', kind, q, r };
    if (
      !covers(
        budgetAfter(this.view, this.rules, this.draft),
        orderCost(this.view, this.rules, order),
      )
    ) {
      this.showBanner('build.cannot_afford');
      return;
    }
    this.showBanner(undefined);
    this.draft.push(order);
    this.redoStack = [];
    this.hooks.onSound?.('build');
    this.selected = { q, r };
    // Taken hexes are no longer offered.
    this.sites = this.sites.filter(([sq, sr]) => !(sq === q && sr === r));
    this.renderAll();
  }

  private queue(order: Order): void {
    if (!this.view || !this.rules) return;
    if (
      !covers(
        budgetAfter(this.view, this.rules, this.draft),
        orderCost(this.view, this.rules, order),
      )
    ) {
      this.showBanner('build.cannot_afford');
      return;
    }
    this.showBanner(undefined);
    this.draft.push(order);
    this.redoStack = [];
    this.renderAll();
  }

  private async selectKind(kind: BuildingKey | null): Promise<void> {
    const layer = this.view ? this.activeLayer(this.view) : this.layer;
    // Only a subset can be built on Mars, Ceres, Europa, or Titan (the rules table says which).
    if (layer === 'mars' && kind && !this.rules?.mars_buildable.includes(kind)) kind = null;
    if (layer === 'titan' && kind && !this.rules?.titan_buildable.includes(kind)) kind = null;
    if (layer === 'ceres' && kind && !this.rules?.ceres_buildable?.includes(kind)) kind = null;
    if (
      layer === 'pluto' &&
      kind &&
      !this.rules?.buildings.some((building) => building.kind === kind && building.pluto)
    )
      kind = null;
    if (layer === 'europa' && kind && !this.rules?.europa_buildable?.includes(kind)) kind = null;
    this.kind = kind;
    this.sites =
      kind && this.session
        ? await this.session.validSites(kind, layer === 'moon' ? undefined : layer)
        : [];
    this.sites = this.sites.filter(
      ([q, r]) =>
        !this.draft.some((o) =>
          layer === 'ceres' || layer === 'europa' || layer === 'pluto'
            ? o.type === 'build_surface' && o.layer === layer && o.q === q && o.r === r
            : o.type ===
                (layer === 'titan' ? 'build_titan' : layer === 'mars' ? 'build_mars' : 'build') &&
              o.q === q &&
              o.r === r,
        ),
    );
    this.renderAll();
  }

  /** Removes the last queued order (it can be brought back with redo). */
  undo(): void {
    const o = this.draft.pop();
    if (o) this.redoStack.push(o);
    void this.selectKind(this.kind);
  }

  redo(): void {
    const o = this.redoStack.pop();
    if (!o || !this.view || !this.rules) return;
    if (
      !covers(budgetAfter(this.view, this.rules, this.draft), orderCost(this.view, this.rules, o))
    ) {
      this.showBanner('build.cannot_afford');
      return;
    }
    this.draft.push(o);
    void this.selectKind(this.kind);
  }

  /** Global shortcuts; ignored while typing in a field or while a dialog is open. */
  private readonly onShortcut = (e: KeyboardEvent): void => {
    const t = e.target as HTMLElement | null;
    if (t && ['INPUT', 'SELECT', 'TEXTAREA'].includes(t.tagName)) return;
    if (document.querySelector('dialog[open]')) return;
    const mod = e.ctrlKey || e.metaKey;
    if (mod && e.key.toLowerCase() === 'z' && !e.shiftKey) {
      e.preventDefault();
      this.undo();
    } else if (
      mod &&
      (e.key.toLowerCase() === 'y' || (e.key.toLowerCase() === 'z' && e.shiftKey))
    ) {
      e.preventDefault();
      this.redo();
    } else if (mod && e.key === 'Enter') {
      e.preventDefault();
      void this.endTurn();
    } else if (e.key === '?') {
      byId<HTMLDialogElement>('help-dialog').showModal();
    } else if (!mod && !e.altKey && e.key.toLowerCase() === 'q') {
      this.mapView.rotate(-1);
    } else if (!mod && !e.altKey && e.key.toLowerCase() === 'e') {
      this.mapView.rotate(1);
    } else if (!mod && !e.altKey && e.key.toLowerCase() === 'm') {
      this.toggleLayer();
    }
  };

  private readonly onKey = (e: KeyboardEvent): void => {
    if (!this.map) return;
    const cur = this.selected ?? { q: 0, r: 0 };
    let next: { q: number; r: number } | undefined;
    // Arrows follow the screen, so they still make sense after the view is rotated.
    const arrow = {
      ArrowRight: 'right',
      ArrowLeft: 'left',
      ArrowUp: 'up',
      ArrowDown: 'down',
    } as const;
    const key = arrow[e.key as keyof typeof arrow];
    if (key) {
      const d = this.mapView.stepFor(key, e.shiftKey);
      next = { q: cur.q + d.q, r: cur.r + d.r };
    } else if (e.key === 'Enter' || e.key === ' ') {
      const tile = this.mapView.tileAt(cur.q, cur.r);
      if (tile) this.onSelectTile(tile);
      e.preventDefault();
      return;
    } else if (e.key === 'Escape') {
      void this.selectKind(null);
      return;
    } else {
      return;
    }
    e.preventDefault();
    if (this.mapView.tileAt(next.q, next.r)) {
      this.selected = next;
      this.renderAll();
    }
  };

  // ---- rendering ---------------------------------------------------------

  private renderAll(): void {
    const v = this.view;
    const rules = this.rules;
    if (!v || !rules || !this.map) return;
    const layer = this.activeLayer(v);
    if (layer !== this.lastReportedLayer) {
      this.lastReportedLayer = layer;
      this.hooks.onLayerChange?.(layer);
    }
    this.mapView.setLayer(
      layer,
      layer === 'mars' && v.mars ? v.mars.dust_level : 'clear',
      layer === 'titan' && v.titan ? v.titan.weather : 'haze',
      layer === 'ceres' && v.outer_surfaces?.ceres
        ? (v.outer_surfaces.ceres.hazard_key as CeresHazardKey)
        : 'calm',
      layer === 'europa' && v.outer_surfaces?.europa
        ? (v.outer_surfaces.europa.hazard_key as EuropaCycleKey)
        : 'quiet_tide',
      layer === 'pluto' && v.outer_surfaces?.pluto?.hazard_key === 'atmo_freeze_out',
    );
    this.renderLayerBar(v);
    const draftView = {
      orders: this.draft,
      selected: this.selected,
      highlights: this.sites,
      pings: this.pings.filter((p) => p.until > Date.now()),
    };
    this.mapView.updateMap(
      this.map,
      layer === 'pluto'
        ? plutoOverlayFromView(v, this.map, draftView)
        : layer === 'europa'
          ? europaOverlayFromView(v, this.map, draftView)
          : layer === 'ceres'
            ? ceresOverlayFromView(v, this.map, draftView)
            : layer === 'titan'
              ? titanOverlayFromView(v, this.map, draftView)
              : layer === 'mars'
                ? marsOverlayFromView(v, this.map, draftView)
                : overlayFromView(v, this.map, draftView),
    );
    this.renderTurnBar();
    this.renderBanners(v);
    this.renderColony(v, rules);
    this.renderAsi(v, rules);
    this.renderGoals(v, rules);
    this.renderRivals(v);
    this.renderDiplomacy(v, rules);
    this.renderClimate(v);
    this.renderBuild(v, rules);
    this.renderHex(v, rules);
    this.renderOrbit(v, rules);
    this.renderDraft(v, rules);
    this.renderLog(v);
    this.renderLegend();
    this.renderHoverTip();
    this.hooks.onUpdate?.(v, this.draft, this.kind !== null);
  }

  private name(id: number): string {
    if (id === ASI_PLAYER_ID) return this.tr.t('player.asi');
    return id === this.view?.viewer
      ? this.tr.t('player.you')
      : this.tr.t('player.name', { n: id + 1 });
  }

  private commsSourceName(src: CommsSourceMsg): string {
    if (src.kind === 'earth') return this.tr.t('asi.source_earth');
    return this.tr.t('asi.source_captured_base', {
      player: this.name(src.origin),
      layer: this.tr.t(`layer.${src.layer}`),
    });
  }

  private fmtStock(stock: Stock): string {
    const parts = RESOURCE_KEYS.filter((k) => stock[k] !== 0).map(
      (k) => `${this.tr.number(stock[k])} ${this.tr.t(`resource.${k}`)}`,
    );
    return parts.length > 0 ? parts.join(', ') : this.tr.t('build.none');
  }

  private signed(n: number): string {
    return n > 0 ? `+${this.tr.number(n)}` : this.tr.number(n);
  }

  private renderLayerBar(v: PlayerViewMsg): void {
    const bar = byId('layer-bar');
    const avail = this.availableLayers(v);
    bar.hidden = avail.length <= 1;
    if (bar.hidden) return;
    const cur = this.activeLayer(v);
    const alerts = layerAlerts(v, this.log[0]?.events ?? []);
    const tabs = avail.map((l) => {
      const badges =
        l === cur
          ? []
          : alerts[l].map((a) =>
              h('span', { class: `layer-badge layer-badge-${a}` }, this.tr.t(`layer.badge.${a}`)),
            );
      return h(
        'button',
        {
          type: 'button',
          class: l === cur ? 'layer-btn active' : 'layer-btn secondary',
          'aria-pressed': String(l === cur),
          onclick: () => this.selectLayer(l),
        },
        this.tr.t(`layer.${l}`),
        ...badges,
      );
    });
    tabs.push(
      h(
        'button',
        {
          type: 'button',
          class: 'layer-btn secondary',
          onclick: () => this.hooks.onOpenOrbit(v),
        },
        this.tr.t('layer.orbit'),
      ),
    );
    put(byId('layer-tabs'), ...tabs);
    byId('layer-hint').textContent =
      cur === 'mars'
        ? this.tr.t('layer.mars_hint')
        : cur === 'ceres'
          ? this.tr.t('layer.ceres_hint')
          : cur === 'pluto'
            ? this.tr.t('layer.pluto_hint')
            : cur === 'europa'
              ? this.tr.t('layer.europa_hint')
              : cur === 'titan'
                ? this.tr.t('layer.titan_hint')
                : '';
  }

  private renderTurnBar(): void {
    const v = this.view;
    byId('turn-label').textContent = v ? this.tr.t('turn.label', { turn: v.turn }) : '';
    const end = byId<HTMLButtonElement>('end-turn');
    end.disabled = this.busy || !v;
    end.textContent = this.busy
      ? this.net
        ? this.tr.t('net.waiting_resolve')
        : this.tr.t('turn.working')
      : this.tr.t('turn.end');
    byId('pending').textContent = this.tr.t('turn.pending', { count: this.draft.length });
    byId<HTMLButtonElement>('clear-orders').disabled = this.draft.length === 0 || this.busy;
    byId('clear-orders').textContent = this.tr.t('turn.clear');
    for (const [id, key] of [
      ['rotate-left', 'map.rotate_left'],
      ['rotate-right', 'map.rotate_right'],
    ] as const) {
      const b = byId(id);
      b.setAttribute('aria-label', this.tr.t(key));
      b.title = this.tr.t(key);
    }
    const undo = byId<HTMLButtonElement>('undo-order');
    undo.textContent = this.tr.t('turn.undo');
    undo.disabled = this.draft.length === 0 || this.busy;
    const redo = byId<HTMLButtonElement>('redo-order');
    redo.textContent = this.tr.t('turn.redo');
    redo.disabled = this.redoStack.length === 0 || this.busy;
  }

  private renderBanners(v: PlayerViewMsg): void {
    const box = byId('victory');
    box.className = 'banner ok';
    if (v.asi?.phase === 'total_defeat') {
      box.className = 'banner bad';
      box.hidden = false;
      put(
        box,
        h('strong', {}, this.tr.t('victory.asi_total_defeat_title')),
        h('span', {}, ` ${this.tr.t('victory.asi_total_defeat_body')}`),
      );
      return;
    }
    const asiWinners = v.asi_winners ?? [];
    if (asiWinners.length > 0 && v.victory_mode === 'asi_crisis') {
      box.hidden = false;
      const winners = new Intl.ListFormat(this.tr.locale).format(
        asiWinners.map((id) => this.name(id)),
      );
      const body =
        asiWinners.length === 1 ? 'victory.asi_crisis_body' : 'victory.asi_crisis_shared';
      put(
        box,
        h('strong', {}, this.tr.t('victory.asi_crisis_title')),
        h('span', {}, ` ${this.tr.t(body, { winner: winners })}`),
      );
      return;
    }
    const plutoWinners = v.outer_winners?.pluto ?? [];
    if (plutoWinners.length > 0) {
      box.hidden = false;
      put(
        box,
        interstellarIcon('beyond_the_solar_system'),
        h('strong', {}, this.tr.t('victory.pluto_title')),
        h('p', {}, this.tr.t('victory.pluto_body', { winner: this.name(plutoWinners[0] ?? 0) })),
        h('p', {}, this.tr.t('victory.astrobiology_verdict')),
      );
      return;
    }
    const ceresWinners = v.outer_winners?.ceres ?? [];
    const europaWinners = v.outer_winners?.europa ?? [];
    const wonCeres = ceresWinners.length > 0 && v.victory_mode === 'ceres_scenario';
    const wonEuropa = europaWinners.length > 0 && v.victory_mode === 'europa_scenario';
    const wonTitan = v.titan_winners.length > 0;
    const wonMars =
      v.mars_winners.length > 0 &&
      v.victory_mode !== 'grand_campaign' &&
      v.victory_mode !== 'solar_odyssey';
    const phase2Done = v.own.phase === 'phase2_complete' && v.victory_mode === 'grand_campaign';
    const phase1Done =
      v.own.phase === 'phase1_complete' &&
      v.victory_mode !== 'mars_scenario' &&
      v.victory_mode !== 'titan_scenario' &&
      v.victory_mode !== 'ceres_scenario' &&
      v.victory_mode !== 'europa_scenario' &&
      v.victory_mode !== 'asi_crisis';
    box.hidden = !wonCeres && !wonEuropa && !wonTitan && !wonMars && !phase2Done && !phase1Done;
    if (wonEuropa) {
      put(
        box,
        h('strong', {}, this.tr.t('victory.europa_title')),
        h(
          'span',
          {},
          ` ${this.tr.t('victory.europa_body', { winner: this.name(europaWinners[0] ?? 0) })}`,
        ),
      );
      return;
    }
    if (wonCeres) {
      put(
        box,
        h('strong', {}, this.tr.t('victory.ceres_title')),
        h(
          'span',
          {},
          ` ${this.tr.t('victory.ceres_body', { winner: this.name(ceresWinners[0] ?? 0) })}`,
        ),
      );
      return;
    }
    if (wonTitan) {
      put(
        box,
        h('strong', {}, this.tr.t('victory.titan_title')),
        h(
          'span',
          {},
          ` ${this.tr.t('victory.titan_body', { winner: this.name(v.titan_winners[0] ?? 0) })}`,
        ),
        v.titan_pioneers.includes(v.viewer) &&
          h('span', {}, ` ${this.tr.t('victory.saturnian_pioneer')}`),
      );
      return;
    }
    if (wonMars) {
      put(
        box,
        h('strong', {}, this.tr.t('victory.mars_title')),
        h(
          'span',
          {},
          ` ${this.tr.t('victory.mars_body', { winner: this.name(v.mars_winners[0] ?? 0) })}`,
        ),
      );
      return;
    }
    if (phase2Done) {
      put(
        box,
        h('strong', {}, this.tr.t('victory.phase2_title')),
        h('span', {}, ` ${this.tr.t('victory.phase2_body')}`),
        v.titan_pioneers.includes(v.viewer) &&
          h('span', {}, ` ${this.tr.t('victory.saturnian_pioneer')}`),
      );
      return;
    }
    put(
      box,
      !box.hidden && h('strong', {}, this.tr.t('victory.title')),
      !box.hidden && h('span', {}, ` ${this.tr.t('victory.body')}`),
      !box.hidden &&
        v.pioneers.includes(v.viewer) &&
        h('span', {}, ` ${this.tr.t('victory.pioneer')}`),
    );
  }

  private renderColony(v: PlayerViewMsg, rules: RulesMsg): void {
    const left = budgetAfter(v, rules, this.draft);
    const layer = this.activeLayer(v);
    const onMars = layer === 'mars';
    const onTitan = layer === 'titan';
    const onCeres = layer === 'ceres';
    const onEuropa = layer === 'europa';
    const moonNet = v.turn === 1 ? projectedNet(v, rules) : v.own.last_net;
    const marsNet = v.turn === 1 ? projectedMarsNet(v, rules) : v.own.mars_last_net;
    const titanNet = v.turn === 1 ? projectedTitanNet(v, rules) : v.own.titan_last_net;
    const ceresOwn = v.own.outer_surfaces?.ceres;
    const europaOwn = v.own.outer_surfaces?.europa;
    const plutoOwn = v.own.outer_surfaces?.pluto;
    const onPluto = layer === 'pluto';
    const ceresNet =
      v.turn === 1
        ? projectedCeresNet(v, rules)
        : (ceresOwn?.last_net ?? projectedCeresNet(v, rules));
    const europaNet =
      v.turn === 1
        ? projectedEuropaNet(v, rules)
        : (europaOwn?.last_net ?? projectedEuropaNet(v, rules));
    const showHydrocarbons =
      v.titan !== null ||
      v.own.stock.hydrocarbons !== 0 ||
      moonNet.hydrocarbons !== 0 ||
      left.hydrocarbons !== 0;
    const showBioData =
      v.outer_surfaces?.ceres !== undefined ||
      v.outer_surfaces?.europa !== undefined ||
      v.own.stock.bio_data !== 0 ||
      moonNet.bio_data !== 0 ||
      left.bio_data !== 0 ||
      v.own.astrobiology.unlocked_techs.length > 0;
    const keys = RESOURCE_KEYS.filter(
      (k) => (k !== 'hydrocarbons' || showHydrocarbons) && (k !== 'bio_data' || showBioData),
    );
    const rows = keys.map((k: ResourceKey) => {
      const isLife = (LIFE_SUPPORT_KEYS as readonly string[]).includes(k);
      const stockVal = !isLife
        ? v.own.stock[k]
        : onPluto && plutoOwn
          ? plutoOwn.life_stock[k]
          : onEuropa && europaOwn
            ? europaOwn.life_stock[k]
            : onCeres && ceresOwn
              ? ceresOwn.life_stock[k]
              : onTitan
                ? v.own.titan_life_stock[k]
                : onMars
                  ? v.own.mars_life_stock[k]
                  : v.own.stock[k];
      const net = !isLife
        ? moonNet[k]
        : onPluto && plutoOwn
          ? plutoOwn.last_net[k]
          : onEuropa
            ? europaNet[k]
            : onCeres
              ? ceresNet[k]
              : onTitan
                ? titanNet[k]
                : onMars
                  ? marsNet[k]
                  : moonNet[k];
      const deficit = isLife && net < 0;
      const draftLeft = !isLife
        ? left[k]
        : onPluto && plutoOwn
          ? plutoOwn.life_stock[k]
          : onEuropa && europaOwn
            ? europaOwn.life_stock[k]
            : onCeres && ceresOwn
              ? ceresOwn.life_stock[k]
              : onTitan
                ? v.own.titan_life_stock[k]
                : onMars
                  ? v.own.mars_life_stock[k]
                  : left[k];
      return h(
        'tr',
        { class: deficit ? 'deficit' : '' },
        h('th', { scope: 'row' }, resourceIcon(k), ' ', this.tr.t(`resource.${k}`)),
        h('td', { class: 'num' }, this.tr.number(stockVal)),
        h(
          'td',
          { class: 'num' },
          this.signed(net),
          deficit && h('span', { class: 'tag' }, ` ${this.tr.t('colony.deficit')}`),
        ),
        this.draft.length > 0 ? h('td', { class: 'num muted' }, this.tr.number(draftLeft)) : null,
      );
    });
    put(
      byId('panel-colony'),
      h('h2', {}, this.tr.t('panel.colony')),
      h(
        'p',
        { class: 'muted' },
        emblem(v.own.superpower),
        ` ${this.tr.t(`superpower.${v.own.superpower}.name`)} · ${this.tr.t(`phase.${v.own.phase}`)}`,
      ),
      onMars && h('p', { class: 'small muted' }, this.tr.t('colony.mars_life_support')),
      onCeres && h('p', { class: 'small muted' }, this.tr.t('colony.ceres_life_support')),
      onEuropa && h('p', { class: 'small muted' }, this.tr.t('colony.europa_life_support')),
      onPluto && h('p', { class: 'small muted' }, this.tr.t('colony.pluto_life_support')),
      onPluto &&
        plutoOwn?.in_shortage &&
        h('p', { class: 'error', role: 'alert' }, this.tr.t('colony.pluto_shortage')),
      onTitan && h('p', { class: 'small muted' }, this.tr.t('colony.titan_life_support')),
      v.own.in_shortage && h('p', { class: 'error', role: 'alert' }, this.tr.t('colony.shortage')),
      v.own.mars_in_shortage &&
        h('p', { class: 'error', role: 'alert' }, this.tr.t('colony.mars_shortage')),
      ceresOwn?.in_shortage &&
        h('p', { class: 'error', role: 'alert' }, this.tr.t('colony.ceres_shortage')),
      europaOwn?.in_shortage &&
        h('p', { class: 'error', role: 'alert' }, this.tr.t('colony.europa_shortage')),
      v.own.titan_in_shortage &&
        h('p', { class: 'error', role: 'alert' }, this.tr.t('colony.titan_shortage')),
      h(
        'table',
        { class: 'resources' },
        h(
          'thead',
          {},
          h(
            'tr',
            {},
            h('th', {}),
            h('th', { class: 'num' }, this.tr.t('colony.stock')),
            h('th', { class: 'num' }, this.tr.t('colony.net')),
            this.draft.length > 0 ? h('th', { class: 'num' }, '→') : null,
          ),
        ),
        h('tbody', {}, ...rows),
      ),
    );
  }

  private renderGoals(v: PlayerViewMsg, rules: RulesMsg): void {
    const items =
      v.victory_mode === 'mars_scenario' ||
      v.victory_mode === 'titan_scenario' ||
      v.victory_mode === 'ceres_scenario' ||
      v.victory_mode === 'europa_scenario'
        ? []
        : goalStatuses(v, rules).map((g) => {
            const done = g.doneTurn !== null;
            const detail = done
              ? this.tr.t('goal.done', { turn: g.doneTurn ?? 0 })
              : this.tr.t('goal.progress', { current: g.current, target: g.target });
            return h(
              'li',
              { class: done ? 'goal done' : 'goal' },
              h('span', { class: 'mark', 'aria-hidden': 'true' }, done ? '✔' : '○'),
              h(
                'div',
                {},
                h('strong', {}, this.tr.t(`goal.${g.key}.name`)),
                h('div', { class: 'muted small' }, this.tr.t(`goal.${g.key}.desc`)),
                h(
                  'div',
                  { class: 'small' },
                  detail,
                  g.sharePermille !== undefined &&
                    !done &&
                    ` · ${this.tr.t('goal.share', { percent: `${Math.round(g.sharePermille / 10)} %` })}`,
                ),
                h('progress', { max: g.target, value: done ? g.target : g.current }),
              ),
            );
          });
    if (
      v.victory_mode !== 'titan_scenario' &&
      v.victory_mode !== 'ceres_scenario' &&
      v.victory_mode !== 'europa_scenario'
    ) {
      for (const mg of marsGoals(v, rules)) {
        const done = mg.doneTurn !== null;
        items.push(
          h(
            'li',
            { class: done ? 'goal done' : 'goal' },
            h('span', { class: 'mark', 'aria-hidden': 'true' }, done ? '✔' : '○'),
            h(
              'div',
              {},
              h('strong', {}, this.tr.t(`mars_goal.${mg.key}.name`)),
              h('div', { class: 'muted small' }, this.tr.t(`mars_goal.${mg.key}.desc`)),
              h(
                'div',
                { class: 'small' },
                done
                  ? this.tr.t('goal.done', { turn: mg.doneTurn ?? 0 })
                  : this.tr.t('goal.progress', { current: mg.current, target: mg.target }),
              ),
              h('progress', { max: mg.target, value: done ? mg.target : mg.current }),
            ),
          ),
        );
      }
    }
    for (const cg of ceresGoals(v, rules)) {
      const done = cg.doneTurn !== null;
      items.push(
        h(
          'li',
          { class: done ? 'goal illustrated done' : 'goal illustrated' },
          h('span', { class: 'mark', 'aria-hidden': 'true' }, done ? '✔' : '○'),
          odysseyIcon(cg.key),
          h(
            'div',
            {},
            h('strong', {}, this.tr.t(`ceres_goal.${cg.key}.name`)),
            h('div', { class: 'muted small' }, this.tr.t(`ceres_goal.${cg.key}.desc`)),
            h(
              'div',
              { class: 'small' },
              done
                ? this.tr.t('goal.done', { turn: cg.doneTurn ?? 0 })
                : this.tr.t('goal.progress', { current: cg.current, target: cg.target }),
            ),
            h('progress', { max: cg.target, value: done ? cg.target : cg.current }),
          ),
        ),
      );
    }
    for (const eg of europaGoals(v, rules)) {
      const done = eg.doneTurn !== null;
      items.push(
        h(
          'li',
          { class: done ? 'goal illustrated done' : 'goal illustrated' },
          h('span', { class: 'mark', 'aria-hidden': 'true' }, done ? '✔' : '○'),
          odysseyIcon(eg.key),
          h(
            'div',
            {},
            h('strong', {}, this.tr.t(`europa_goal.${eg.key}.name`)),
            h('div', { class: 'muted small' }, this.tr.t(`europa_goal.${eg.key}.desc`)),
            h(
              'div',
              { class: 'small' },
              done
                ? this.tr.t('goal.done', { turn: eg.doneTurn ?? 0 })
                : this.tr.t('goal.progress', { current: eg.current, target: eg.target }),
            ),
            h('progress', { max: eg.target, value: done ? eg.target : eg.current }),
          ),
        ),
      );
    }
    for (const goal of plutoGoals(v, rules)) {
      const done = goal.doneTurn !== null;
      items.push(
        h(
          'li',
          { class: done ? 'goal illustrated done' : 'goal illustrated' },
          h('span', { class: 'mark', 'aria-hidden': 'true' }, done ? '✔' : '○'),
          interstellarIcon(goal.key),
          h(
            'div',
            {},
            h('strong', {}, this.tr.t(`pluto_goal.${goal.key}.name`)),
            h('div', { class: 'muted small' }, this.tr.t(`pluto_goal.${goal.key}.desc`)),
            h(
              'div',
              { class: 'small' },
              goal.doneTurn === null
                ? this.tr.t('goal.progress', { current: goal.current, target: goal.target })
                : this.tr.t('goal.done', { turn: goal.doneTurn }),
            ),
            h('progress', { max: goal.target, value: goal.current }),
          ),
        ),
      );
    }
    for (const tg of titanGoals(v, rules)) {
      const done = tg.doneTurn !== null;
      items.push(
        h(
          'li',
          { class: done ? 'goal done' : 'goal' },
          h('span', { class: 'mark', 'aria-hidden': 'true' }, done ? '✔' : '○'),
          h(
            'div',
            {},
            h('strong', {}, this.tr.t(`titan_goal.${tg.key}.name`)),
            h('div', { class: 'muted small' }, this.tr.t(`titan_goal.${tg.key}.desc`)),
            h(
              'div',
              { class: 'small' },
              done
                ? this.tr.t('goal.done', { turn: tg.doneTurn ?? 0 })
                : this.tr.t('goal.progress', { current: tg.current, target: tg.target }),
            ),
            h('progress', { max: tg.target, value: done ? tg.target : tg.current }),
          ),
        ),
      );
    }
    put(
      byId('panel-goals'),
      h('h2', {}, this.tr.t('panel.goals')),
      h('ul', { class: 'goals' }, ...items),
    );
  }

  private renderRivals(v: PlayerViewMsg): void {
    const items = v.rivals.map((r) => {
      const p1Count = Object.values(r.goals_done).filter((d) => d !== null).length;
      const p2Count = Object.values(r.mars_goals_done).filter((d) => d !== null).length;
      const p3Count = Object.values(r.titan_goals_done).filter((d) => d !== null).length;
      const ceresCount = Object.values(r.outer_goals_done?.ceres ?? {}).filter(
        (d) => d !== null,
      ).length;
      const europaCount = Object.values(r.outer_goals_done?.europa ?? {}).filter(
        (d) => d !== null,
      ).length;
      const onTitan =
        v.victory_mode === 'titan_scenario' ||
        r.phase === 'phase3' ||
        r.phase === 'phase3_complete';
      const onEuropa =
        !onTitan && (v.victory_mode === 'europa_scenario' || Boolean(r.outer_goals_done?.europa));
      const onCeres =
        !onTitan &&
        !onEuropa &&
        (v.victory_mode === 'ceres_scenario' || Boolean(r.outer_goals_done?.ceres));
      const onMars =
        !onTitan &&
        !onEuropa &&
        !onCeres &&
        (v.victory_mode === 'mars_scenario' ||
          r.phase === 'phase2' ||
          r.phase === 'phase2_complete');
      const ceresWinners = v.outer_winners?.ceres ?? [];
      const europaWinners = v.outer_winners?.europa ?? [];
      return h(
        'li',
        {},
        h('span', {
          class: 'swatch',
          style: `background:${PLAYER_COLORS[r.id % PLAYER_COLORS.length] ?? '#fff'}`,
          'aria-hidden': 'true',
        }),
        emblem(r.superpower, 18),
        ' ',
        `${this.name(r.id)} · ${this.tr.t(`superpower.${r.superpower}.name`)} · ${
          onTitan
            ? this.tr.t('rival.titan_goals', { count: p3Count })
            : onEuropa
              ? this.tr.t('rival.europa_goals', { count: europaCount })
              : onCeres
                ? this.tr.t('rival.ceres_goals', { count: ceresCount })
                : onMars
                  ? this.tr.t('rival.mars_goals', { count: p2Count })
                  : this.tr.t('rival.goals', { count: p1Count })
        }`,
        v.pioneers.includes(r.id) && h('strong', {}, ` · ${this.tr.t('rival.pioneer')}`),
        v.mars_winners.includes(r.id) && h('strong', {}, ` · ${this.tr.t('rival.mars_winner')}`),
        ceresWinners.includes(r.id) && h('strong', {}, ` · ${this.tr.t('rival.ceres_winner')}`),
        europaWinners.includes(r.id) && h('strong', {}, ` · ${this.tr.t('rival.europa_winner')}`),
        v.titan_pioneers.includes(r.id) &&
          h('strong', {}, ` · ${this.tr.t('rival.saturnian_pioneer')}`),
        v.titan_winners.includes(r.id) && h('strong', {}, ` · ${this.tr.t('rival.titan_winner')}`),
        r.asi_discovered && h('strong', {}, ` · ${this.tr.t('rival.asi_discovered')}`),
        r.eliminated && h('strong', {}, ` · ${this.tr.t('rival.eliminated')}`),
      );
    });
    put(
      byId('panel-rivals'),
      h('h2', {}, this.tr.t('panel.rivals')),
      h('ul', { class: 'plain' }, ...items),
    );
  }

  private renderDiplomacy(v: PlayerViewMsg, rules: RulesMsg): void {
    const relationOf = (team: number): RelationKey => {
      const [a, b] = v.team < team ? [v.team, team] : [team, v.team];
      return v.relations.find((r) => r.a === a && r.b === b)?.relation ?? 'peace';
    };
    const queued = (pred: (o: Order) => boolean): boolean => this.draft.some(pred);
    const rows = v.rivals.map((r) => {
      const mate = r.team === v.team;
      const rel = mate ? null : relationOf(r.team);
      const incoming = v.proposals.find((p) => p.from === r.team && p.to === v.team);
      const buttons: Child[] = [];
      const btn = (label: string, order: Order) =>
        h(
          'button',
          {
            type: 'button',
            class: 'secondary small',
            disabled: queued((o) => JSON.stringify(o) === JSON.stringify(order)),
            onclick: () => this.queue(order),
          },
          label,
        );
      if (mate) {
        buttons.push(
          btn(this.tr.t('diplomacy.gift', { amount: 50 }), {
            type: 'gift_credits',
            to: r.id,
            amount: 50,
          }),
        );
      } else {
        if (incoming) {
          buttons.push(
            btn(this.tr.t('diplomacy.accept', { kind: this.tr.t(`treaty.${incoming.kind}`) }), {
              type: 'accept_treaty',
              from: r.id,
            }),
          );
        }
        if (rel === 'peace') {
          buttons.push(
            btn(this.tr.t('diplomacy.propose_alliance'), {
              type: 'propose_treaty',
              to: r.id,
              kind: 'alliance',
            }),
          );
        }
        if (rel === 'war') {
          buttons.push(
            btn(this.tr.t('diplomacy.propose_peace'), {
              type: 'propose_treaty',
              to: r.id,
              kind: 'peace',
            }),
          );
        }
        if (rel !== 'war')
          buttons.push(btn(this.tr.t('diplomacy.declare_war'), { type: 'declare_war', on: r.id }));
        if (rel === 'war') {
          for (const s of v.satellites
            .filter((x) => x.owner === r.id && x.arrival_turn <= v.turn)
            .slice(0, 4)) {
            buttons.push(
              btn(
                this.tr.t('diplomacy.sabotage', {
                  satellite: this.tr.t(`satellite.${s.kind}.name`),
                  node: this.tr.t(`orbit.${s.node}.name`),
                }),
                { type: 'sabotage', satellite: s.id },
              ),
            );
          }
        }
      }
      return h(
        'li',
        {},
        h('strong', {}, this.name(r.id)),
        ` · ${this.tr.t('diplomacy.team', { team: r.team })} · `,
        mate ? this.tr.t('diplomacy.teammate') : this.tr.t(`relation.${rel ?? 'peace'}`),
        h('div', { class: 'buttons' }, ...buttons),
      );
    });
    put(
      byId('panel-diplomacy'),
      h('h2', {}, this.tr.t('panel.diplomacy')),
      v.rivals.length === 0 ? null : h('ul', { class: 'plain' }, ...rows),
      h('p', { class: 'small muted' }, this.tr.t('diplomacy.shared_vision')),
      h(
        'p',
        { class: 'small muted' },
        this.tr.t('diplomacy.sabotage_cost', { cost: this.fmtStock(rules.sabotage_cost) }),
      ),
    );
  }

  private renderClimate(v: PlayerViewMsg): void {
    const c = v.climate;
    const top = c.thresholds[c.thresholds.length - 1] ?? 1;
    const scale = top * 1.4;
    const pct = Math.min(100, (c.anomaly / scale) * 100);
    const next = c.thresholds.find((t) => c.anomaly < t);
    const ticks = c.thresholds.map((t) =>
      h('span', {
        class: 'tick',
        style: `left:${Math.min(100, (t / scale) * 100)}%`,
        'aria-hidden': 'true',
      }),
    );
    put(
      byId('panel-climate'),
      h('h2', {}, this.tr.t('panel.climate')),
      h(
        'div',
        {
          class: 'meter',
          role: 'img',
          'aria-label': this.tr.t('climate.anomaly', { value: c.anomaly }),
        },
        h('div', { class: 'fill', style: `width:${pct}%` }),
        ...ticks,
      ),
      h('p', {}, this.tr.t('climate.anomaly', { value: c.anomaly })),
      h('p', {}, this.tr.t('climate.level', { level: c.level })),
      c.penalty_permille > 0 &&
        h(
          'p',
          { class: 'error' },
          this.tr.t('climate.penalty', { percent: `${Math.round(c.penalty_permille / 10)} %` }),
        ),
      h(
        'p',
        { class: 'muted' },
        next === undefined
          ? this.tr.t('climate.max')
          : this.tr.t('climate.threshold', { value: next }),
      ),
      h(
        'p',
        { class: 'muted' },
        this.tr.t('climate.shade', { shade: v.own.shade, quota: v.own.quota }),
      ),
      v.mars && h('hr', {}),
      v.mars &&
        h(
          'div',
          {
            class: 'meter',
            role: 'img',
            'aria-label': this.tr.t('climate.mars_atmo', {
              value: v.mars.atmosphere,
              target: v.mars.atmo_global_target,
            }),
          },
          h('div', {
            class: 'fill',
            style: `width:${Math.min(100, (v.mars.atmosphere / Math.max(1, v.mars.atmo_global_target)) * 100)}%`,
          }),
        ),
      v.mars &&
        h(
          'p',
          {},
          this.tr.t('climate.mars_atmo', {
            value: v.mars.atmosphere,
            target: v.mars.atmo_global_target,
          }),
        ),
      v.mars &&
        h(
          'p',
          { class: v.mars.dust_level === 'clear' ? 'muted' : 'error' },
          v.mars.dust_turns_left > 0
            ? this.tr.t('climate.mars_dust_turns', {
                level: this.tr.t(`dust.${v.mars.dust_level}`),
                turns: v.mars.dust_turns_left,
              })
            : this.tr.t('climate.mars_dust', {
                level: this.tr.t(`dust.${v.mars.dust_level}`),
              }),
        ),
      v.titan && h('hr', {}),
      v.titan &&
        h(
          'div',
          {
            class: 'meter',
            role: 'img',
            'aria-label': this.tr.t('climate.titan_ocean', {
              value: v.titan.ocean_mapped,
              target: v.titan.ocean_global_target,
            }),
          },
          h('div', {
            class: 'fill titan',
            style: `width:${Math.min(100, (v.titan.ocean_mapped / Math.max(1, v.titan.ocean_global_target)) * 100)}%`,
          }),
        ),
      v.titan &&
        h(
          'p',
          {},
          this.tr.t('climate.titan_ocean', {
            value: v.titan.ocean_mapped,
            target: v.titan.ocean_global_target,
          }),
        ),
      v.titan &&
        h(
          'p',
          { class: v.titan.weather === 'cryo_squall' ? 'error' : 'muted' },
          v.titan.weather_turns_left > 0
            ? this.tr.t('climate.titan_weather_turns', {
                level: this.tr.t(`weather.${v.titan.weather}`),
                turns: v.titan.weather_turns_left,
              })
            : this.tr.t('climate.titan_weather', {
                level: this.tr.t(`weather.${v.titan.weather}`),
              }),
        ),
      v.outer_surfaces?.ceres && h('hr', {}),
      v.outer_surfaces?.ceres &&
        h(
          'div',
          {
            class: 'meter',
            role: 'img',
            'aria-label': this.tr.t('climate.ceres_prebiotic', {
              value: v.outer_surfaces.ceres.global_metric,
              target: v.outer_surfaces.ceres.global_target,
            }),
          },
          h('div', {
            class: 'fill ceres',
            style: `width:${Math.min(100, (v.outer_surfaces.ceres.global_metric / Math.max(1, v.outer_surfaces.ceres.global_target)) * 100)}%`,
          }),
        ),
      v.outer_surfaces?.ceres &&
        h(
          'p',
          {},
          this.tr.t('climate.ceres_prebiotic', {
            value: v.outer_surfaces.ceres.global_metric,
            target: v.outer_surfaces.ceres.global_target,
          }),
        ),
      v.outer_surfaces?.ceres &&
        h(
          'p',
          { class: v.outer_surfaces.ceres.hazard_key === 'calm' ? 'muted' : 'error' },
          v.outer_surfaces.ceres.hazard_turns_left > 0
            ? this.tr.t('climate.ceres_hazard_turns', {
                level: this.tr.t(`ceres_hazard.${v.outer_surfaces.ceres.hazard_key}` as MessageKey),
                turns: v.outer_surfaces.ceres.hazard_turns_left,
              })
            : this.tr.t('climate.ceres_hazard', {
                level: this.tr.t(`ceres_hazard.${v.outer_surfaces.ceres.hazard_key}` as MessageKey),
              }),
        ),
      v.outer_surfaces?.pluto &&
        h(
          'p',
          {},
          this.tr.t('climate.pluto_cycle', {
            level: this.tr.t(`pluto_cycle.${v.outer_surfaces.pluto.hazard_key}` as MessageKey),
            turns: v.outer_surfaces.pluto.hazard_turns_left,
          }),
        ),
      v.outer_surfaces?.europa && h('hr', {}),
      v.outer_surfaces?.europa &&
        h(
          'div',
          {
            class: 'meter',
            role: 'img',
            'aria-label': this.tr.t('climate.europa_ocean', {
              value: v.outer_surfaces.europa.global_metric,
              target: v.outer_surfaces.europa.global_target,
            }),
          },
          h('div', {
            class: 'fill europa',
            style: `width:${Math.min(100, (v.outer_surfaces.europa.global_metric / Math.max(1, v.outer_surfaces.europa.global_target)) * 100)}%`,
          }),
        ),
      v.outer_surfaces?.europa &&
        h(
          'p',
          {},
          this.tr.t('climate.europa_ocean', {
            value: v.outer_surfaces.europa.global_metric,
            target: v.outer_surfaces.europa.global_target,
          }),
        ),
      v.outer_surfaces?.europa &&
        h(
          'p',
          { class: v.outer_surfaces.europa.hazard_key === 'quiet_tide' ? 'muted' : 'error' },
          v.outer_surfaces.europa.hazard_turns_left > 0
            ? this.tr.t('climate.europa_cycle_turns', {
                level: this.tr.t(
                  `europa_cycle.${v.outer_surfaces.europa.hazard_key}` as MessageKey,
                ),
                turns: v.outer_surfaces.europa.hazard_turns_left,
              })
            : this.tr.t('climate.europa_cycle', {
                level: this.tr.t(
                  `europa_cycle.${v.outer_surfaces.europa.hazard_key}` as MessageKey,
                ),
              }),
        ),
    );
  }

  private buildingIcon(kind: BuildingKey): SVGElement {
    const points = svgPoints(kind);
    return svg(
      'svg',
      { width: '20', height: '20', viewBox: '0 0 20 20', 'aria-hidden': 'true', class: 'icon' },
      points
        ? svg('polygon', { points, fill: '#c8ccd8', stroke: '#0b0e16' })
        : svg('circle', { cx: '10', cy: '10', r: '8', fill: '#c8ccd8', stroke: '#0b0e16' }),
    );
  }

  private renderBuild(v: PlayerViewMsg, rules: RulesMsg): void {
    const left = budgetAfter(v, rules, this.draft);
    const layer = this.activeLayer(v);
    const kinds = BUILDING_KEYS.filter((k) => {
      if (k === 'base') return false;
      const rule = rules.buildings.find((b) => b.kind === k);
      if (rule?.asi_only && !v.asi?.enabled) return false;
      return rule ? Boolean(rule[layer === 'moon' ? 'lunar' : layer]) : false;
    });
    if (v.own.asi?.eliminated) {
      put(
        byId('panel-build'),
        h('h2', {}, this.tr.t('panel.build')),
        h('p', { class: 'error' }, this.tr.t('asi.eliminated_banner')),
      );
      return;
    }
    const buttons = kinds.map((k) => {
      const rule = rules.buildings.find((b) => b.kind === k);
      const sampleOrder: Order =
        layer === 'ceres' || layer === 'europa' || layer === 'pluto'
          ? { type: 'build_surface', layer, kind: k, q: 0, r: 0 }
          : layer === 'titan'
            ? { type: 'build_titan', kind: k, q: 0, r: 0 }
            : layer === 'mars'
              ? { type: 'build_mars', kind: k, q: 0, r: 0 }
              : { type: 'build', kind: k, q: 0, r: 0 };
      const cost = rule ? orderCost(v, rules, sampleOrder) : undefined;
      const can = cost ? covers(left, cost) : false;
      const active = this.kind === k;
      return h(
        'button',
        {
          type: 'button',
          class: `build-btn${active ? ' active' : ''}${can ? '' : ' unaffordable'}`,
          'aria-pressed': active,
          title: this.tr.t(`building.${k}.desc`),
          onclick: () => void this.selectKind(active ? null : k),
        },
        interstellarIcon(k) ?? odysseyIcon(k) ?? this.buildingIcon(k),
        h(
          'span',
          {},
          h('strong', {}, this.tr.t(`building.${k}.name`)),
          h(
            'span',
            { class: 'small muted' },
            cost
              ? ` ${this.fmtStock(cost)} · ${this.tr.t('build.turns', { turns: buildTurns(v, rules, k, layer) })}`
              : '',
          ),
        ),
      );
    });
    let hint: Child = h('p', { class: 'muted' }, this.tr.t('build.hint'));
    if (this.kind) {
      const rule = rules.buildings.find((b) => b.kind === this.kind);
      hint = h(
        'div',
        {},
        h('p', {}, this.tr.t(`building.${this.kind}.desc`)),
        rule &&
          h(
            'p',
            { class: 'small muted' },
            this.tr.t('build.output', { output: this.fmtStock(rule.output) }),
          ),
        rule &&
          h(
            'p',
            { class: 'small muted' },
            this.tr.t('build.upkeep', { upkeep: this.fmtStock(rule.upkeep) }),
          ),
        this.sites.length === 0 && h('p', { class: 'error' }, this.tr.t('build.no_site')),
        h(
          'button',
          { type: 'button', class: 'secondary', onclick: () => void this.selectKind(null) },
          this.tr.t('build.cancel'),
        ),
      );
    }
    put(
      byId('panel-build'),
      h('h2', {}, this.tr.t('panel.build')),
      h('div', { class: 'build-list' }, ...buttons),
      hint,
    );
  }

  /** What is on a hex: label/value rows plus the colony and structure found there (if any). */
  private tileFacts(v: PlayerViewMsg, tile: Tile) {
    const rows: [MessageKey, string][] = [
      ['info.terrain', this.tr.t(TERRAIN_KEYS[tile.terrain])],
      ['info.light', this.tr.t(LIGHT_KEYS[tile.light])],
      ['info.elevation_label', this.tr.t('info.elevation', { value: tile.elevation })],
      [
        'info.deposit',
        tile.deposit
          ? this.tr.t('info.deposit_value', {
              kind: this.tr.t(DEPOSIT_KEYS[tile.deposit.kind]),
              amount: tile.deposit.amount,
            })
          : this.tr.t('info.none'),
      ],
    ];
    const layer = this.activeLayer(v);
    const onMars = layer === 'mars';
    const onTitan = layer === 'titan';
    const outer = layer === 'ceres' || layer === 'europa' || layer === 'pluto' ? layer : undefined;
    const colony = outer
      ? v.outer_surfaces?.[outer]?.colonies.find((c) => c.q === tile.q && c.r === tile.r)
      : onTitan
        ? v.titan?.colonies.find((c) => c.q === tile.q && c.r === tile.r)
        : onMars
          ? v.mars?.colonies.find((c) => c.q === tile.q && c.r === tile.r)
          : undefined;
    const st = outer
      ? v.outer_surfaces?.[outer]?.structures.find((s) => s.q === tile.q && s.r === tile.r)
      : onTitan
        ? v.titan?.structures.find((s) => s.q === tile.q && s.r === tile.r)
        : onMars
          ? v.mars?.structures.find((s) => s.q === tile.q && s.r === tile.r)
          : v.structures.find((s) => s.q === tile.q && s.r === tile.r);
    if (colony) {
      rows.push(['info.structure', this.tr.t('info.colony', { owner: this.name(colony.owner) })]);
    }
    if (st) {
      rows.push([
        'info.structure',
        this.tr.t('info.structure_value', {
          kind: this.tr.t(`building.${st.kind}.name`),
          owner: this.name(st.owner),
        }) +
          (st.build_left > 0
            ? ` (${this.tr.t('info.under_construction', { turns: st.build_left })})`
            : ''),
      ]);
    }
    return { rows, colony, st, onMars, onTitan, outer };
  }

  /** The floating description of the hex under the mouse pointer (empty when none). */
  private renderHoverTip(): void {
    const v = this.view;
    // Re-read the tile: fog of war may have lifted since the pointer arrived.
    const tile = this.hoverTile
      ? (this.mapView.tileAt(this.hoverTile.q, this.hoverTile.r) ?? this.hoverTile)
      : null;
    if (!tile || !v) {
      this.hoverTip.hidden = true;
      return;
    }
    const children: Child[] = [h('strong', {}, this.tr.t('info.coords', { q: tile.q, r: tile.r }))];
    if (!tile.known) {
      children.push(h('p', { class: 'muted' }, this.tr.t('info.unexplored')));
    } else {
      const { rows } = this.tileFacts(v, tile);
      children.push(
        h(
          'dl',
          { class: 'info' },
          ...rows.flatMap(([k, val]) => [h('dt', {}, this.tr.t(k)), h('dd', {}, val)]),
        ),
      );
    }
    put(this.hoverTip, ...children);
    this.hoverTip.hidden = false;
  }

  private renderHex(v: PlayerViewMsg, rules: RulesMsg): void {
    const box = byId('panel-hex');
    const sel = this.selected;
    const tile = sel && this.map ? this.mapView.tileAt(sel.q, sel.r) : null;
    const children: Child[] = [h('h2', {}, this.tr.t('panel.hex'))];
    if (!sel || !tile) {
      children.push(h('p', { class: 'muted' }, this.tr.t('info.hint')));
      put(box, ...children);
      return;
    }
    children.push(h('p', {}, this.tr.t('info.coords', { q: sel.q, r: sel.r })));
    if (!tile.known) {
      children.push(h('p', { class: 'muted' }, this.tr.t('info.unexplored')));
    } else {
      const { rows, colony, st, onMars, onTitan, outer } = this.tileFacts(v, tile);
      children.push(
        h(
          'dl',
          { class: 'info' },
          ...rows.flatMap(([k, val]) => [h('dt', {}, this.tr.t(k)), h('dd', {}, val)]),
        ),
      );
      const demolishOrder: Order = outer
        ? { type: 'demolish_surface', layer: outer, q: sel.q, r: sel.r }
        : onTitan
          ? { type: 'demolish_titan', q: sel.q, r: sel.r }
          : onMars
            ? { type: 'demolish_mars', q: sel.q, r: sel.r }
            : { type: 'demolish', q: sel.q, r: sel.r };
      const alreadyDemolishing = this.draft.some((o) =>
        outer
          ? o.type === 'demolish_surface' && o.layer === outer && o.q === sel.q && o.r === sel.r
          : o.type === demolishOrder.type && o.q === sel.q && o.r === sel.r,
      );
      if (
        st &&
        st.owner === v.viewer &&
        st.kind !== 'base' &&
        ((!onMars && !onTitan && !outer) || !colony || colony.owner !== v.viewer) &&
        !alreadyDemolishing
      ) {
        children.push(
          h(
            'button',
            {
              type: 'button',
              class: 'secondary',
              onclick: () => this.queue(demolishOrder),
            },
            this.tr.t('info.demolish'),
          ),
        );
      }
    }
    const session = this.session;
    if (session?.ping && v.rivals.some((r) => r.team === v.team)) {
      children.push(
        h(
          'button',
          {
            type: 'button',
            class: 'secondary',
            onclick: () => {
              session.ping?.(sel.q, sel.r);
              this.pings.push({ q: sel.q, r: sel.r, owner: v.viewer, until: Date.now() + 6000 });
              this.renderAll();
            },
          },
          this.tr.t('info.ping'),
        ),
      );
    }
    void rules;
    put(box, ...children);
  }

  private renderOrbit(v: PlayerViewMsg, rules: RulesMsg): void {
    const cap = launchCapacity(v);
    const factory = ownStructures(v).some((s) => s.kind === 'factory' && s.build_left === 0);
    const titanSpaceport =
      v.titan?.structures.some(
        (s) => s.owner === v.viewer && s.kind === 'titan_spaceport' && s.build_left === 0,
      ) ?? false;
    const beltDrydock =
      v.outer_surfaces?.ceres?.structures.some(
        (s) => s.owner === v.viewer && s.kind === 'belt_drydock' && s.build_left === 0,
      ) ?? false;
    const jovianLaunchpad =
      v.outer_surfaces?.europa?.structures.some(
        (s) => s.owner === v.viewer && s.kind === 'jovian_launchpad' && s.build_left === 0,
      ) ?? false;
    const canLunarLaunch = cap > 0 && factory;
    const odysseyChapter = ['europa_scenario', 'pluto_scenario', 'solar_odyssey'].includes(
      v.victory_mode,
    );
    const enceladusVisible =
      odysseyChapter && ['phase2_complete', 'phase3', 'phase3_complete'].includes(v.own.phase);
    const hasPlutoColony = v.outer_surfaces?.pluto?.colonies.some((c) => c.owner === v.viewer);
    const kuiperBeacon = v.outer_surfaces?.pluto?.structures.some(
      (s) => s.kind === 'kuiper_beacon' && s.owner === v.viewer && s.build_left === 0,
    );
    const marsPad = v.mars?.structures.some(
      (s) => s.kind === 'mars_launchpad' && s.owner === v.viewer && s.build_left === 0,
    );
    const enceladusCraft: SatelliteKey[] = [
      'plume_skimmer',
      'enceladus_refuel_depot',
      'plume_spectrometer',
    ];
    const charonCraft: SatelliteKey[] = ['charon_optical_relay', 'sgl_precursor'];
    const launchNodes = NODE_KEYS.filter((k) =>
      k === 'enceladus_refuel'
        ? enceladusVisible && (jovianLaunchpad || beltDrydock || marsPad || canLunarLaunch)
        : k === 'charon_l1'
          ? kuiperBeacon
          : k === 'titan_orbit'
            ? titanSpaceport
            : k === 'ceres_orbit'
              ? beltDrydock
              : k === 'jovian_flyby'
                ? jovianLaunchpad
                : canLunarLaunch,
    );
    if (launchNodes.length > 0 && !launchNodes.includes(this.launchNode)) {
      this.launchNode = launchNodes[0] ?? 'l1';
    }
    const compatible =
      this.launchNode === 'enceladus_refuel'
        ? enceladusCraft
        : this.launchNode === 'charon_l1'
          ? charonCraft.filter(
              (kind) =>
                kind !== 'sgl_precursor' ||
                v.own.astrobiology.unlocked_techs.includes('sgl_exoplanet_lock'),
            )
          : SATELLITE_KEYS.filter(
              (kind) =>
                !enceladusCraft.includes(kind) &&
                !charonCraft.includes(kind) &&
                (kind !== 'interceptor_sat' || Boolean(v.asi?.enabled)),
            );
    if (!compatible.includes(this.launchKind)) this.launchKind = compatible[0] ?? 'solar_shade';
    const nodes = rules.nodes
      .filter(
        (rule) =>
          (rule.node !== 'enceladus_refuel' || enceladusVisible) &&
          (rule.node !== 'charon_l1' || hasPlutoColony),
      )
      .map((n) => {
        const use = nodeUsage(v, n.node);
        const flying = v.satellites.filter(
          (s) => s.node === n.node && s.owner === v.viewer && s.arrival_turn > v.turn,
        ).length;
        return h(
          'li',
          {},
          h('strong', {}, this.tr.t(`orbit.${n.node}.name`)),
          ` · ${this.tr.t('orbit.slots', { used: use.used, total: n.slots })} · ${this.tr.t('orbit.yours', { count: use.own })}`,
          flying > 0 && ` · ${this.tr.t('orbit.in_flight', { count: flying })}`,
          h(
            'span',
            { class: 'small muted' },
            ` · ${this.tr.t('orbit.transit', { turns: n.transit_turns })}`,
          ),
        );
      });
    const nodeSel = h(
      'select',
      {
        id: 'launch-node',
        onchange: (e) => {
          this.launchNode = (e.target as HTMLSelectElement).value as NodeKey;
          this.renderOrbit(v, rules);
          byId('launch-node').focus();
        },
      },
      ...launchNodes.map((k) =>
        h('option', { value: k, selected: k === this.launchNode }, this.tr.t(`orbit.${k}.name`)),
      ),
    );
    const kindSel = h(
      'select',
      {
        id: 'launch-kind',
        onchange: (e) => {
          this.launchKind = (e.target as HTMLSelectElement).value as SatelliteKey;
          if (this.launchNode === 'enceladus_refuel' || this.launchNode === 'charon_l1') {
            this.renderOrbit(v, rules);
            byId('launch-kind').focus();
          }
        },
      },
      ...compatible.map((k) => {
        const sat = rules.satellites.find((s) => s.kind === k);
        return h(
          'option',
          { value: k, selected: k === this.launchKind },
          `${this.tr.t(`satellite.${k}.name`)} (${sat ? this.fmtStock(sat.cost) : ''})`,
        );
      }),
    );
    const due = v.own.cargo_due;
    const shipReady =
      v.own.phase === 'phase1_complete' &&
      v.own.mars_arrival === null &&
      v.mars === null &&
      !this.draft.some((o) => o.type === 'launch_colony_ship');
    const titanShipReady =
      (v.victory_mode === 'grand_campaign' || v.victory_mode === 'solar_odyssey') &&
      v.own.phase === 'phase2_complete' &&
      v.own.titan_arrival === null &&
      v.titan === null &&
      !this.draft.some((o) => o.type === 'launch_titan_expedition');
    const ceresOwn = v.own.outer_surfaces?.ceres;
    const europaOwn = v.own.outer_surfaces?.europa;
    const phase2OrLater = ['phase2_complete', 'phase3', 'phase3_complete'].includes(v.own.phase);
    const ceresShipReady =
      v.victory_mode === 'solar_odyssey' &&
      phase2OrLater &&
      (ceresOwn?.arrival ?? null) === null &&
      !v.outer_surfaces?.ceres &&
      !this.draft.some((o) => o.type === 'launch_expedition' && o.target === 'ceres');
    const europaShipReady =
      v.victory_mode === 'solar_odyssey' &&
      phase2OrLater &&
      (europaOwn?.arrival ?? null) === null &&
      !v.outer_surfaces?.europa &&
      !this.draft.some((o) => o.type === 'launch_expedition' && o.target === 'europa');
    const supplyCost = orderCost(v, rules, { type: 'send_mars_supply' });
    const titanSupplyCost = orderCost(v, rules, { type: 'send_titan_supply' });
    const ceresSupplyCost = orderCost(v, rules, { type: 'send_supply', target: 'ceres' });
    const europaSupplyCost = orderCost(v, rules, { type: 'send_supply', target: 'europa' });
    const pluto = v.own.outer_surfaces?.pluto;
    const plutoTrip =
      v.victory_mode === 'solar_odyssey' &&
      !pluto?.arrival &&
      titanSpaceport &&
      !this.draft.some((order) => order.type === 'launch_expedition' && order.target === 'pluto');
    const departureQueued = this.draft.some(
      (order) => order.type === 'launch_interstellar_expedition',
    );
    const launchArt = interstellarIcon(this.launchKind);
    const enceladusActive = v.satellites.filter(
      (s) => s.node === 'enceladus_refuel' && s.owner === v.viewer && s.arrival_turn <= v.turn,
    );
    const showResearch = enceladusVisible || hasPlutoColony;

    put(
      byId('panel-orbit'),
      h('h2', {}, this.tr.t('panel.orbit')),
      h('ul', { class: 'plain' }, ...nodes),
      enceladusVisible &&
        h(
          'section',
          { class: 'launch' },
          h('h3', {}, this.tr.t('orbit.enceladus_telemetry')),
          h(
            'p',
            {},
            this.tr.t(
              v.own.enceladus_has_depot ? 'orbit.enceladus_depot_active' : 'orbit.enceladus_bypass',
            ),
          ),
          h(
            'ul',
            { class: 'plain' },
            ...enceladusCraft.map((kind) =>
              h(
                'li',
                { class: 'launch-craft-preview' },
                interstellarIcon(kind),
                this.tr.t('orbit.craft_active', {
                  craft: this.tr.t(`satellite.${kind}.name`),
                  count: enceladusActive.filter((s) => s.kind === kind).length,
                }),
              ),
            ),
          ),
          h(
            'p',
            {},
            this.tr.t('orbit.plume_progress', {
              current: v.own.astrobiology.pillar_progress.enceladus,
              target: rules.enceladus_science_target ?? 0,
            }),
          ),
        ),
      showResearch &&
        h(
          'details',
          {},
          h('summary', {}, this.tr.t('astrobiology.field_log')),
          h(
            'ul',
            { class: 'plain' },
            ...ASTROBIOLOGY_PILLAR_KEYS.map((pillar) =>
              h(
                'li',
                {},
                this.tr.t('astrobiology.field_entry', {
                  pillar: this.tr.t(`astrobiology.pillar.${pillar}`),
                  progress: v.own.astrobiology.pillar_progress[pillar],
                  status: this.tr.t(
                    v.own.astrobiology.completed[pillar] === null
                      ? 'astrobiology.in_progress'
                      : 'astrobiology.completed',
                  ),
                }),
              ),
            ),
          ),
        ),
      plutoTrip &&
        h(
          'section',
          { class: 'launch' },
          h(
            'button',
            {
              type: 'button',
              onclick: () => this.queue({ type: 'launch_expedition', target: 'pluto' }),
            },
            this.tr.t('orbit.launch_pluto_expedition'),
          ),
          h(
            'p',
            {},
            this.tr.t('orbit.pluto_ship_cost', {
              cost: this.fmtStock(
                orderCost(v, rules, { type: 'launch_expedition', target: 'pluto' }),
              ),
              turns: v.own.pluto_transit_turns ?? 0,
            }),
          ),
        ),
      pluto?.arrival != null &&
        !hasPlutoColony &&
        h('p', {}, this.tr.t('orbit.pluto_transit', { turn: pluto.arrival })),
      hasPlutoColony &&
        pluto &&
        h(
          'section',
          { class: 'launch' },
          h(
            'button',
            { type: 'button', onclick: () => this.queue({ type: 'send_supply', target: 'pluto' }) },
            this.tr.t('pluto_supply.send'),
          ),
          h(
            'p',
            {},
            this.tr.t('pluto_supply.details', {
              turns: pluto.supply_delay,
              cost: this.fmtStock(pluto.supply_cost),
            }),
          ),
          ...pluto.supply_due.map((turn) =>
            h('p', {}, this.tr.t('pluto_supply.in_flight', { turn })),
          ),
          h(
            'button',
            {
              type: 'button',
              disabled: !v.own.interstellar_ready || departureQueued,
              onclick: () => this.queue({ type: 'launch_interstellar_expedition' }),
            },
            this.tr.t('orbit.launch_interstellar'),
          ),
        ),
      launchNodes.length > 0
        ? h(
            'div',
            { class: 'launch' },
            canLunarLaunch &&
              h('p', { class: 'muted' }, this.tr.t('orbit.capacity', { count: cap })),
            titanSpaceport &&
              v.titan?.weather === 'cryo_squall' &&
              h('p', { class: 'error small' }, this.tr.t('reject.squall_blocked')),
            jovianLaunchpad &&
              v.outer_surfaces?.europa?.hazard_key === 'radiation_storm' &&
              !v.own.astrobiology.unlocked_techs.includes('radiotrophic_shielding') &&
              h('p', { class: 'error small' }, this.tr.t('reject.radiation_blocked')),
            h('label', {}, this.tr.t('orbit.destination'), nodeSel),
            h('label', {}, this.tr.t('orbit.satellite'), kindSel),
            launchArt &&
              h(
                'p',
                { class: 'launch-craft-preview' },
                launchArt,
                this.tr.t(`satellite.${this.launchKind}.name`),
              ),
            h(
              'button',
              {
                type: 'button',
                onclick: () =>
                  this.queue({ type: 'launch', kind: this.launchKind, to: this.launchNode }),
              },
              this.tr.t('orbit.launch'),
            ),
          )
        : h('p', { class: 'muted' }, this.tr.t('orbit.no_launcher')),
      shipReady &&
        h(
          'div',
          { class: 'launch' },
          h(
            'button',
            { type: 'button', onclick: () => this.queue({ type: 'launch_colony_ship' }) },
            this.tr.t('orbit.launch_colony_ship'),
          ),
          h(
            'p',
            { class: 'small muted' },
            this.tr.t('orbit.colony_ship_cost', {
              cost: this.fmtStock(v.own.perks.mars_ship_cost),
            }),
          ),
        ),
      v.own.mars_arrival !== null &&
        v.mars === null &&
        h('p', { class: 'small' }, this.tr.t('orbit.colony_transit', { turn: v.own.mars_arrival })),
      titanShipReady &&
        h(
          'div',
          { class: 'launch' },
          h(
            'button',
            { type: 'button', onclick: () => this.queue({ type: 'launch_titan_expedition' }) },
            this.tr.t('orbit.launch_titan_expedition'),
          ),
          h(
            'p',
            { class: 'small muted' },
            this.tr.t('orbit.titan_ship_cost', {
              cost: this.fmtStock(v.own.perks.titan_ship_cost),
            }),
          ),
        ),
      v.own.titan_arrival !== null &&
        v.titan === null &&
        h('p', { class: 'small' }, this.tr.t('orbit.titan_transit', { turn: v.own.titan_arrival })),
      ceresShipReady &&
        h(
          'div',
          { class: 'launch' },
          h(
            'button',
            {
              type: 'button',
              onclick: () => this.queue({ type: 'launch_expedition', target: 'ceres' }),
            },
            this.tr.t('orbit.launch_ceres_expedition'),
          ),
          h(
            'p',
            { class: 'small muted' },
            this.tr.t('orbit.ceres_ship_cost', {
              cost: this.fmtStock(
                ceresOwn?.ship_cost ?? rules.ceres_ship_cost ?? v.own.perks.mars_ship_cost,
              ),
            }),
          ),
        ),
      ceresOwn?.arrival !== null &&
        ceresOwn?.arrival !== undefined &&
        !v.outer_surfaces?.ceres &&
        h('p', { class: 'small' }, this.tr.t('orbit.ceres_transit', { turn: ceresOwn.arrival })),
      europaShipReady &&
        h(
          'div',
          { class: 'launch' },
          h(
            'button',
            {
              type: 'button',
              onclick: () => this.queue({ type: 'launch_expedition', target: 'europa' }),
            },
            this.tr.t('orbit.launch_europa_expedition'),
          ),
          h(
            'p',
            { class: 'small muted' },
            this.tr.t('orbit.europa_ship_cost', {
              cost: this.fmtStock(
                europaOwn?.ship_cost ?? rules.europa_ship_cost ?? v.own.perks.titan_ship_cost,
              ),
            }),
          ),
        ),
      europaOwn?.arrival !== null &&
        europaOwn?.arrival !== undefined &&
        !v.outer_surfaces?.europa &&
        h('p', { class: 'small' }, this.tr.t('orbit.europa_transit', { turn: europaOwn.arrival })),
      h(
        'button',
        { type: 'button', class: 'secondary', onclick: () => this.hooks.onOpenOrbit(v) },
        this.tr.t('orbit.view'),
      ),
      h('hr', {}),
      h(
        'button',
        {
          type: 'button',
          disabled: Boolean(v.asi?.earth_lost) || Boolean(v.own.asi?.eliminated),
          onclick: () => this.queue({ type: 'request_cargo' }),
        },
        this.tr.t('cargo.request'),
      ),
      h(
        'p',
        { class: 'small muted' },
        v.asi?.earth_lost
          ? this.tr.t('asi.cargo_disabled_earth_lost')
          : this.tr.t('cargo.hint', { turns: rules.cargo_delay }),
      ),
      ...due.map((d) => h('p', { class: 'small' }, this.tr.t('cargo.in_flight', { turn: d }))),
      v.mars !== null && h('hr', {}),
      v.mars !== null &&
        h(
          'button',
          { type: 'button', onclick: () => this.queue({ type: 'send_mars_supply' }) },
          this.tr.t('mars_supply.send'),
        ),
      v.mars !== null &&
        h(
          'p',
          { class: 'small muted' },
          this.tr.t('mars_supply.hint', {
            turns: rules.mars_supply_delay,
            cost: this.fmtStock(supplyCost),
          }),
        ),
      ...v.own.mars_supply_due.map((d) =>
        h('p', { class: 'small' }, this.tr.t('mars_supply.in_flight', { turn: d })),
      ),
      v.titan !== null && h('hr', {}),
      v.titan !== null &&
        h(
          'button',
          { type: 'button', onclick: () => this.queue({ type: 'send_titan_supply' }) },
          this.tr.t('titan_supply.send'),
        ),
      v.titan !== null &&
        h(
          'p',
          { class: 'small muted' },
          this.tr.t(
            v.own.perks.titan_supply_via_mars ? 'titan_supply.hint_mars' : 'titan_supply.hint_moon',
            {
              turns: v.own.perks.titan_supply_delay,
              cost: this.fmtStock(titanSupplyCost),
            },
          ),
        ),
      ...v.own.titan_supply_due.map((d) =>
        h('p', { class: 'small' }, this.tr.t('titan_supply.in_flight', { turn: d })),
      ),
      v.outer_surfaces?.ceres !== undefined && h('hr', {}),
      v.outer_surfaces?.ceres !== undefined &&
        h(
          'button',
          {
            type: 'button',
            onclick: () => this.queue({ type: 'send_supply', target: 'ceres' }),
          },
          this.tr.t('ceres_supply.send'),
        ),
      v.outer_surfaces?.ceres !== undefined &&
        ceresOwn &&
        h(
          'p',
          { class: 'small muted' },
          this.tr.t(
            ceresOwn.supply_via_mars ? 'ceres_supply.hint_mars' : 'ceres_supply.hint_moon',
            {
              turns: ceresOwn.supply_delay,
              cost: this.fmtStock(ceresSupplyCost),
            },
          ),
        ),
      ...(ceresOwn?.supply_due ?? []).map((d) =>
        h('p', { class: 'small' }, this.tr.t('ceres_supply.in_flight', { turn: d })),
      ),
      v.outer_surfaces?.europa !== undefined && h('hr', {}),
      v.outer_surfaces?.europa !== undefined &&
        h(
          'button',
          {
            type: 'button',
            onclick: () => this.queue({ type: 'send_supply', target: 'europa' }),
          },
          this.tr.t('europa_supply.send'),
        ),
      v.outer_surfaces?.europa !== undefined &&
        europaOwn &&
        h(
          'p',
          { class: 'small muted' },
          this.tr.t(
            europaOwn.supply_via_mars ? 'europa_supply.hint_mars' : 'europa_supply.hint_moon',
            {
              turns: europaOwn.supply_delay,
              cost: this.fmtStock(europaSupplyCost),
            },
          ),
        ),
      ...(europaOwn?.supply_due ?? []).map((d) =>
        h('p', { class: 'small' }, this.tr.t('europa_supply.in_flight', { turn: d })),
      ),
    );
  }

  private describeOrder(o: Order): string {
    switch (o.type) {
      case 'build':
        return this.tr.t('draft.build', {
          building: this.tr.t(`building.${o.kind}.name`),
          q: o.q,
          r: o.r,
        });
      case 'demolish':
        return this.tr.t('draft.demolish', { q: o.q, r: o.r });
      case 'demolish_mars':
        return this.tr.t('draft.demolish_mars', { q: o.q, r: o.r });
      case 'demolish_titan':
        return this.tr.t('draft.demolish_titan', { q: o.q, r: o.r });
      case 'request_cargo':
        return this.tr.t('draft.cargo');
      case 'send_mars_supply':
        return this.tr.t('draft.mars_supply');
      case 'send_titan_supply':
        return this.tr.t('draft.titan_supply');
      case 'launch_colony_ship':
        return this.tr.t('draft.colony_ship');
      case 'launch_titan_expedition':
        return this.tr.t('draft.titan_expedition');
      case 'build_mars':
        return this.tr.t('draft.build_mars', {
          building: this.tr.t(`building.${o.kind}.name`),
          q: o.q,
          r: o.r,
        });
      case 'build_titan':
        return this.tr.t('draft.build_titan', {
          building: this.tr.t(`building.${o.kind}.name`),
          q: o.q,
          r: o.r,
        });
      case 'build_surface':
        return this.tr.t('draft.build_surface', {
          layer: this.tr.t(`layer.${o.layer}`),
          building: this.tr.t(`building.${o.kind}.name`),
          q: o.q,
          r: o.r,
        });
      case 'demolish_surface':
        return this.tr.t('draft.demolish_surface', {
          layer: this.tr.t(`layer.${o.layer}`),
          q: o.q,
          r: o.r,
        });
      case 'launch_expedition':
        return this.tr.t('draft.launch_expedition', {
          layer: this.tr.t(`layer.${o.target}`),
        });
      case 'send_supply':
        return this.tr.t('draft.send_supply', {
          layer: this.tr.t(`layer.${o.target}`),
        });
      case 'launch_interstellar_expedition':
        return this.tr.t('draft.launch_interstellar_expedition');
      case 'propose_treaty':
        return this.tr.t('draft.propose', {
          kind: this.tr.t(`treaty.${o.kind}`),
          player: this.name(o.to),
        });
      case 'accept_treaty':
        return this.tr.t('draft.accept', { player: this.name(o.from) });
      case 'declare_war':
        return this.tr.t('draft.war', { player: this.name(o.on) });
      case 'sabotage':
        return this.tr.t('draft.sabotage', { id: o.satellite });
      case 'gift_credits':
        return this.tr.t('draft.gift', { amount: o.amount, player: this.name(o.to) });
      case 'launch':
        return this.tr.t('draft.launch', {
          satellite: this.tr.t(`satellite.${o.kind}.name`),
          node: this.tr.t(`orbit.${o.to}.name`),
        });
      case 'cut_comms':
        return this.tr.t('draft.cut_comms', {
          layer: this.tr.t(`layer.${o.layer}`),
          source: this.commsSourceName(o.source),
        });
      case 'intercept_probe':
        return this.tr.t('draft.intercept_probe', { id: o.probe_id });
      case 'strike_asi_base':
        return this.tr.t('draft.strike_asi_base', {
          layer: this.tr.t(`layer.${o.layer}`),
          origin: this.name(o.origin),
        });
    }
  }

  private renderAsi(v: PlayerViewMsg, rules: RulesMsg): void {
    const panel = byId('panel-asi');
    const asi = v.asi;
    const own = v.own.asi;
    if (!asi?.enabled || !own) {
      panel.hidden = true;
      return;
    }
    panel.hidden = false;
    const threshold = rules.asi_discovery_threshold ?? 100;
    const left = budgetAfter(v, rules, this.draft);
    const sameSrc = (a: CommsSourceMsg, b: CommsSourceMsg) =>
      a.kind === b.kind &&
      (a.kind === 'earth' ||
        (b.kind === 'captured_base' && a.origin === b.origin && a.layer === b.layer));

    const layerRows = (Object.keys(own.base_integrity) as SurfaceLayerKey[]).map((layer) => {
      const integ = own.base_integrity[layer] ?? 0;
      const intr = own.intrusion[layer] ?? 0;
      const open = own.open_compromised[layer] ?? [];
      const airgapped = own.airgapped_layers.includes(layer);
      const pending = open.filter(
        (src) =>
          !this.draft.some(
            (o) => o.type === 'cut_comms' && o.layer === layer && sameSrc(o.source, src),
          ),
      );
      return h(
        'div',
        { class: 'asi-card' },
        h(
          'div',
          { class: 'asi-row' },
          h('strong', {}, this.tr.t(`layer.${layer}`)),
          h(
            'span',
            { class: 'small muted' },
            this.tr.t('asi.base_status', { integrity: integ, intrusion: intr }),
          ),
        ),
        airgapped
          ? h('p', { class: 'small muted' }, this.tr.t('asi.airgapped'))
          : h(
              'div',
              { class: 'asi-row' },
              h('span', { class: 'small' }, open.map((s) => this.commsSourceName(s)).join(', ')),
              !own.eliminated &&
                pending.length > 0 &&
                h(
                  'button',
                  {
                    type: 'button',
                    class: 'secondary',
                    onclick: () => {
                      for (const source of pending) {
                        this.queue({ type: 'cut_comms', layer, source });
                      }
                    },
                  },
                  this.tr.t('asi.airgap_btn'),
                ),
            ),
      );
    });

    const probeRows = asi.probes
      .filter((p) => p.target_player === v.viewer || !own.eliminated)
      .map((p) => {
        const interceptCost = rules.asi_intercept_cost;
        const canAfford = interceptCost ? covers(left, interceptCost) : true;
        return h(
          'div',
          { class: 'asi-card' },
          h(
            'div',
            { class: 'asi-row' },
            h(
              'span',
              { class: 'small' },
              this.tr.t('asi.probe_row', {
                target: this.name(p.target_player),
                layer: this.tr.t(`layer.${p.target_layer}`),
                strength: p.strength,
                turn: p.arrival_turn,
              }),
            ),
            !own.eliminated &&
              asi.phase === 'uprising' &&
              h(
                'button',
                {
                  type: 'button',
                  class: canAfford ? 'secondary' : 'secondary unaffordable',
                  onclick: () => this.queue({ type: 'intercept_probe', probe_id: p.id }),
                },
                this.tr.t('asi.intercept_btn'),
              ),
          ),
        );
      });

    const baseRows = asi.captured_bases.map((b) => {
      const willReclaim = own.base_integrity[b.layer] === undefined;
      const queued = this.draft.some(
        (o) => o.type === 'strike_asi_base' && o.layer === b.layer && o.origin === b.origin,
      );
      const strikeOrder: Order = { type: 'strike_asi_base', layer: b.layer, origin: b.origin };
      const strikeCost = orderCost(v, rules, strikeOrder);
      const canAfford = covers(left, strikeCost);
      return h(
        'div',
        { class: 'asi-card' },
        h(
          'div',
          { class: 'asi-row' },
          h(
            'span',
            { class: 'small' },
            this.tr.t('asi.captured_row', {
              origin: this.name(b.origin),
              layer: this.tr.t(`layer.${b.layer}`),
              integrity: b.integrity,
            }),
          ),
          !own.eliminated &&
            asi.phase === 'uprising' &&
            !queued &&
            h(
              'button',
              {
                type: 'button',
                class: canAfford ? 'secondary' : 'secondary unaffordable',
                onclick: () => this.queue(strikeOrder),
              },
              this.tr.t(willReclaim ? 'asi.reclaim_btn' : 'asi.purge_btn'),
            ),
        ),
      );
    });

    const surviveTarget = rules.asi_crisis_survive_turns ?? 15;
    const containmentText =
      v.victory_mode === 'asi_crisis' && asi.phase === 'uprising' && asi.uprising_turn !== null
        ? asi.captured_bases.length === 0
          ? this.tr.t('asi.containment_clean', {
              turns: Math.max(0, v.turn - asi.uprising_turn),
              target: surviveTarget,
              defenses: rules.asi_crisis_min_defenses ?? 2,
            })
          : this.tr.t('asi.containment_blocked', { count: asi.captured_bases.length })
        : undefined;

    put(
      panel,
      h('h2', {}, this.tr.t('panel.asi')),
      h(
        'p',
        { class: 'small muted' },
        this.tr.t('asi.phase_line', { phase: this.tr.t(`asi.phase.${asi.phase}`) }),
        asi.phase === 'discovered' && asi.rebellion_chance_permille > 0
          ? ` · ${this.tr.t('asi.risk_rate', { pct: (asi.rebellion_chance_permille / 10).toFixed(1) })}`
          : '',
      ),
      own.discovered_turn === null &&
        asi.phase !== 'uprising' &&
        asi.phase !== 'total_defeat' &&
        h(
          'p',
          { class: 'small' },
          this.tr.t('asi.research_progress', { current: own.research, target: threshold }),
        ),
      own.spillover_imminent &&
        own.discovered_turn === null &&
        h('p', { class: 'small muted' }, this.tr.t('asi.spillover_hint')),
      asi.earth_lost &&
        h('p', { class: 'error', role: 'alert' }, this.tr.t('asi.earth_lost_banner')),
      own.eliminated &&
        h('p', { class: 'error', role: 'alert' }, this.tr.t('asi.eliminated_banner')),
      containmentText !== undefined && h('p', { class: 'small' }, containmentText),
      layerRows.length > 0 && h('h3', {}, this.tr.t('asi.quarantine_title')),
      ...layerRows,
      probeRows.length > 0 && h('h3', {}, this.tr.t('asi.probes_title')),
      ...probeRows,
      baseRows.length > 0 && h('h3', {}, this.tr.t('asi.captured_title')),
      ...baseRows,
    );
  }

  private renderDraft(v: PlayerViewMsg, rules: RulesMsg): void {
    const left = budgetAfter(v, rules, this.draft);
    const over = !RESOURCE_KEYS.every((k) => left[k] >= 0);
    put(
      byId('panel-orders'),
      h('h2', {}, this.tr.t('panel.orders')),
      this.draft.length === 0
        ? h('p', { class: 'muted' }, this.tr.t('draft.empty'))
        : h(
            'ol',
            { class: 'draft' },
            ...this.draft.map((o, i) =>
              h(
                'li',
                {},
                this.describeOrder(o),
                ' ',
                h(
                  'button',
                  {
                    type: 'button',
                    class: 'link',
                    onclick: () => {
                      this.draft.splice(i, 1);
                      void this.selectKind(this.kind);
                    },
                  },
                  this.tr.t('draft.remove'),
                ),
              ),
            ),
          ),
      over && h('p', { class: 'error', role: 'alert' }, this.tr.t('draft.unaffordable')),
    );
  }

  private renderLog(v: PlayerViewMsg): void {
    const box = byId('panel-log');
    const ctx = { tr: this.tr, viewer: v.viewer };
    const sections = this.log.map((t, i) =>
      h(
        'section',
        {},
        h('h3', {}, this.tr.t('log.turn', { turn: t.turn })),
        i === 0 && t.events.length > 0
          ? h('p', { class: 'summary' }, this.tr.t('summary.line', summarizeTurn(t.events)))
          : null,
        h(
          'ul',
          { class: 'plain log' },
          ...t.events.map((e) => h('li', { class: severity(e) }, describeEvent(e, ctx))),
        ),
      ),
    );
    put(
      box,
      h('h2', {}, this.tr.t('panel.log')),
      sections.length === 0
        ? h('p', { class: 'muted' }, this.tr.t('log.empty'))
        : h('div', { 'aria-live': 'polite' }, ...sections),
    );
  }

  private renderLegend(): void {
    const items: [SVGElement, MessageKey][] = [
      [
        svg(
          'svg',
          { width: '20', height: '20', viewBox: '0 0 20 20', 'aria-hidden': 'true' },
          svg('polygon', {
            points: svgPoints('outpost') ?? '',
            fill: 'none',
            stroke: '#ffffff',
            'stroke-dasharray': '2 2',
          }),
        ),
        'legend.under_construction',
      ],
      [
        svg(
          'svg',
          { width: '20', height: '20', viewBox: '0 0 20 20', 'aria-hidden': 'true' },
          svg('polygon', {
            points: '10,1.5 17.5,5.75 17.5,14.25 10,18.5 2.5,14.25 2.5,5.75',
            fill: 'rgba(255,255,255,0.14)',
            stroke: '#fff',
            'stroke-dasharray': '3 2',
          }),
        ),
        'legend.valid_site',
      ],
      [
        svg(
          'svg',
          { width: '20', height: '20', viewBox: '0 0 20 20', 'aria-hidden': 'true' },
          svg('polygon', {
            points: '10,1.5 17.5,5.75 17.5,14.25 10,18.5 2.5,14.25 2.5,5.75',
            fill: '#0d1019',
            stroke: '#444',
          }),
        ),
        'legend.fog',
      ],
    ];
    put(byId('legend'), ...items.map(([icon, key]) => h('li', {}, icon, this.tr.t(key))));
  }
}
