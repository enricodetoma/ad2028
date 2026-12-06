/**
 * The host's side of an online game (Stage 3 steps 3.7, 3.9, 3.10): it owns the authoritative engine
 * (behind a `Transport`), collects every human seat's orders for the turn, resolves when all online
 * seats are ready or the timer expires, and sends each seat only its own filtered view and events.
 *
 * It knows nothing about sockets: messages go out through `send`, and incoming ones are handed to
 * `guestMessage`. A seat that is offline never blocks the room; after a few missed turns the AI takes
 * the seat over, and the returning player gets it back.
 */
import { EngineError } from './core-game';
import {
  PROTOCOL_VERSION,
  type ErrorCode,
  type GameConfig,
  type GameEvent,
  type Order,
  type PlayerViewMsg,
  type RulesMsg,
  type TurnResolvedMsg,
} from './protocol';
import { parseGuestMsg, versionOk, type HostToGuest } from './net-protocol';
import type { Request, Response, Transport } from './session';

export interface Clock {
  now(): number;
  /** Schedules `cb`; returns a function that cancels it. */
  setTimeout(cb: () => void, ms: number): () => void;
}

/** Guests receive status updates at most this often. */
export const STATUS_COALESCE_MS = 250;

export const systemClock: Clock = {
  now: () => Date.now(),
  setTimeout: (cb, ms) => {
    const id = setTimeout(cb, ms);
    return () => clearTimeout(id);
  },
};

export interface CoordinatorOptions {
  transport: Transport;
  config: GameConfig;
  /** Seats played by remote people (seat 0 is always the host). */
  guestSeats: readonly number[];
  /** Level the AI uses when it takes a seat over. */
  aiLevel: 'easy' | 'normal' | 'hard';
  /** Seconds per turn, or `null` for no timer. */
  timerSeconds: number | null;
  /** Missed turns after which the AI takes an absent seat over. */
  missedBeforeAi: number;
  clock: Clock;
  /** Delivers a message to a guest seat. */
  send(seat: number, msg: HostToGuest): void;
}

export interface Resolution {
  /** What the host seat saw. */
  result: TurnResolvedMsg;
  hostEvents: GameEvent[];
}

async function call<T>(t: Transport, req: Request): Promise<T> {
  const res: Response = await t.request(req);
  if (!res.ok) {
    throw res.code === 'engine.unexpected'
      ? new Error('engine.unexpected')
      : new EngineError(res.code);
  }
  return res.value as T;
}

export class HostCoordinator {
  turn = 1;
  deadline: number | null = null;
  private rules: RulesMsg | undefined;
  private readonly submitted = new Set<number>();
  private readonly online = new Set<number>();
  private readonly missed = new Map<number, number>();
  private readonly aiTaken = new Set<number>();
  private cancelTimer: (() => void) | undefined;
  private resolving = false;
  private statusPending = false;
  private readonly teams = new Map<number, number>();
  private readonly eliminated = new Set<number>();
  private readonly lastPing = new Map<number, number>();
  private readonly pingCbs: ((from: number, q: number, r: number) => void)[] = [];
  private readonly listeners: ((r: Resolution) => void)[] = [];
  private readonly statusListeners: (() => void)[] = [];

  constructor(private readonly o: CoordinatorOptions) {}

  onResolved(cb: (r: Resolution) => void): void {
    this.listeners.push(cb);
  }

  /** Called whenever the set of seats we are waiting for changes (UI hint). */
  onStatus(cb: () => void): void {
    this.statusListeners.push(cb);
  }

  /** Called when a teammate (or a guest on the host's team) pings a hex for the host. */
  onPing(cb: (from: number, q: number, r: number) => void): void {
    this.pingCbs.push(cb);
  }

  /** Points at a hex for the host's teammates. */
  async localPing(q: number, r: number): Promise<void> {
    await this.distributePing(0, q, r);
  }

  private async teamOf(seat: number): Promise<number | undefined> {
    if (!this.teams.has(seat)) this.teams.set(seat, (await this.view(seat)).team);
    return this.teams.get(seat);
  }

  /** Map pings go to teammates only, at most one per second per seat. */
  private async distributePing(from: number, q: number, r: number): Promise<void> {
    const now = this.o.clock.now();
    if (now - (this.lastPing.get(from) ?? -Infinity) < 1000) return;
    this.lastPing.set(from, now);
    const mine = await this.teamOf(from);
    if (mine === undefined) return;
    const msg = { type: 'map_ping' as const, protocol_version: PROTOCOL_VERSION, from, q, r };
    for (const seat of this.online) {
      if (seat === from) continue;
      if ((await this.teamOf(seat)) !== mine) continue;
      if (seat === 0) for (const cb of this.pingCbs) cb(from, q, r);
      else this.o.send(seat, msg);
    }
  }

  /** Number of online human seats that have not submitted yet. */
  get waiting(): number {
    return [...this.required()].filter((s) => !this.submitted.has(s)).length;
  }

  get seatsOnline(): readonly number[] {
    return [...this.online];
  }

  hasSubmitted(seat: number): boolean {
    return this.submitted.has(seat);
  }

  /** Creates the game and tells every connected guest it begins. */
  async start(): Promise<PlayerViewMsg> {
    await call(this.o.transport, { op: 'new', config: this.o.config });
    this.rules = await call<RulesMsg>(this.o.transport, { op: 'rules' });
    this.online.add(0);
    this.turn = 1;
    this.eliminated.clear();
    this.armTimer();
    for (const seat of this.o.guestSeats) {
      if (this.online.has(seat)) await this.sendStart(seat);
    }
    return this.view(0);
  }

  /** Re-attaches to a game restored from a save (host reload): same state, fresh turn timer. */
  async resume(save: string): Promise<PlayerViewMsg> {
    await call(this.o.transport, { op: 'load', save });
    this.rules = await call<RulesMsg>(this.o.transport, { op: 'rules' });
    this.online.add(0);
    const v = await this.view(0);
    this.turn = v.turn;
    this.eliminated.clear();
    if (v.own.asi?.eliminated) this.eliminated.add(0);
    for (const r of v.rivals) {
      if (r.eliminated) this.eliminated.add(r.id);
    }
    this.submitted.clear();
    this.armTimer();
    return v;
  }

  private async view(seat: number): Promise<PlayerViewMsg> {
    return call(this.o.transport, { op: 'view', player: seat });
  }

  private required(): Set<number> {
    const req = new Set<number>();
    if (!this.eliminated.has(0)) req.add(0);
    for (const s of this.online) {
      if (!this.aiTaken.has(s) && !this.eliminated.has(s)) req.add(s);
    }
    return req;
  }

  private armTimer(): void {
    this.cancelTimer?.();
    this.cancelTimer = undefined;
    this.deadline = null;
    if (this.o.timerSeconds === null) return;
    const ms = this.o.timerSeconds * 1000;
    this.deadline = this.o.clock.now() + ms;
    this.cancelTimer = this.o.clock.setTimeout(() => void this.resolve(true), ms);
  }

  private notify(): void {
    for (const cb of this.statusListeners) cb();
  }

  /**
   * Tells guests who is still being waited for. Local listeners hear it at once; guests get at most one
   * update per `STATUS_COALESCE_MS` so a turn costs O(players) messages, not O(players²).
   */
  private broadcastStatus(): void {
    this.notify();
    if (this.statusPending) return;
    this.statusPending = true;
    this.o.clock.setTimeout(() => {
      this.statusPending = false;
      const waiting = this.waiting;
      for (const seat of this.online) {
        if (seat === 0) continue;
        this.o.send(seat, {
          type: 'status',
          protocol_version: PROTOCOL_VERSION,
          turn: this.turn,
          waiting,
          deadline: this.deadline,
        });
      }
    }, STATUS_COALESCE_MS);
  }

  private err(seat: number, code: ErrorCode): void {
    this.o.send(seat, { type: 'error', protocol_version: PROTOCOL_VERSION, code });
  }

  private async sendStart(seat: number): Promise<void> {
    if (!this.rules) return;
    this.o.send(seat, {
      type: 'game_start',
      protocol_version: PROTOCOL_VERSION,
      seat,
      rules: this.rules,
      view: await this.view(seat),
      deadline: this.deadline,
    });
  }

  /** A guest connected (or reconnected): give the seat back if the AI had it, send a fresh view. */
  async seatConnected(seat: number): Promise<void> {
    if (!this.o.guestSeats.includes(seat) || !this.rules) return;
    this.online.add(seat);
    this.missed.set(seat, 0);
    if (this.aiTaken.delete(seat))
      await call(this.o.transport, { op: 'set_seat', player: seat, kind: 'human' });
    this.o.send(seat, {
      type: 'view_snapshot',
      protocol_version: PROTOCOL_VERSION,
      seat,
      rules: this.rules,
      view: await this.view(seat),
      deadline: this.deadline,
      submitted: this.submitted.has(seat),
    });
    this.broadcastStatus();
  }

  /** A guest left. An offline seat does not block the turn. */
  async seatDisconnected(seat: number): Promise<void> {
    this.online.delete(seat);
    this.broadcastStatus();
    await this.maybeResolve();
  }

  /** The first start (lobby → game) for guests that were already connected. */
  async guestsReady(seats: readonly number[]): Promise<void> {
    for (const s of seats) this.online.add(s);
    for (const s of seats) await this.sendStart(s);
    this.broadcastStatus();
  }

  /** The host player's own orders (also marks the host ready). */
  async localSubmit(orders: readonly Order[]): Promise<void> {
    await call(this.o.transport, { op: 'submit', player: 0, orders: [...orders] });
    this.submitted.add(0);
    this.broadcastStatus();
    await this.maybeResolve();
  }

  /** An inbound frame from a guest (already attributed to `seat` by the relay). */
  async guestMessage(seat: number, raw: string): Promise<void> {
    const msg = parseGuestMsg(raw);
    if (!msg) return this.err(seat, 'game.bad_orders');
    if (!versionOk(msg)) return this.err(seat, 'protocol.version_mismatch');
    if (!this.rules) return this.err(seat, 'game.not_started');
    try {
      switch (msg.type) {
        case 'submit_orders':
          if (msg.turn !== this.turn) return this.err(seat, 'game.stale_turn');
          if (this.aiTaken.has(seat)) return this.err(seat, 'game.not_a_human_seat');
          await call(this.o.transport, { op: 'submit', player: seat, orders: msg.orders });
          this.submitted.add(seat);
          this.o.send(seat, {
            type: 'order_ack',
            protocol_version: PROTOCOL_VERSION,
            turn: this.turn,
          });
          this.broadcastStatus();
          await this.maybeResolve();
          return;
        case 'query_sites':
          this.o.send(seat, {
            type: 'sites',
            protocol_version: PROTOCOL_VERSION,
            kind: msg.kind,
            ...(msg.layer ? { layer: msg.layer } : {}),
            sites: await call<[number, number][]>(this.o.transport, {
              op: 'valid_sites',
              player: seat,
              kind: msg.kind,
              ...(msg.layer ? { layer: msg.layer } : {}),
            }),
          });
          return;
        case 'request_view':
          await this.seatConnected(seat);
          return;
        case 'ping_map':
          await this.distributePing(seat, msg.q, msg.r);
          return;
      }
    } catch (e) {
      this.err(seat, e instanceof EngineError ? e.code : 'game.bad_orders');
    }
  }

  private async maybeResolve(): Promise<void> {
    if (this.resolving) return;
    if ([...this.required()].every((s) => this.submitted.has(s))) await this.resolve(false);
  }

  /** Resolves the turn now. `expired` marks seats that did not submit as having missed it. */
  async resolve(expired: boolean): Promise<void> {
    if (this.resolving || !this.rules) return;
    this.resolving = true;
    try {
      this.cancelTimer?.();
      // Seats that did not play this turn: offline guests, or online ones when the timer ran out.
      for (const seat of this.o.guestSeats) {
        if (this.submitted.has(seat) || this.aiTaken.has(seat)) continue;
        if (this.online.has(seat) && !expired) continue;
        const n = (this.missed.get(seat) ?? 0) + 1;
        this.missed.set(seat, n);
        if (n >= this.o.missedBeforeAi) {
          await call(this.o.transport, { op: 'set_seat', player: seat, kind: this.o.aiLevel });
          this.aiTaken.add(seat);
        }
      }
      const result = await call<TurnResolvedMsg>(this.o.transport, { op: 'resolve' });
      this.submitted.clear();
      this.turn = result.turn;
      for (const ev of result.events['0'] ?? []) {
        if (ev.type === 'player_eliminated') this.eliminated.add(ev.player);
      }
      this.armTimer();
      for (const seat of this.online) {
        if (seat === 0) continue;
        const v = await this.view(seat);
        if (v.own.asi?.eliminated) this.eliminated.add(seat);
        this.o.send(seat, {
          type: 'turn_resolved',
          protocol_version: PROTOCOL_VERSION,
          resolved: result.resolved,
          turn: result.turn,
          events: result.events[String(seat)] ?? [],
          view: v,
          deadline: this.deadline,
        });
      }
      const resolution: Resolution = { result, hostEvents: result.events['0'] ?? [] };
      for (const cb of this.listeners) cb(resolution);
      this.notify();
    } finally {
      this.resolving = false;
    }
  }

  async hostView(): Promise<PlayerViewMsg> {
    return this.view(0);
  }

  async hostSites(
    kind: string,
    layer?: 'mars' | 'titan' | 'ceres' | 'europa' | 'pluto',
  ): Promise<[number, number][]> {
    return call(this.o.transport, {
      op: 'valid_sites',
      player: 0,
      kind,
      ...(layer ? { layer } : {}),
    });
  }

  hostRules(): RulesMsg | undefined {
    return this.rules;
  }

  async save(): Promise<string> {
    return call(this.o.transport, { op: 'save' });
  }

  stop(): void {
    this.cancelTimer?.();
  }
}
