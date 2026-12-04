/**
 * The game screen: HUD panels around the map. It only talks to a `GameSession` and to the
 * `MapViewController`; all text comes from the translator, all numbers from the engine.
 */
import { CanvasMapRenderer, PLAYER_COLORS } from './canvas-renderer';
import { emblem, resourceIcon } from './art';
import { svgPoints } from './building-shapes';
import { soundForTurn, type SoundName } from './audio';
import { DepositKind, Light, Terrain, type Tile } from './core';
import { byId, h, put, svg, type Child } from './dom';
import { describeEvent, isLogged, severity, summarizeTurn } from './events';
import type { MessageKey, Translator } from './i18n';
import { MapViewController } from './map-view';
import {
  BUILDING_KEYS,
  LIFE_SUPPORT_KEYS,
  NODE_KEYS,
  RESOURCE_KEYS,
  SATELLITE_KEYS,
  type BuildingKey,
  type GameEvent,
  type NodeKey,
  type Order,
  type PlayerViewMsg,
  type ResourceKey,
  type RelationKey,
  type RulesMsg,
  type SatelliteKey,
  type Stock,
  type TurnResolvedMsg,
} from './protocol';
import { EngineError } from './core-game';
import type { GameSession, SessionStatus } from './session';
import type { Settings } from './settings';
import {
  budgetAfter,
  buildTurns,
  covers,
  goalStatuses,
  launchCapacity,
  mapFromView,
  marsGoals,
  marsMapFromView,
  marsOverlayFromView,
  nodeUsage,
  orderCost,
  overlayFromView,
  ownStructures,
  projectedMarsNet,
  projectedNet,
} from './view-model';
import type { MapData } from './core';

const TERRAIN_KEYS: Record<Terrain, MessageKey> = {
  [Terrain.Plain]: 'terrain.plain',
  [Terrain.Highland]: 'terrain.highland',
  [Terrain.CraterFloor]: 'terrain.crater_floor',
  [Terrain.CraterRim]: 'terrain.crater_rim',
  [Terrain.Peak]: 'terrain.peak',
};
const LIGHT_KEYS: Record<Light, MessageKey> = {
  [Light.Variable]: 'light.variable',
  [Light.EternalLight]: 'light.eternal_light',
  [Light.PermanentShadow]: 'light.permanent_shadow',
};
const DEPOSIT_KEYS: Record<DepositKind, MessageKey> = {
  [DepositKind.WaterIce]: 'deposit.water_ice',
  [DepositKind.Helium3]: 'deposit.helium3',
  [DepositKind.Minerals]: 'deposit.minerals',
  [DepositKind.Geothermal]: 'deposit.geothermal',
};

const LOG_TURNS = 12;

export interface GameScreenHooks {
  /** Called after every resolved turn (autosave). Failures are shown, never fatal. */
  onTurnResolved(session: GameSession): Promise<void>;
  /** Called after every render with what a tutorial may observe. */
  onUpdate?(view: PlayerViewMsg, draft: readonly Order[], kindSelected: boolean): void;
  /** Plays a sound effect (a no-op unless the player enabled sound). */
  onSound?(name: SoundName): void;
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
  private layer: 'moon' | 'mars' = 'moon';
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
    byId('layer-toggle').addEventListener('click', () => this.toggleLayer());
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
    this.log = restoredLog ?? [];
    await this.refresh(true);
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

  private toggleLayer(): void {
    if (!this.view?.mars) return;
    this.layer = this.layer === 'moon' ? 'mars' : 'moon';
    this.selected = null;
    void this.selectKind(null).then(() => {
      if (this.view) this.map = this.currentMap(this.view);
      if (this.map) this.mapView.setMap(this.map);
      this.renderAll();
    });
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

  /** The map of the layer on screen (falls back to the Moon if Mars is not available). */
  private currentMap(v: PlayerViewMsg): MapData {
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
    this.sites = this.kind
      ? await this.session.validSites(this.kind, this.layer === 'mars' ? 'mars' : undefined)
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
    const mars = this.layer === 'mars';
    const type = mars ? 'build_mars' : 'build';
    if (this.draft.some((o) => o.type === type && o.q === q && o.r === r)) return;
    const order: Order = mars ? { type: 'build_mars', kind, q, r } : { type: 'build', kind, q, r };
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
    const mars = this.layer === 'mars';
    // Only a subset can be built on Mars (the rules table says which).
    if (mars && kind && !this.rules?.mars_buildable.includes(kind)) kind = null;
    this.kind = kind;
    this.sites =
      kind && this.session ? await this.session.validSites(kind, mars ? 'mars' : undefined) : [];
    const type = mars ? 'build_mars' : 'build';
    this.sites = this.sites.filter(
      ([q, r]) => !this.draft.some((o) => o.type === type && o.q === q && o.r === r),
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
    const onMars = this.layer === 'mars' && v.mars !== null;
    this.mapView.setLayer(onMars ? 'mars' : 'moon', onMars && v.mars ? v.mars.dust_level : 'clear');
    this.renderLayerBar(v);
    const draftView = {
      orders: this.draft,
      selected: this.selected,
      highlights: this.sites,
      pings: this.pings.filter((p) => p.until > Date.now()),
    };
    this.mapView.updateMap(
      this.map,
      onMars
        ? marsOverlayFromView(v, this.map, draftView)
        : overlayFromView(v, this.map, draftView),
    );
    this.renderTurnBar();
    this.renderBanners(v);
    this.renderColony(v, rules);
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
    return id === this.view?.viewer
      ? this.tr.t('player.you')
      : this.tr.t('player.name', { n: id + 1 });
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
    bar.hidden = v.mars === null;
    if (v.mars === null) return;
    const to = this.layer === 'moon' ? 'mars' : 'moon';
    byId('layer-toggle').textContent = this.tr.t('layer.show', { layer: this.tr.t(`layer.${to}`) });
    byId('layer-hint').textContent = this.layer === 'mars' ? this.tr.t('layer.mars_hint') : '';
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
    const wonMars = v.mars_winners.length > 0;
    const phase1Done = v.own.phase === 'phase1_complete' && v.victory_mode !== 'mars_scenario';
    box.hidden = !wonMars && !phase1Done;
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
    const onMars = this.layer === 'mars' && v.mars !== null;
    const moonNet = v.turn === 1 ? projectedNet(v, rules) : v.own.last_net;
    const marsNet = v.turn === 1 ? projectedMarsNet(v, rules) : v.own.mars_last_net;
    const rows = RESOURCE_KEYS.map((k: ResourceKey) => {
      const isLife = (LIFE_SUPPORT_KEYS as readonly string[]).includes(k);
      const stockVal = onMars && isLife ? v.own.mars_life_stock[k] : v.own.stock[k];
      const net = onMars && isLife ? marsNet[k] : moonNet[k];
      const deficit = isLife && net < 0;
      const draftLeft = onMars && isLife ? v.own.mars_life_stock[k] : left[k];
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
      v.own.in_shortage && h('p', { class: 'error', role: 'alert' }, this.tr.t('colony.shortage')),
      v.own.mars_in_shortage &&
        h('p', { class: 'error', role: 'alert' }, this.tr.t('colony.mars_shortage')),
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
      v.victory_mode === 'mars_scenario'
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
      const onMars =
        v.victory_mode === 'mars_scenario' || r.phase === 'phase2' || r.phase === 'phase2_complete';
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
          onMars
            ? this.tr.t('rival.mars_goals', { count: p2Count })
            : this.tr.t('rival.goals', { count: p1Count })
        }`,
        v.pioneers.includes(r.id) && h('strong', {}, ` · ${this.tr.t('rival.pioneer')}`),
        v.mars_winners.includes(r.id) && h('strong', {}, ` · ${this.tr.t('rival.mars_winner')}`),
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
    const mars = this.layer === 'mars';
    const kinds = BUILDING_KEYS.filter((k) => {
      if (k === 'base') return false;
      const rule = rules.buildings.find((b) => b.kind === k);
      return rule ? (mars ? rule.mars : rule.lunar) : false;
    });
    const buttons = kinds.map((k) => {
      const rule = rules.buildings.find((b) => b.kind === k);
      const cost = rule
        ? orderCost(
            v,
            rules,
            mars
              ? { type: 'build_mars', kind: k, q: 0, r: 0 }
              : { type: 'build', kind: k, q: 0, r: 0 },
          )
        : undefined;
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
        this.buildingIcon(k),
        h(
          'span',
          {},
          h('strong', {}, this.tr.t(`building.${k}.name`)),
          h(
            'span',
            { class: 'small muted' },
            cost
              ? ` ${this.fmtStock(cost)} · ${this.tr.t('build.turns', { turns: buildTurns(v, rules, k, mars ? 'mars' : 'moon') })}`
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
    const onMars = this.layer === 'mars';
    const colony = onMars
      ? v.mars?.colonies.find((c) => c.q === tile.q && c.r === tile.r)
      : undefined;
    const st = onMars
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
    return { rows, colony, st };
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
      const onMars = this.layer === 'mars';
      const { rows, colony, st } = this.tileFacts(v, tile);
      children.push(
        h(
          'dl',
          { class: 'info' },
          ...rows.flatMap(([k, val]) => [h('dt', {}, this.tr.t(k)), h('dd', {}, val)]),
        ),
      );
      const demolishType = onMars ? 'demolish_mars' : 'demolish';
      if (
        st &&
        st.owner === v.viewer &&
        st.kind !== 'base' &&
        (!onMars || !colony || colony.owner !== v.viewer) &&
        !this.draft.some((o) => o.type === demolishType && o.q === sel.q && o.r === sel.r)
      ) {
        children.push(
          h(
            'button',
            {
              type: 'button',
              class: 'secondary',
              onclick: () => this.queue({ type: demolishType, q: sel.q, r: sel.r }),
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
    const nodes = rules.nodes.map((n) => {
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
        onchange: (e) => (this.launchNode = (e.target as HTMLSelectElement).value as NodeKey),
      },
      ...NODE_KEYS.map((k) =>
        h('option', { value: k, selected: k === this.launchNode }, this.tr.t(`orbit.${k}.name`)),
      ),
    );
    const kindSel = h(
      'select',
      {
        id: 'launch-kind',
        onchange: (e) => (this.launchKind = (e.target as HTMLSelectElement).value as SatelliteKey),
      },
      ...SATELLITE_KEYS.map((k) => {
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
    const supplyCost = orderCost(v, rules, { type: 'send_mars_supply' });
    put(
      byId('panel-orbit'),
      h('h2', {}, this.tr.t('panel.orbit')),
      h('ul', { class: 'plain' }, ...nodes),
      cap > 0 && factory
        ? h(
            'div',
            { class: 'launch' },
            h('p', { class: 'muted' }, this.tr.t('orbit.capacity', { count: cap })),
            h('label', {}, this.tr.t('orbit.satellite'), kindSel),
            h('label', {}, this.tr.t('orbit.destination'), nodeSel),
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
      h(
        'button',
        { type: 'button', class: 'secondary', onclick: () => this.hooks.onOpenOrbit(v) },
        this.tr.t('orbit.view'),
      ),
      h('hr', {}),
      h(
        'button',
        { type: 'button', onclick: () => this.queue({ type: 'request_cargo' }) },
        this.tr.t('cargo.request'),
      ),
      h('p', { class: 'small muted' }, this.tr.t('cargo.hint', { turns: rules.cargo_delay })),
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
      case 'request_cargo':
        return this.tr.t('draft.cargo');
      case 'send_mars_supply':
        return this.tr.t('draft.mars_supply');
      case 'launch_colony_ship':
        return this.tr.t('draft.colony_ship');
      case 'build_mars':
        return this.tr.t('draft.build_mars', {
          building: this.tr.t(`building.${o.kind}.name`),
          q: o.q,
          r: o.r,
        });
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
    }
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
