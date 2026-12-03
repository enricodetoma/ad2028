/**
 * The seam between the UI and the game (Stage 3 step 3.6 in embryo): the UI talks to a
 * `GameSession`, which today is a `LocalSession` running the engine in a Web Worker so the AI never
 * blocks the interface. Online sessions (host and guest) will implement the same interface.
 *
 * Requests and responses are plain JSON-able objects, so the same host code runs in a worker, in
 * the main thread (tests) or behind a relay.
 */
import { loadCore } from './core';
import { Engine, EngineError } from './core-game';
import type {
  ErrorCode,
  GameConfig,
  Order,
  PlayerViewMsg,
  RulesMsg,
  TurnResolvedMsg,
} from './protocol';

export type Request =
  | { op: 'new'; config: GameConfig }
  | { op: 'load'; save: string }
  | { op: 'rules' }
  | { op: 'view'; player: number }
  | {
      op: 'valid_sites';
      player: number;
      kind: string;
      layer?: 'mars' | 'titan' | 'ceres' | 'europa' | 'pluto';
    }
  | { op: 'submit'; player: number; orders: Order[] }
  | { op: 'resolve' }
  | { op: 'set_seat'; player: number; kind: string }
  | { op: 'save' };

export type Response =
  { ok: true; value: unknown } | { ok: false; code: ErrorCode | 'engine.unexpected' };

/** Executes requests against one engine. Used by the worker and by in-process tests. */
export class GameHost {
  private engine: Engine | undefined;

  constructor(private readonly wasm?: BufferSource) {}

  async handle(req: Request): Promise<Response> {
    try {
      return { ok: true, value: await this.run(req) };
    } catch (e) {
      if (e instanceof EngineError) return { ok: false, code: e.code };
      console.error(e);
      return { ok: false, code: 'engine.unexpected' };
    }
  }

  private current(): Engine {
    if (!this.engine) throw new EngineError('game.invalid_config');
    return this.engine;
  }

  private async run(req: Request): Promise<unknown> {
    switch (req.op) {
      case 'new':
        this.engine?.dispose();
        this.engine = await Engine.create(req.config, this.wasm);
        return null;
      case 'load':
        this.engine?.dispose();
        this.engine = await Engine.load(req.save, this.wasm);
        return null;
      case 'rules':
        await loadCore(this.wasm);
        return Engine.rules();
      case 'view':
        return this.current().view(req.player);
      case 'valid_sites':
        return this.current().validSites(req.player, req.kind, req.layer);
      case 'submit':
        this.current().submit(req.player, req.orders);
        return null;
      case 'resolve':
        return this.current().resolve();
      case 'set_seat':
        this.current().setSeat(req.player, req.kind);
        return null;
      case 'save':
        return this.current().save();
    }
  }
}

/** A way to send a request somewhere and get its response. */
export interface Transport {
  request(req: Request): Promise<Response>;
  close(): void;
}

/** Runs the host in the same thread (tests, or when workers are unavailable). */
export function loopbackTransport(wasm?: BufferSource): Transport {
  const host = new GameHost(wasm);
  return { request: (req) => host.handle(req), close: () => undefined };
}

/** Runs the host in a module Web Worker. */
export function workerTransport(worker: Worker): Transport {
  let nextId = 1;
  const waiting = new Map<number, (r: Response) => void>();
  worker.addEventListener('message', (e: MessageEvent<{ id: number; response: Response }>) => {
    waiting.get(e.data.id)?.(e.data.response);
    waiting.delete(e.data.id);
  });
  return {
    request: (req) =>
      new Promise((resolve) => {
        const id = nextId++;
        waiting.set(id, resolve);
        worker.postMessage({ id, req });
      }),
    close: () => worker.terminate(),
  };
}

/** What the UI may show about an online game. */
export interface SessionStatus {
  connection: 'open' | 'reconnecting' | 'closed';
  /** Guests only: whether the host is connected. */
  hostOnline: boolean;
  /** Online seats that have not submitted their orders for this turn. */
  waiting: number | null;
  /** Epoch milliseconds at which the turn resolves anyway. */
  deadline: number | null;
}

/** What the UI uses. Rejects with `EngineError` (a stable code). */
export interface GameSession {
  readonly seat: number;
  /** Turns that resolved without this player pressing End turn (timer, or caught up after a reconnect). */
  onPush?(cb: (result: TurnResolvedMsg) => void): void;
  /** Online sessions: point a hex out to teammates, and hear their pings. */
  ping?(q: number, r: number): void;
  onPing?(cb: (from: number, q: number, r: number) => void): void;
  /** Online sessions report who we are waiting for. */
  onStatus?(cb: (status: SessionStatus) => void): void;
  rules(): Promise<RulesMsg>;
  view(): Promise<PlayerViewMsg>;
  validSites(
    kind: string,
    layer?: 'mars' | 'titan' | 'ceres' | 'europa' | 'pluto',
  ): Promise<[number, number][]>;
  /** Submits the drafted orders and resolves the turn. */
  endTurn(orders: readonly Order[]): Promise<TurnResolvedMsg>;
  save(): Promise<string>;
  close(): void;
}

async function call<T>(t: Transport, req: Request): Promise<T> {
  const res = await t.request(req);
  if (!res.ok) {
    throw res.code === 'engine.unexpected'
      ? new Error('engine.unexpected')
      : new EngineError(res.code);
  }
  return res.value as T;
}

/** Single-player session: one human seat, engine in a worker (or loopback). */
export class LocalSession implements GameSession {
  readonly seat = 0;

  private constructor(private readonly transport: Transport) {}

  static async create(transport: Transport, config: GameConfig): Promise<LocalSession> {
    await call(transport, { op: 'new', config });
    return new LocalSession(transport);
  }

  static async load(transport: Transport, save: string): Promise<LocalSession> {
    await call(transport, { op: 'load', save });
    return new LocalSession(transport);
  }

  rules(): Promise<RulesMsg> {
    return call(this.transport, { op: 'rules' });
  }

  view(): Promise<PlayerViewMsg> {
    return call(this.transport, { op: 'view', player: this.seat });
  }

  validSites(
    kind: string,
    layer?: 'mars' | 'titan' | 'ceres' | 'europa' | 'pluto',
  ): Promise<[number, number][]> {
    return call(this.transport, {
      op: 'valid_sites',
      player: this.seat,
      kind,
      ...(layer ? { layer } : {}),
    });
  }

  async endTurn(orders: readonly Order[]): Promise<TurnResolvedMsg> {
    await call(this.transport, { op: 'submit', player: this.seat, orders: [...orders] });
    return call(this.transport, { op: 'resolve' });
  }

  save(): Promise<string> {
    return call(this.transport, { op: 'save' });
  }

  close(): void {
    this.transport.close();
  }
}
