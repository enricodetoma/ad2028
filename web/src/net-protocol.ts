/**
 * Game messages exchanged between the host and its guests. They travel as the opaque `payload`
 * string of the relay's `forward` message (`server/src/protocol.ts`), JSON tagged by `type`.
 * Guests never run the core: they only receive their own filtered `PlayerView` (fog of war is a
 * host responsibility) and send orders. Treat guests as untrusted: the host validates everything.
 */
import {
  PROTOCOL_VERSION,
  type ErrorCode,
  type GameEvent,
  type Order,
  type PlayerViewMsg,
  type RulesMsg,
} from './protocol';

export type HostToGuest =
  | {
      type: 'game_start';
      protocol_version: number;
      seat: number;
      rules: RulesMsg;
      view: PlayerViewMsg;
      /** Epoch milliseconds at which the turn resolves anyway, or `null` without a timer. */
      deadline: number | null;
    }
  | {
      type: 'view_snapshot';
      protocol_version: number;
      seat: number;
      rules: RulesMsg;
      view: PlayerViewMsg;
      deadline: number | null;
      /** Whether this seat already submitted its orders for the current turn. */
      submitted: boolean;
    }
  | {
      type: 'turn_resolved';
      protocol_version: number;
      resolved: number;
      turn: number;
      events: GameEvent[];
      view: PlayerViewMsg;
      deadline: number | null;
    }
  | { type: 'order_ack'; protocol_version: number; turn: number }
  | {
      type: 'sites';
      protocol_version: number;
      kind: string;
      layer?: 'mars' | 'titan' | 'ceres' | 'europa' | 'pluto';
      sites: [number, number][];
    }
  | {
      type: 'status';
      protocol_version: number;
      turn: number;
      waiting: number;
      deadline: number | null;
    }
  /** A teammate pointed at a hex. */
  | { type: 'map_ping'; protocol_version: number; from: number; q: number; r: number }
  | { type: 'error'; protocol_version: number; code: ErrorCode };

export type GuestToHost =
  | { type: 'submit_orders'; protocol_version: number; turn: number; orders: Order[] }
  | {
      type: 'query_sites';
      protocol_version: number;
      kind: string;
      layer?: 'mars' | 'titan' | 'ceres' | 'europa' | 'pluto';
    }
  | { type: 'request_view'; protocol_version: number }
  | { type: 'ping_map'; protocol_version: number; q: number; r: number };

function parse(raw: string): Record<string, unknown> | undefined {
  try {
    const v: unknown = JSON.parse(raw);
    return typeof v === 'object' && v !== null ? (v as Record<string, unknown>) : undefined;
  } catch {
    return undefined;
  }
}

/** Shape check of an untrusted guest message. Orders are validated by the engine. */
export function parseGuestMsg(raw: string): GuestToHost | undefined {
  const m = parse(raw);
  if (!m || typeof m['protocol_version'] !== 'number') return undefined;
  switch (m['type']) {
    case 'submit_orders':
      return Number.isInteger(m['turn']) && Array.isArray(m['orders'])
        ? (m as unknown as GuestToHost)
        : undefined;
    case 'query_sites':
      return typeof m['kind'] === 'string' ? (m as unknown as GuestToHost) : undefined;
    case 'request_view':
      return m as unknown as GuestToHost;
    case 'ping_map':
      return Number.isInteger(m['q']) && Number.isInteger(m['r'])
        ? (m as unknown as GuestToHost)
        : undefined;
    default:
      return undefined;
  }
}

export function parseHostMsg(raw: string): HostToGuest | undefined {
  const m = parse(raw);
  if (!m || typeof m['protocol_version'] !== 'number') return undefined;
  const known = [
    'game_start',
    'view_snapshot',
    'turn_resolved',
    'order_ack',
    'sites',
    'status',
    'map_ping',
    'error',
  ];
  return known.includes(String(m['type'])) ? (m as unknown as HostToGuest) : undefined;
}

export function versionOk(msg: { protocol_version: number }): boolean {
  return msg.protocol_version === PROTOCOL_VERSION;
}
