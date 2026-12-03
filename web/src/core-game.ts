/**
 * Typed host of the game engine: the only other module (besides `core.ts`) that touches the WASM
 * glue. It owns one `GameHandle` and speaks the JSON protocol of `protocol.ts`; the UI never sees
 * raw WASM objects.
 */
import { GameHandle } from './wasm/ad2028_wasm.js';
import { loadCore } from './core';
import {
  PROTOCOL_VERSION,
  type ErrorCode,
  type GameConfig,
  type Order,
  type PlayerViewMsg,
  type RulesMsg,
  type TurnResolvedMsg,
} from './protocol';

/** An engine failure with a stable code (translated by the UI as `error.<code>`). */
export class EngineError extends Error {
  readonly code: ErrorCode;

  constructor(code: ErrorCode) {
    super(code);
    this.name = 'EngineError';
    this.code = code;
  }
}

function fail(e: unknown): never {
  if (typeof e === 'string') throw new EngineError(e as ErrorCode);
  throw e;
}

function guard<T>(f: () => T): T {
  try {
    return f();
  } catch (e) {
    return fail(e);
  }
}

/** Synchronous engine facade. Call `loadCore()` (or `loadEngine`) first. */
export class Engine {
  private constructor(private handle: GameHandle) {}

  static async create(config: GameConfig, wasm?: BufferSource): Promise<Engine> {
    await loadCore(wasm);
    return new Engine(guard(() => new GameHandle(JSON.stringify(config))));
  }

  static async load(save: string, wasm?: BufferSource): Promise<Engine> {
    await loadCore(wasm);
    return new Engine(guard(() => GameHandle.load(save)));
  }

  static protocolVersion(): number {
    return GameHandle.protocol_version();
  }

  static rules(): RulesMsg {
    const msg = JSON.parse(GameHandle.rules()) as RulesMsg;
    if (msg.protocol_version !== PROTOCOL_VERSION) {
      throw new EngineError('protocol.version_mismatch');
    }
    return msg;
  }

  get turn(): number {
    return this.handle.turn();
  }

  get players(): number {
    return this.handle.players();
  }

  isHuman(player: number): boolean {
    return this.handle.seat_is_human(player);
  }

  stateHash(): string {
    return this.handle.state_hash();
  }

  view(player: number): PlayerViewMsg {
    return JSON.parse(guard(() => this.handle.view(player))) as PlayerViewMsg;
  }

  submit(player: number, orders: readonly Order[]): void {
    guard(() => this.handle.submit(player, JSON.stringify(orders)));
  }

  validSites(
    player: number,
    kind: string,
    layer?: 'mars' | 'titan' | 'ceres' | 'europa' | 'pluto',
  ): [number, number][] {
    const flat = guard(() =>
      layer === 'ceres' || layer === 'europa' || layer === 'pluto'
        ? this.handle.valid_sites_surface(layer, player, kind)
        : layer === 'titan'
          ? this.handle.valid_sites_titan(player, kind)
          : layer === 'mars'
            ? this.handle.valid_sites_mars(player, kind)
            : this.handle.valid_sites(player, kind),
    );
    const out: [number, number][] = [];
    for (let i = 0; i + 1 < flat.length; i += 2) out.push([flat[i] ?? 0, flat[i + 1] ?? 0]);
    return out;
  }

  setSeat(player: number, kind: string): void {
    guard(() => this.handle.set_seat(player, kind));
  }

  resolve(): TurnResolvedMsg {
    return JSON.parse(guard(() => this.handle.resolve())) as TurnResolvedMsg;
  }

  save(): string {
    return this.handle.save();
  }

  dispose(): void {
    this.handle.free();
  }
}
