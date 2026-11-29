/**
 * Pan / zoom / hover controller that owns a `MapRenderer`. The UI talks to this class, not to the
 * canvas. Pointer events cover mouse, touch and pen; wheel and `+`/`-` keys zoom.
 */
import type { MapData, Tile } from './core';
import type { MapRenderer, ViewState } from './renderer';

export interface MapViewOptions {
  onHover: (tile: Tile | null) => void;
}

export class MapViewController {
  private map: MapData | undefined;
  private view: ViewState = { cx: 0, cy: 0, scale: 10 };
  private fitScale = 10;
  private hover: Tile | null = null;
  private drag: { x: number; y: number; moved: boolean } | undefined;
  private frame = 0;
  private readonly observer: ResizeObserver;
  private readonly canvas: HTMLElement;

  constructor(
    private readonly container: HTMLElement,
    private readonly renderer: MapRenderer,
    private readonly options: MapViewOptions,
  ) {
    const canvas = renderer.mount(container);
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

  /** Re-centres and zooms to show the whole map. */
  refit(): void {
    if (!this.map) return;
    this.view = this.renderer.fit(this.map);
    this.fitScale = this.view.scale;
    this.schedule();
  }

  /** Zooms by a factor around a viewport point (CSS pixels relative to the canvas). */
  zoomAt(factor: number, x: number, y: number): void {
    const rect = this.container.getBoundingClientRect();
    const { cx, cy, scale } = this.view;
    const next = Math.max(this.fitScale * 0.5, Math.min(90, scale * factor));
    const wx = (x - rect.width / 2) / scale + cx;
    const wy = (y - rect.height / 2) / scale + cy;
    this.view = {
      scale: next,
      cx: wx - (x - rect.width / 2) / next,
      cy: wy - (y - rect.height / 2) / next,
    };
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
    this.renderer.resize(Math.max(1, rect.width), Math.max(1, rect.height));
    if (this.map) {
      const before = this.fitScale;
      const fitted = this.renderer.fit(this.map);
      this.fitScale = fitted.scale;
      // Keep the same relative zoom when the window changes size.
      this.view = { ...this.view, scale: this.view.scale * (fitted.scale / before) };
    }
    this.schedule();
  }

  private schedule(): void {
    if (this.frame !== 0) return;
    this.frame = requestAnimationFrame(() => {
      this.frame = 0;
      if (!this.map) return;
      this.renderer.setView(this.view);
      this.renderer.draw({
        map: this.map,
        hover: this.hover ? { q: this.hover.q, r: this.hover.r } : null,
      });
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
      this.view = {
        ...this.view,
        cx: this.view.cx - dx / this.view.scale,
        cy: this.view.cy - dy / this.view.scale,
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
    this.drag = undefined;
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
