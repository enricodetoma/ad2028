/**
 * The relay envelope (`docs/protocol.md`). This is the **only** thing the relay reads: it never
 * parses `payload`, which carries the game messages of `web/src/net-protocol.ts` as an opaque string.
 * Every message is JSON tagged by `type` (snake_case); errors are keyed codes, never text.
 */

export const RELAY_PROTOCOL_VERSION = 1;

/** Caps (placeholders, `docs/stage-3-plan.md` 3.4). Sizes are in UTF-16 code units of the raw frame. */
export const LIMITS = {
  guestMessageBytes: 64 * 1024,
  hostMessageBytes: 1024 * 1024,
  /** Largest cloud save (the encrypted replay text, base64). */
  saveBytes: 100 * 1024,
  maxSeats: 8,
  minSeats: 2,
  /** Token bucket per connection (guests). */
  burst: 60,
  perSecond: 30,
  /** The host fans out to every guest, so it gets a larger bucket. */
  hostBurst: 600,
  hostPerSecond: 300,
  /** A room without its host for this long is closed. */
  roomTtlMs: 7 * 24 * 60 * 60 * 1000,
} as const;

export type SeatKind = 'host' | 'open' | 'guest' | 'ai';
export type RoomStatus = 'lobby' | 'in_game' | 'closed';

export interface SeatInfo {
  seat: number;
  kind: SeatKind;
  connected: boolean;
  name: string;
}

export type RelayErrorCode =
  | 'relay.bad_message'
  | 'relay.version_mismatch'
  | 'relay.not_hello'
  | 'relay.bad_token'
  | 'relay.room_full'
  | 'relay.game_started'
  | 'relay.not_host'
  | 'relay.not_guest'
  | 'relay.too_large'
  | 'relay.rate_limited'
  | 'relay.no_such_seat'
  | 'relay.seat_offline'
  | 'relay.room_closed'
  | 'relay.bad_origin'
  | 'relay.no_such_room';

export type ClientMsg =
  | { type: 'hello'; protocol_version: number; role: 'host'; host_token: string }
  | {
      type: 'hello';
      protocol_version: number;
      role: 'guest';
      seat_token?: string;
      name?: string;
    }
  /** Host only: kind of seats 1..n-1 while in the lobby. */
  | { type: 'configure'; seats: ('open' | 'ai')[] }
  /** Host only: the game starts; open seats can no longer be claimed by new guests. */
  | { type: 'start' }
  | { type: 'forward'; to: 'host' | number; payload: string }
  | { type: 'ping' };

export type ServerMsg =
  | {
      type: 'welcome';
      room: string;
      role: 'host' | 'guest';
      seat: number;
      /** Only sent to a guest that just claimed a seat: keep it to reconnect. */
      seat_token?: string;
      seats: SeatInfo[];
      status: RoomStatus;
    }
  | { type: 'presence'; seats: SeatInfo[]; status: RoomStatus }
  | { type: 'forwarded'; from: 'host' | number; payload: string }
  | { type: 'error'; code: RelayErrorCode }
  | { type: 'pong' };

/** Parses and shape-checks an inbound frame. Returns `undefined` for anything malformed. */
export function parseClientMsg(raw: string): ClientMsg | undefined {
  let v: unknown;
  try {
    v = JSON.parse(raw);
  } catch {
    return undefined;
  }
  if (typeof v !== 'object' || v === null) return undefined;
  const m = v as Record<string, unknown>;
  switch (m['type']) {
    case 'hello':
      if (typeof m['protocol_version'] !== 'number') return undefined;
      if (m['role'] === 'host' && typeof m['host_token'] === 'string') {
        return v as ClientMsg;
      }
      if (
        m['role'] === 'guest' &&
        (m['seat_token'] === undefined || typeof m['seat_token'] === 'string') &&
        (m['name'] === undefined || typeof m['name'] === 'string')
      ) {
        return v as ClientMsg;
      }
      return undefined;
    case 'configure':
      return Array.isArray(m['seats']) && m['seats'].every((s) => s === 'open' || s === 'ai')
        ? (v as ClientMsg)
        : undefined;
    case 'start':
    case 'ping':
      return v as ClientMsg;
    case 'forward':
      return (m['to'] === 'host' || Number.isInteger(m['to'])) && typeof m['payload'] === 'string'
        ? (v as ClientMsg)
        : undefined;
    default:
      return undefined;
  }
}
