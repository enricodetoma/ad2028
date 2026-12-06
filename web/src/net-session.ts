/**
 * Online sessions (Stage 3 steps 3.6–3.9): `HostSession` runs the authoritative engine through a
 * `HostCoordinator` and talks to the relay; `GuestSession` has no engine at all, it renders the
 * views it is sent and submits orders. Both implement `GameSession`, so the UI does not know
 * whether a game is local or online.
 */
import {
  RELAY_PROTOCOL_VERSION,
  type ClientMsg,
  type RoomStatus,
  type SeatInfo,
  type ServerMsg,
} from '../../server/src/protocol';
import { EngineError } from './core-game';
import { HostCoordinator, type Clock } from './host-coordinator';
import { parseHostMsg, versionOk, type GuestToHost, type HostToGuest } from './net-protocol';
import {
  PROTOCOL_VERSION,
  type ErrorCode,
  type GameConfig,
  type Order,
  type PlayerViewMsg,
  type RulesMsg,
  type TurnResolvedMsg,
  type VictoryModeKey,
} from './protocol';
import type { LinkStatus, RelayLink } from './relay-client';
import type { GameSession, SessionStatus, Transport } from './session';

export interface LobbyState {
  seats: SeatInfo[];
  status: RoomStatus;
  /** Guests: the host started the game. */
  started: boolean;
  /** Last relay error code, if any (`relay.*`). */
  error?: string;
}

type Connect = (hello: () => ClientMsg) => RelayLink;

function connection(s: LinkStatus): SessionStatus['connection'] {
  return s === 'open' || s === 'connecting' ? 'open' : s === 'closed' ? 'closed' : 'reconnecting';
}

export interface HostSessionOptions {
  connect: Connect;
  hostToken: string;
  room: string;
  transport: Transport;
  clock: Clock;
  /** Total seats, host included. */
  seatCount: number;
  aiLevel: 'easy' | 'normal' | 'hard';
  timerSeconds: number | null;
  missedBeforeAi: number;
  seed: string;
  radius: number;
  victoryMode?: VictoryModeKey;
  asiEnabled?: boolean;
  teams?: (number | null)[];
  /** Called after every resolved turn with the engine save (autosave). */
  onSave?(save: string): void;
}

export class HostSession implements GameSession {
  readonly seat = 0;
  seats: SeatInfo[] = [];
  roomStatus: RoomStatus = 'lobby';
  private link: RelayLink;
  private coordinator: HostCoordinator | undefined;
  private lastError: string | undefined;
  private readonly teamBySeat = new Map<number, number>();
  private linkStatus: LinkStatus = 'connecting';
  private pendingEnd: ((r: TurnResolvedMsg) => void) | undefined;
  private readonly lobbyCbs: ((s: LobbyState) => void)[] = [];
  private pushCb: ((r: TurnResolvedMsg) => void) | undefined;
  private pingCb: ((from: number, q: number, r: number) => void) | undefined;
  private statusCb: ((s: SessionStatus) => void) | undefined;

  constructor(private readonly o: HostSessionOptions) {
    this.link = o.connect(() => ({
      type: 'hello',
      protocol_version: RELAY_PROTOCOL_VERSION,
      role: 'host',
      host_token: o.hostToken,
    }));
    this.link.onMessage((m) => void this.handle(m));
    this.link.onStatus((s) => {
      this.linkStatus = s;
      this.emitStatus();
    });
  }

  // ---- lobby ----------------------------------------------------------------

  onLobby(cb: (s: LobbyState) => void): void {
    this.lobbyCbs.push(cb);
    cb(this.lobby());
  }

  private lobby(): LobbyState {
    return {
      seats: this.seats,
      status: this.roomStatus,
      started: this.coordinator !== undefined,
      ...(this.lastError !== undefined ? { error: this.lastError } : {}),
    };
  }

  private emitLobby(): void {
    for (const cb of this.lobbyCbs) cb(this.lobby());
  }

  /** Opens or closes an AI seat while in the lobby (a claimed seat chosen as AI kicks its guest). */
  setSeat(seat: number, kind: 'open' | 'ai'): void {
    const kinds = this.seats
      .slice(1)
      .map((s) => (s.seat === seat ? kind : s.kind === 'ai' ? 'ai' : 'open'));
    this.link.send({ type: 'configure', seats: kinds as ('open' | 'ai')[] });
  }

  /** Lobby team of a seat (`null` = alone). Teammates share vision and the Mars unlock. */
  setTeam(seat: number, team: number | null): void {
    if (team === null) this.teamBySeat.delete(seat);
    else this.teamBySeat.set(seat, team);
    this.emitLobby();
  }

  teamOf(seat: number): number | null {
    return this.teamBySeat.get(seat) ?? null;
  }

  /** Starts the game with the guests that are connected now; empty seats are played by the AI. */
  async startGame(): Promise<PlayerViewMsg> {
    const guestSeats = this.seats.filter((s) => s.kind === 'guest').map((s) => s.seat);
    const seats = Array.from({ length: this.o.seatCount }, (_, i) =>
      i === 0 || guestSeats.includes(i) ? ('human' as const) : this.o.aiLevel,
    );
    const config: GameConfig = {
      seed: this.o.seed,
      radius: this.o.radius,
      players: this.o.seatCount,
      seats,
      ...(this.o.victoryMode ? { victory_mode: this.o.victoryMode } : {}),
      ...(this.o.asiEnabled || this.o.victoryMode === 'asi_crisis' ? { asi_enabled: true } : {}),
      ...(this.o.victoryMode === 'mars_scenario' ? { kit: 'mars_start' } : {}),
      ...(this.o.victoryMode === 'titan_scenario' ? { kit: 'titan_start' } : {}),
      ...(this.o.victoryMode === 'ceres_scenario' ? { kit: 'ceres_start' } : {}),
      ...(this.o.victoryMode === 'europa_scenario' ? { kit: 'europa_start' } : {}),
      ...(this.o.victoryMode === 'pluto_scenario' ? { kit: 'pluto_start' } : {}),
      ...(this.o.victoryMode === 'asi_crisis' ? { kit: 'asi_crisis' } : {}),
      ...(this.o.teams ? { teams: this.o.teams } : this.teamsFromLobby()),
    };
    this.coordinator = new HostCoordinator({
      transport: this.o.transport,
      config,
      guestSeats,
      aiLevel: this.o.aiLevel,
      timerSeconds: this.o.timerSeconds,
      missedBeforeAi: this.o.missedBeforeAi,
      clock: this.o.clock,
      send: (seat, msg) => this.sendTo(seat, msg),
    });
    this.wire(this.coordinator);
    const view = await this.coordinator.start();
    this.link.send({ type: 'start' });
    const connected = this.seats
      .filter((s) => s.kind === 'guest' && s.connected)
      .map((s) => s.seat);
    await this.coordinator.guestsReady(connected);
    void this.autosave();
    this.emitLobby();
    return view;
  }

  private teamsFromLobby(): { teams: (number | null)[] } | Record<string, never> {
    if (this.teamBySeat.size === 0) return {};
    return {
      teams: Array.from({ length: this.o.seatCount }, (_, i) => this.teamBySeat.get(i) ?? null),
    };
  }

  /** After a host reload: continue the saved game and re-announce ourselves to the guests. */
  async resumeGame(save: string, guestSeats: readonly number[]): Promise<PlayerViewMsg> {
    this.coordinator = new HostCoordinator({
      transport: this.o.transport,
      config: { seed: this.o.seed, radius: this.o.radius, players: this.o.seatCount },
      guestSeats,
      aiLevel: this.o.aiLevel,
      timerSeconds: this.o.timerSeconds,
      missedBeforeAi: this.o.missedBeforeAi,
      clock: this.o.clock,
      send: (seat, msg) => this.sendTo(seat, msg),
    });
    this.wire(this.coordinator);
    const view = await this.coordinator.resume(save);
    await this.syncPresence();
    this.emitLobby();
    return view;
  }

  private wire(c: HostCoordinator): void {
    c.onStatus(() => this.emitStatus());
    c.onPing((from, q, r) => this.pingCb?.(from, q, r));
    c.onResolved((r) => {
      void this.autosave();
      // The UI only gets the host seat's own events, like any other seat.
      const own: TurnResolvedMsg = { ...r.result, events: { '0': r.hostEvents } };
      if (this.pendingEnd) {
        const done = this.pendingEnd;
        this.pendingEnd = undefined;
        done(own);
      } else this.pushCb?.(own);
    });
  }

  private async autosave(): Promise<void> {
    if (this.o.onSave && this.coordinator) this.o.onSave(await this.coordinator.save());
  }

  private sendTo(seat: number, msg: HostToGuest): void {
    this.link.send({ type: 'forward', to: seat, payload: JSON.stringify(msg) });
  }

  private async handle(m: ServerMsg): Promise<void> {
    switch (m.type) {
      case 'welcome':
      case 'presence':
        this.seats = m.seats;
        this.roomStatus = m.status;
        await this.syncPresence();
        this.emitLobby();
        return;
      case 'forwarded':
        if (typeof m.from === 'number') await this.coordinator?.guestMessage(m.from, m.payload);
        return;
      case 'error':
        this.lastError = m.code;
        this.emitLobby();
        return;
      case 'pong':
        return;
    }
  }

  private async syncPresence(): Promise<void> {
    const c = this.coordinator;
    if (!c) return;
    const online = new Set(c.seatsOnline);
    for (const s of this.seats) {
      if (s.kind !== 'guest') continue;
      if (s.connected && !online.has(s.seat)) await c.seatConnected(s.seat);
      if (!s.connected && online.has(s.seat)) await c.seatDisconnected(s.seat);
    }
  }

  // ---- GameSession -------------------------------------------------------------

  private started(): HostCoordinator {
    if (!this.coordinator) throw new EngineError('game.not_started');
    return this.coordinator;
  }

  async rules(): Promise<RulesMsg> {
    const r = this.started().hostRules();
    if (!r) throw new EngineError('game.not_started');
    return r;
  }

  view(): Promise<PlayerViewMsg> {
    return this.started().hostView();
  }

  validSites(
    kind: string,
    layer?: 'mars' | 'titan' | 'ceres' | 'europa' | 'pluto',
  ): Promise<[number, number][]> {
    return this.started().hostSites(kind, layer);
  }

  async endTurn(orders: readonly Order[]): Promise<TurnResolvedMsg> {
    const c = this.started();
    const result = new Promise<TurnResolvedMsg>((resolve) => {
      this.pendingEnd = resolve;
    });
    try {
      await c.localSubmit(orders);
    } catch (e) {
      this.pendingEnd = undefined;
      throw e;
    }
    return result;
  }

  save(): Promise<string> {
    return this.started().save();
  }

  ping(q: number, r: number): void {
    void this.coordinator?.localPing(q, r);
  }

  onPing(cb: (from: number, q: number, r: number) => void): void {
    this.pingCb = cb;
    this.coordinator?.onPing(cb);
  }

  onPush(cb: (r: TurnResolvedMsg) => void): void {
    this.pushCb = cb;
  }

  onStatus(cb: (s: SessionStatus) => void): void {
    this.statusCb = cb;
    this.emitStatus();
  }

  private emitStatus(): void {
    this.statusCb?.({
      connection: connection(this.linkStatus),
      hostOnline: true,
      waiting: this.coordinator ? this.coordinator.waiting : null,
      deadline: this.coordinator ? this.coordinator.deadline : null,
    });
  }

  close(): void {
    this.coordinator?.stop();
    this.link.close();
  }
}

export interface GuestSessionOptions {
  connect: Connect;
  name?: string;
  /** A seat token from a previous visit, to reclaim the same seat. */
  seatToken?: string;
  /** Called when the relay hands out a seat token (keep it to reconnect). */
  onSeatToken?(token: string): void;
}

export class GuestSession implements GameSession {
  seat = -1;
  seats: SeatInfo[] = [];
  roomStatus: RoomStatus = 'lobby';
  private link: RelayLink;
  private seatToken: string | undefined;
  private rulesMsg: RulesMsg | undefined;
  private viewMsg: PlayerViewMsg | undefined;
  private deadline: number | null = null;
  private waiting: number | null = null;
  private linkStatus: LinkStatus = 'connecting';
  private hostOnline = true;
  private lastError: string | undefined;
  private pending: { turn: number; resolve: (r: TurnResolvedMsg) => void } | undefined;
  private sitesWaiters = new Map<string, (s: [number, number][]) => void>();
  private startedWaiters: (() => void)[] = [];
  private readonly lobbyCbs: ((s: LobbyState) => void)[] = [];
  private pushCb: ((r: TurnResolvedMsg) => void) | undefined;
  private statusCb: ((s: SessionStatus) => void) | undefined;
  private errorCb: ((code: ErrorCode) => void) | undefined;
  private pingCb: ((from: number, q: number, r: number) => void) | undefined;

  constructor(private readonly o: GuestSessionOptions) {
    this.seatToken = o.seatToken;
    this.link = o.connect(() => ({
      type: 'hello',
      protocol_version: RELAY_PROTOCOL_VERSION,
      role: 'guest',
      ...(this.seatToken !== undefined ? { seat_token: this.seatToken } : {}),
      ...(o.name !== undefined ? { name: o.name } : {}),
    }));
    this.link.onMessage((m) => this.handle(m));
    this.link.onStatus((s) => {
      this.linkStatus = s;
      this.emitStatus();
    });
  }

  onLobby(cb: (s: LobbyState) => void): void {
    this.lobbyCbs.push(cb);
    cb(this.lobby());
  }

  private lobby(): LobbyState {
    return {
      seats: this.seats,
      status: this.roomStatus,
      started: this.viewMsg !== undefined,
      ...(this.lastError !== undefined ? { error: this.lastError } : {}),
    };
  }

  private emitLobby(): void {
    for (const cb of this.lobbyCbs) cb(this.lobby());
  }

  /** Resolves when the host has started the game (a first view has arrived). */
  started(): Promise<void> {
    if (this.viewMsg) return Promise.resolve();
    return new Promise((resolve) => this.startedWaiters.push(resolve));
  }

  onError(cb: (code: ErrorCode) => void): void {
    this.errorCb = cb;
  }

  private toHost(msg: GuestToHost): void {
    this.link.send({ type: 'forward', to: 'host', payload: JSON.stringify(msg) });
  }

  private handle(m: ServerMsg): void {
    switch (m.type) {
      case 'welcome':
        this.seat = m.seat;
        this.seats = m.seats;
        this.roomStatus = m.status;
        this.hostOnline = m.seats[0]?.connected ?? false;
        if (m.seat_token !== undefined) {
          this.seatToken = m.seat_token;
          this.o.onSeatToken?.(m.seat_token);
        }
        // On a reconnection ask the host for a fresh view (never replay old orders blindly).
        if (this.viewMsg) this.toHost({ type: 'request_view', protocol_version: PROTOCOL_VERSION });
        this.emitLobby();
        this.emitStatus();
        return;
      case 'presence': {
        this.seats = m.seats;
        this.roomStatus = m.status;
        const hostNow = m.seats[0]?.connected ?? false;
        if (hostNow && !this.hostOnline && this.viewMsg) {
          this.toHost({ type: 'request_view', protocol_version: PROTOCOL_VERSION });
        }
        this.hostOnline = hostNow;
        this.emitLobby();
        this.emitStatus();
        return;
      }
      case 'forwarded': {
        const msg = parseHostMsg(m.payload);
        if (msg && versionOk(msg)) this.handleHost(msg);
        return;
      }
      case 'error':
        this.lastError = m.code;
        this.emitLobby();
        return;
      case 'pong':
        return;
    }
  }

  private handleHost(msg: HostToGuest): void {
    switch (msg.type) {
      case 'game_start':
      case 'view_snapshot': {
        this.rulesMsg = msg.rules;
        this.viewMsg = msg.view;
        this.deadline = msg.deadline;
        for (const w of this.startedWaiters.splice(0)) w();
        // A turn passed while we were away: release a waiting End turn with what we know.
        if (this.pending && msg.view.turn > this.pending.turn) {
          const p = this.pending;
          this.pending = undefined;
          p.resolve({
            type: 'turn_resolved',
            protocol_version: PROTOCOL_VERSION,
            resolved: p.turn,
            turn: msg.view.turn,
            events: { [String(this.seat)]: [] },
          });
        }
        this.emitLobby();
        this.emitStatus();
        return;
      }
      case 'turn_resolved': {
        this.viewMsg = msg.view;
        this.deadline = msg.deadline;
        this.waiting = null;
        const result: TurnResolvedMsg = {
          type: 'turn_resolved',
          protocol_version: PROTOCOL_VERSION,
          resolved: msg.resolved,
          turn: msg.turn,
          events: { [String(this.seat)]: msg.events },
        };
        if (this.pending) {
          const p = this.pending;
          this.pending = undefined;
          p.resolve(result);
        } else this.pushCb?.(result);
        this.emitStatus();
        return;
      }
      case 'status':
        this.waiting = msg.waiting;
        this.deadline = msg.deadline;
        this.emitStatus();
        return;
      case 'sites':
        {
          const key = msg.layer ? `${msg.layer}:${msg.kind}` : msg.kind;
          this.sitesWaiters.get(key)?.(msg.sites);
          this.sitesWaiters.delete(key);
        }
        return;
      case 'order_ack':
        return;
      case 'map_ping':
        this.pingCb?.(msg.from, msg.q, msg.r);
        return;
      case 'error':
        this.errorCb?.(msg.code);
        return;
    }
  }

  // ---- GameSession ---------------------------------------------------------------

  async rules(): Promise<RulesMsg> {
    await this.started();
    if (!this.rulesMsg) throw new EngineError('game.not_started');
    return this.rulesMsg;
  }

  async view(): Promise<PlayerViewMsg> {
    await this.started();
    if (!this.viewMsg) throw new EngineError('game.not_started');
    return this.viewMsg;
  }

  validSites(
    kind: string,
    layer?: 'mars' | 'titan' | 'ceres' | 'europa' | 'pluto',
  ): Promise<[number, number][]> {
    return new Promise((resolve) => {
      const key = layer ? `${layer}:${kind}` : kind;
      this.sitesWaiters.set(key, resolve);
      this.toHost({
        type: 'query_sites',
        protocol_version: PROTOCOL_VERSION,
        kind,
        ...(layer ? { layer } : {}),
      });
    });
  }

  endTurn(orders: readonly Order[]): Promise<TurnResolvedMsg> {
    const turn = this.viewMsg?.turn;
    if (turn === undefined) return Promise.reject(new EngineError('game.not_started'));
    return new Promise((resolve, reject) => {
      this.pending = { turn, resolve };
      this.errorCb = (code) => {
        // A refused submission (stale turn, bad orders) must not leave End turn hanging.
        if (this.pending?.turn === turn) {
          this.pending = undefined;
          reject(new EngineError(code));
        }
      };
      this.toHost({
        type: 'submit_orders',
        protocol_version: PROTOCOL_VERSION,
        turn,
        orders: [...orders],
      });
    });
  }

  ping(q: number, r: number): void {
    this.toHost({ type: 'ping_map', protocol_version: PROTOCOL_VERSION, q, r });
  }

  onPing(cb: (from: number, q: number, r: number) => void): void {
    this.pingCb = cb;
  }

  async save(): Promise<string> {
    // Guests hold no game state; the host keeps the save.
    throw new EngineError('save.bad_format');
  }

  onPush(cb: (r: TurnResolvedMsg) => void): void {
    this.pushCb = cb;
  }

  onStatus(cb: (s: SessionStatus) => void): void {
    this.statusCb = cb;
    this.emitStatus();
  }

  private emitStatus(): void {
    this.statusCb?.({
      connection: connection(this.linkStatus),
      hostOnline: this.hostOnline,
      waiting: this.waiting,
      deadline: this.deadline,
    });
  }

  close(): void {
    this.link.close();
  }
}
