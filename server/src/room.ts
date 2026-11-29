/**
 * Room logic of the relay as a pure state machine, independent of Cloudflare: the Durable Object
 * and the Node dev server are thin adapters around it, so the rules below are unit-tested without a
 * runtime. The relay holds **no game logic** (`AGENTS.md` §4.3): it manages membership, tokens and
 * forwarding, and never parses `payload`.
 *
 * Tokens are 128-bit random hex strings; only SHA-256 hashes are stored.
 */
import {
  LIMITS,
  RELAY_PROTOCOL_VERSION,
  parseClientMsg,
  type ClientMsg,
  type RelayErrorCode,
  type RoomStatus,
  type SeatInfo,
  type SeatKind,
  type ServerMsg,
} from './protocol.ts';

export interface SeatState {
  kind: SeatKind;
  tokenHash?: string;
  name: string;
}

/** Persisted room state. Contains token hashes only, never tokens. */
export interface RoomState {
  code: string;
  createdAt: number;
  lastHostSeen: number;
  status: RoomStatus;
  hostTokenHash: string;
  seats: SeatState[];
}

export interface Deps {
  hash(token: string): Promise<string>;
  randomToken(): string;
  now(): number;
}

/** One socket. The adapter owns these objects; the core fills in role and seat on `hello`. */
export interface Conn {
  id: string;
  role?: 'host' | 'guest';
  seat?: number;
  bucket: { tokens: number; ts: number };
}

export interface Effect {
  conn: string;
  msg?: ServerMsg;
  close?: boolean;
}

export function newConn(id: string, now: number): Conn {
  return { id, bucket: { tokens: LIMITS.burst, ts: now } };
}

const ALPHABET = 'ABCDEFGHJKMNPQRSTUVWXYZ23456789';

/** A room code from an unambiguous alphabet (31^6 ≈ 8.9e8 possibilities; joins are rate limited). */
export function randomRoomCode(random: (n: number) => number): string {
  let out = '';
  for (let i = 0; i < 6; i++) out += ALPHABET[random(ALPHABET.length)] ?? 'A';
  return out;
}

export function isRoomCode(s: string): boolean {
  return /^[A-HJKMNP-Z2-9]{6}$/.test(s);
}

function err(conn: Conn, code: RelayErrorCode, close = false): Effect {
  return { conn: conn.id, msg: { type: 'error', code }, ...(close ? { close: true } : {}) };
}

function cleanName(raw: string | undefined, fallback: string): string {
  // Printable characters only, collapsed whitespace, at most 24 characters.
  const t = (raw ?? '')
    .replace(/[^\p{L}\p{N} _.'-]/gu, '')
    .replace(/\s+/g, ' ')
    .trim()
    .slice(0, 24);
  return t.length > 0 ? t : fallback;
}

export class RoomCore {
  /** Seat → id of the connection that currently holds it. */
  private readonly holders = new Map<number, string>();
  private dirty = false;

  constructor(
    readonly state: RoomState,
    private readonly deps: Deps,
  ) {}

  /** Creates a room with `seatCount` seats (seat 0 is the host). Returns the host token once. */
  static async create(
    code: string,
    seatCount: number,
    deps: Deps,
  ): Promise<{ state: RoomState; hostToken: string } | undefined> {
    if (
      !Number.isInteger(seatCount) ||
      seatCount < LIMITS.minSeats ||
      seatCount > LIMITS.maxSeats
    ) {
      return undefined;
    }
    const hostToken = deps.randomToken();
    const now = deps.now();
    const seats: SeatState[] = [{ kind: 'host', name: 'Host' }];
    for (let i = 1; i < seatCount; i++) seats.push({ kind: 'open', name: '' });
    return {
      hostToken,
      state: {
        code,
        createdAt: now,
        lastHostSeen: now,
        status: 'lobby',
        hostTokenHash: await deps.hash(hostToken),
        seats,
      },
    };
  }

  /** Whether the state changed since the last call (the adapter then persists it). */
  takeDirty(): boolean {
    const d = this.dirty;
    this.dirty = false;
    return d;
  }

  /** Re-registers a connection after the adapter woke up (hibernation). */
  restore(conn: Conn): void {
    if (conn.seat !== undefined) this.holders.set(conn.seat, conn.id);
  }

  expired(now: number): boolean {
    return (
      this.state.status === 'closed' ||
      (!this.holders.has(0) && now - this.state.lastHostSeen > LIMITS.roomTtlMs)
    );
  }

  seatInfos(): SeatInfo[] {
    return this.state.seats.map((s, seat) => ({
      seat,
      kind: s.kind,
      connected: this.holders.has(seat),
      name: s.name,
    }));
  }

  private presence(): ServerMsg {
    return { type: 'presence', seats: this.seatInfos(), status: this.state.status };
  }

  private broadcast(except?: string): Effect[] {
    return [...this.holders.values()]
      .filter((id) => id !== except)
      .map((conn) => ({ conn, msg: this.presence() }));
  }

  private consume(conn: Conn): boolean {
    const now = this.deps.now();
    const b = conn.bucket;
    const [burst, rate] =
      conn.role === 'host'
        ? [LIMITS.hostBurst, LIMITS.hostPerSecond]
        : [LIMITS.burst, LIMITS.perSecond];
    b.tokens = Math.min(burst, b.tokens + ((now - b.ts) / 1000) * rate);
    b.ts = now;
    if (b.tokens < 1) return false;
    b.tokens -= 1;
    return true;
  }

  /** Handles one inbound frame from `conn`. */
  async handle(conn: Conn, raw: string): Promise<Effect[]> {
    const cap = conn.role === 'host' ? LIMITS.hostMessageBytes : LIMITS.guestMessageBytes;
    if (raw.length > cap) return [err(conn, 'relay.too_large')];
    if (!this.consume(conn)) return [err(conn, 'relay.rate_limited')];
    if (this.state.status === 'closed') return [err(conn, 'relay.room_closed', true)];
    const msg = parseClientMsg(raw);
    if (!msg) return [err(conn, 'relay.bad_message')];

    if (conn.role === undefined) {
      return msg.type === 'hello' ? this.hello(conn, msg) : [err(conn, 'relay.not_hello', true)];
    }
    switch (msg.type) {
      case 'hello':
        return [err(conn, 'relay.bad_message')];
      case 'ping':
        return [{ conn: conn.id, msg: { type: 'pong' } }];
      case 'forward':
        return this.forward(conn, msg);
      case 'configure':
        return this.configure(conn, msg);
      case 'start':
        return this.start(conn);
    }
  }

  private async hello(conn: Conn, msg: Extract<ClientMsg, { type: 'hello' }>): Promise<Effect[]> {
    if (msg.protocol_version !== RELAY_PROTOCOL_VERSION) {
      return [err(conn, 'relay.version_mismatch', true)];
    }
    const effects: Effect[] = [];
    let seat: number;
    let newToken: string | undefined;

    if (msg.role === 'host') {
      if ((await this.deps.hash(msg.host_token)) !== this.state.hostTokenHash) {
        return [err(conn, 'relay.bad_token', true)];
      }
      seat = 0;
      this.state.lastHostSeen = this.deps.now();
      this.dirty = true;
    } else if (msg.seat_token !== undefined) {
      const h = await this.deps.hash(msg.seat_token);
      const found = this.state.seats.findIndex(
        (s, i) => i > 0 && s.kind === 'guest' && s.tokenHash === h,
      );
      if (found < 0) return [err(conn, 'relay.bad_token', true)];
      seat = found;
      if (msg.name !== undefined) {
        const seatState = this.state.seats[seat];
        if (seatState) seatState.name = cleanName(msg.name, seatState.name);
        this.dirty = true;
      }
    } else {
      if (this.state.status !== 'lobby') return [err(conn, 'relay.game_started', true)];
      const open = this.state.seats.findIndex((s, i) => i > 0 && s.kind === 'open');
      if (open < 0) return [err(conn, 'relay.room_full', true)];
      seat = open;
      newToken = this.deps.randomToken();
      this.state.seats[seat] = {
        kind: 'guest',
        tokenHash: await this.deps.hash(newToken),
        name: cleanName(msg.name, `Guest ${seat}`),
      };
      this.dirty = true;
    }

    const previous = this.holders.get(seat);
    if (previous !== undefined && previous !== conn.id)
      effects.push({ conn: previous, close: true });
    conn.role = msg.role;
    conn.seat = seat;
    if (msg.role === 'host') conn.bucket.tokens = LIMITS.hostBurst;
    this.holders.set(seat, conn.id);

    effects.push({
      conn: conn.id,
      msg: {
        type: 'welcome',
        room: this.state.code,
        role: msg.role,
        seat,
        ...(newToken !== undefined ? { seat_token: newToken } : {}),
        seats: this.seatInfos(),
        status: this.state.status,
      },
    });
    effects.push(...this.broadcast(conn.id));
    return effects;
  }

  private forward(conn: Conn, msg: Extract<ClientMsg, { type: 'forward' }>): Effect[] {
    const from = conn.seat ?? 0;
    if (conn.role === 'guest') {
      if (msg.to !== 'host') return [err(conn, 'relay.not_host')];
      const host = this.holders.get(0);
      if (host === undefined) return [err(conn, 'relay.seat_offline')];
      return [{ conn: host, msg: { type: 'forwarded', from, payload: msg.payload } }];
    }
    if (msg.to === 'host') return [err(conn, 'relay.bad_message')];
    const target = this.state.seats[msg.to];
    if (!target || msg.to === 0 || target.kind !== 'guest')
      return [err(conn, 'relay.no_such_seat')];
    const holder = this.holders.get(msg.to);
    if (holder === undefined) return [err(conn, 'relay.seat_offline')];
    return [{ conn: holder, msg: { type: 'forwarded', from: 'host', payload: msg.payload } }];
  }

  private configure(conn: Conn, msg: Extract<ClientMsg, { type: 'configure' }>): Effect[] {
    if (conn.role !== 'host') return [err(conn, 'relay.not_host')];
    if (this.state.status !== 'lobby' || msg.seats.length !== this.state.seats.length - 1) {
      return [err(conn, 'relay.bad_message')];
    }
    const effects: Effect[] = [];
    msg.seats.forEach((want, i) => {
      const seat = i + 1;
      const cur = this.state.seats[seat];
      if (!cur) return;
      if (want === 'ai') {
        // Choosing AI for a claimed seat kicks that guest.
        if (cur.kind === 'guest') {
          const holder = this.holders.get(seat);
          if (holder !== undefined) {
            effects.push(err({ id: holder, bucket: conn.bucket }, 'relay.bad_token', true));
            this.holders.delete(seat);
          }
        }
        this.state.seats[seat] = { kind: 'ai', name: '' };
      } else if (cur.kind === 'ai') {
        this.state.seats[seat] = { kind: 'open', name: '' };
      }
    });
    this.dirty = true;
    effects.push(...this.broadcast());
    return effects;
  }

  private start(conn: Conn): Effect[] {
    if (conn.role !== 'host') return [err(conn, 'relay.not_host')];
    if (this.state.status !== 'lobby') return [err(conn, 'relay.bad_message')];
    // Seats nobody claimed are played by the AI.
    this.state.seats.forEach((s, i) => {
      if (i > 0 && s.kind === 'open') this.state.seats[i] = { kind: 'ai', name: '' };
    });
    this.state.status = 'in_game';
    this.dirty = true;
    return this.broadcast();
  }

  /** Call when a socket closed. */
  disconnect(conn: Conn): Effect[] {
    if (conn.seat === undefined || this.holders.get(conn.seat) !== conn.id) return [];
    this.holders.delete(conn.seat);
    if (conn.seat === 0) {
      this.state.lastHostSeen = this.deps.now();
      this.dirty = true;
    }
    return this.broadcast();
  }
}
