/**
 * Pan / zoom / rotate / hover controller that owns a `MapRenderer`. The UI talks to this class,
 * not to the canvas. Pointer events cover mouse, touch and pen; the wheel zooms. The view turns in
 * steps of 60° and tilts between the oblique and the flat top-down look, both animated (and
 * instant when the player prefers reduced motion).
 */
import type { MapData, Tile } from './core';
import { hexToWorld } from './hexmath';
import {
  PERSPECTIVE_TILT,
  Projection,
  ROTATION_STEP,
  TOPDOWN_TILT,
  centerKeeping,
  stepToward,
  type ArrowKey,
} from './projection';
import type {
  CeresHazardKey,
  DustLevelKey,
  EuropaCycleKey,
  SurfaceLayerKey,
  TitanWeatherKey,
} from './protocol';
import type { MapRenderer, Overlay, ViewState } from './renderer';

const ANIMATION_MS = 260;

function prefersReducedMotion(): boolean {
  try {
    return (
      typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches
    );
  } catch {
    return false;
  }
}

function ease(t: number): number {
  return t * t * (3 - 2 * t);
}

export interface MapViewOptions {
  onHover: (tile: Tile | null) => void;
  /** A click or tap that was not a drag. */
  onSelect?: (tile: Tile | null) => void;
}

export class MapViewController {
  private map: MapData | undefined;
  private view: ViewState = { cx: 0, cy: 0, scale: 10, angle: 0, tilt: PERSPECTIVE_TILT };
  /** Where the angle and tilt are heading; the view eases towards them. */
  private target = { angle: 0, tilt: PERSPECTIVE_TILT };
  private anim: { from: { angle: number; tilt: number }; start: number } | undefined;
  private width = 1;
  private height = 1;
  private fitScale = 10;
  private hover: Tile | null = null;
  private overlay: Overlay | undefined;
  private drag: { x: number; y: number; moved: boolean } | undefined;
  private frame = 0;
  private readonly observer: ResizeObserver;
  private readonly canvas: HTMLElement;
  private terrainTextures = false;
  private layer: SurfaceLayerKey = 'moon';
  private dustLevel: DustLevelKey = 'clear';
  private titanWeather: TitanWeatherKey = 'haze';
  private ceresHazard: CeresHazardKey = 'calm';
  private plutoFreeze = false;
  private europaCycle: EuropaCycleKey = 'quiet_tide';

  constructor(
    private readonly container: HTMLElement,
    private readonly renderer: MapRenderer,
    private readonly options: MapViewOptions,
  ) {
    const canvas = renderer.mount(container, () => this.schedule());
    this.canvas = canvas;
    canvas.addEventListener('pointerdown', this.onDown);
    canvas.addEventListener('pointermove', this.onMove);
    canvas.addEventListener('pointerup', this.onUp);
    canvas.addEventListener('pointercancel', this.onUp);
    canvas.addEventListener('pointerleave', this.onLeave);
    canvas.addEventListener('wheel', this.onWheel, { passive: false });
    this.observer = new ResizeObserver(() => this.resize());
    this.observer.observe(container);
    this.resize();
  }

  setMap(map: MapData): void {
    this.map = map;
    this.hover = null;
    this.options.onHover(null);
    this.refit();
  }

  /** Replaces the map data (e.g. a new turn) keeping the camera where it is. */
  updateMap(map: MapData, overlay: Overlay | undefined): void {
    this.map = map;
    this.overlay = overlay;
    this.schedule();
  }

  /** Switches between lunar, Martian, Titan, Ceres, and Europa palette/climate overlay without refitting camera. */
  setLayer(
    layer: SurfaceLayerKey,
    dustLevel: DustLevelKey = 'clear',
    titanWeather: TitanWeatherKey = 'haze',
    ceresHazard: CeresHazardKey = 'calm',
    europaCycle: EuropaCycleKey = 'quiet_tide',
    plutoFreeze = false,
  ): void {
    this.layer = layer;
    this.dustLevel = dustLevel;
    this.titanWeather = titanWeather;
    this.ceresHazard = ceresHazard;
    this.europaCycle = europaCycle;
    this.plutoFreeze = plutoFreeze;
    this.schedule();
  }

  /** Changes only the overlay (selection, highlights, drafted orders). */
  setOverlay(overlay: Overlay | undefined): void {
    this.overlay = overlay;
    this.schedule();
  }

  /** The hex under a viewport-relative point, e.g. for keyboard navigation hit-testing. */
  tileAt(q: number, r: number): Tile | null {
    return this.map?.tiles.find((t) => t.q === q && t.r === r) ?? null;
  }

  /** Re-centres and zooms to show the whole map. */
  refit(): void {
    if (!this.map) return;
    const fitted = this.renderer.fit(this.map, this.target.tilt);
    this.view = { ...fitted, angle: this.target.angle, tilt: this.target.tilt };
    this.anim = undefined;
    this.fitScale = fitted.scale;
    this.schedule();
  }

  /** Turns the view by whole steps of 60° (positive = clockwise). */
  rotate(steps: number): void {
    const currentStep = Math.round(this.target.angle / ROTATION_STEP);
    this.target = { ...this.target, angle: (currentStep + steps) * ROTATION_STEP };
    this.startAnimation();
  }

  /** Oblique view with raised hexes (`true`) or the flat top-down board (`false`). */
  setPerspective(on: boolean): void {
    const tilt = on ? PERSPECTIVE_TILT : TOPDOWN_TILT;
    if (this.target.tilt === tilt) return;
    this.target = { ...this.target, tilt };
    this.startAnimation();
  }

  setGrid(on: boolean): void {
    this.renderer.setGrid(on);
    this.schedule();
  }

  setTerrainTextures(on: boolean): void {
    if (this.terrainTextures === on) return;
    this.terrainTextures = on;
    this.schedule();
  }

  /** The axial offset an arrow key moves the keyboard cursor, relative to the rotated screen. */
  stepFor(key: ArrowKey, shift: boolean): { q: number; r: number } {
    return stepToward(this.target.angle, key, shift);
  }

  /** The view's target rotation in whole 60° steps, normalised to 0..5 (for tests and labels). */
  get rotationSteps(): number {
    return ((Math.round(this.target.angle / ROTATION_STEP) % 6) + 6) % 6;
  }

  private startAnimation(): void {
    if (this.map && this.view.tilt !== this.target.tilt) {
      // Keep the fitted zoom meaningful across the two looks.
      const fitted = this.renderer.fit(this.map, this.target.tilt);
      this.view = { ...this.view, scale: this.view.scale * (fitted.scale / this.fitScale) };
      this.fitScale = fitted.scale;
    }
    if (prefersReducedMotion()) {
      this.view = { ...this.view, ...this.target };
      this.anim = undefined;
    } else {
      this.anim = {
        from: { angle: this.view.angle, tilt: this.view.tilt },
        start: performance.now(),
      };
    }
    this.schedule();
  }

  private projection(): Projection {
    return new Projection(this.view, this.width, this.height);
  }

  private stepAnimation(now: number): boolean {
    const a = this.anim;
    if (!a) return false;
    const t = Math.max(0, Math.min(1, (now - a.start) / ANIMATION_MS));
    const k = ease(t);
    this.view = {
      ...this.view,
      angle: a.from.angle + (this.target.angle - a.from.angle) * k,
      tilt: a.from.tilt + (this.target.tilt - a.from.tilt) * k,
    };
    if (t >= 1) {
      this.view = { ...this.view, ...this.target };
      this.anim = undefined;
      return false;
    }
    return true;
  }

  /** Centres the camera on a hex at `zoom` times the whole-map scale. */
  centerOn(q: number, r: number, zoom: number): void {
    const w = hexToWorld(q, r);
    this.view = { ...this.view, cx: w.x, cy: w.y, scale: Math.min(90, this.fitScale * zoom) };
    this.schedule();
  }

  /** Zooms by a factor around a viewport point (CSS pixels relative to the canvas). */
  zoomAt(factor: number, x: number, y: number): void {
    const { scale } = this.view;
    const next = Math.max(this.fitScale * 0.5, Math.min(90, scale * factor));
    const world = this.projection().toWorld(x, y);
    const c = centerKeeping(world, x, y, this.width, this.height, { ...this.view, scale: next });
    this.view = { ...this.view, scale: next, ...c };
    this.schedule();
  }

  dispose(): void {
    cancelAnimationFrame(this.frame);
    this.observer.disconnect();
    this.canvas.removeEventListener('pointerdown', this.onDown);
    this.canvas.removeEventListener('pointermove', this.onMove);
    this.canvas.removeEventListener('pointerup', this.onUp);
    this.canvas.removeEventListener('pointercancel', this.onUp);
    this.canvas.removeEventListener('pointerleave', this.onLeave);
    this.canvas.removeEventListener('wheel', this.onWheel);
    this.renderer.dispose();
  }

  private resize(): void {
    const rect = this.container.getBoundingClientRect();
    this.width = Math.max(1, rect.width);
    this.height = Math.max(1, rect.height);
    this.renderer.resize(this.width, this.height);
    if (this.map) {
      const before = this.fitScale;
      const fitted = this.renderer.fit(this.map, this.target.tilt);
      this.fitScale = fitted.scale;
      // Keep the same relative zoom when the window changes size.
      this.view = { ...this.view, scale: this.view.scale * (fitted.scale / before) };
    }
    this.schedule();
  }

  private schedule(): void {
    if (this.frame !== 0) return;
    this.frame = requestAnimationFrame((now) => {
      this.frame = 0;
      if (!this.map) return;
      const animating = this.stepAnimation(now);
      this.renderer.setView(this.view);
      this.renderer.draw({
        map: this.map,
        hover: this.hover ? { q: this.hover.q, r: this.hover.r } : null,
        terrainTextures: this.terrainTextures,
        layer: this.layer,
        dustLevel: this.dustLevel,
        titanWeather: this.titanWeather,
        ceresHazard: this.ceresHazard,
        europaCycle: this.europaCycle,
        plutoFreeze: this.plutoFreeze,
        ...(this.overlay ? { overlay: this.overlay } : {}),
      });
      if (animating) this.schedule();
    });
  }

  private local(e: PointerEvent | WheelEvent): { x: number; y: number } {
    const rect = this.canvas.getBoundingClientRect();
    return { x: e.clientX - rect.left, y: e.clientY - rect.top };
  }

  private readonly onDown = (e: PointerEvent): void => {
    this.canvas.setPointerCapture(e.pointerId);
    this.drag = { x: e.clientX, y: e.clientY, moved: false };
  };

  private readonly onMove = (e: PointerEvent): void => {
    if (this.drag) {
      const dx = e.clientX - this.drag.x;
      const dy = e.clientY - this.drag.y;
      if (Math.abs(dx) + Math.abs(dy) > 2) this.drag.moved = true;
      this.drag.x = e.clientX;
      this.drag.y = e.clientY;
      // Keep the ground point that was under the pointer under it.
      const { x, y } = this.local(e);
      const world = this.projection().toWorld(x - dx, y - dy);
      this.view = {
        ...this.view,
        ...centerKeeping(world, x, y, this.width, this.height, this.view),
      };
      this.schedule();
      return;
    }
    if (!this.map) return;
    const { x, y } = this.local(e);
    const tile = this.renderer.pick(this.map, x, y);
    if (tile !== this.hover) {
      this.hover = tile;
      this.options.onHover(tile);
      this.schedule();
    }
  };

  private readonly onUp = (e: PointerEvent): void => {
    if (this.canvas.hasPointerCapture(e.pointerId)) this.canvas.releasePointerCapture(e.pointerId);
    const wasClick = this.drag !== undefined && !this.drag.moved && e.type === 'pointerup';
    this.drag = undefined;
    if (wasClick && this.map && this.options.onSelect) {
      const { x, y } = this.local(e);
      this.options.onSelect(this.renderer.pick(this.map, x, y));
    }
  };

  private readonly onLeave = (): void => {
    if (this.hover) {
      this.hover = null;
      this.options.onHover(null);
      this.schedule();
    }
  };

  private readonly onWheel = (e: WheelEvent): void => {
    e.preventDefault();
    const { x, y } = this.local(e);
    this.zoomAt(Math.exp(-e.deltaY * 0.0015), x, y);
  };
}
