/**
 * WebSocket link to the relay with automatic reconnection (exponential backoff with jitter).
 * After every (re)connection it sends the `hello` produced by `hello()`, so a returning guest
 * presents its current seat token and a returning host its host token.
 */
import type { ClientMsg, ServerMsg } from '../../server/src/protocol';

export type LinkStatus = 'connecting' | 'open' | 'reconnecting' | 'closed';

/** The transport the sessions use; tests plug in an in-memory relay. */
export interface RelayLink {
  send(msg: ClientMsg): void;
  onMessage(cb: (msg: ServerMsg) => void): void;
  onStatus(cb: (status: LinkStatus) => void): void;
  close(): void;
}

export interface RelayClientOptions {
  /** `wss://relay.ad2028.com/api/rooms/ABC234/ws` */
  url: string;
  /** Called on every (re)connection to build the first message. */
  hello(): ClientMsg;
  /** Injectable for tests. */
  WebSocketImpl?: typeof WebSocket;
  random?: () => number;
  maxBackoffMs?: number;
  /** Consecutive failed connections after which the link gives up (status `closed`). */
  maxAttempts?: number;
}

export function backoffDelay(attempt: number, random: number, max = 10_000): number {
  const base = Math.min(max, 500 * 2 ** attempt);
  return Math.round(base / 2 + (random * base) / 2);
}

export class RelayClient implements RelayLink {
  private ws: WebSocket | undefined;
  private attempt = 0;
  private closed = false;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private readonly messageCbs: ((m: ServerMsg) => void)[] = [];
  private readonly statusCbs: ((s: LinkStatus) => void)[] = [];

  constructor(private readonly o: RelayClientOptions) {
    this.connect();
  }

  onMessage(cb: (msg: ServerMsg) => void): void {
    this.messageCbs.push(cb);
  }

  onStatus(cb: (status: LinkStatus) => void): void {
    this.statusCbs.push(cb);
  }

  private emit(s: LinkStatus): void {
    for (const cb of this.statusCbs) cb(s);
  }

  private connect(): void {
    const Impl = this.o.WebSocketImpl ?? WebSocket;
    this.emit(this.attempt === 0 ? 'connecting' : 'reconnecting');
    const ws = new Impl(this.o.url);
    this.ws = ws;
    ws.addEventListener('open', () => {
      this.attempt = 0;
      ws.send(JSON.stringify(this.o.hello()));
      this.emit('open');
    });
    ws.addEventListener('message', (e: MessageEvent<unknown>) => {
      if (typeof e.data !== 'string') return;
      let msg: ServerMsg;
      try {
        msg = JSON.parse(e.data) as ServerMsg;
      } catch {
        return;
      }
      for (const cb of this.messageCbs) cb(msg);
    });
    ws.addEventListener('close', () => {
      if (this.closed || this.ws !== ws) return;
      if (this.attempt + 1 >= (this.o.maxAttempts ?? 8)) {
        this.closed = true;
        this.emit('closed');
        return;
      }
      this.emit('reconnecting');
      const delay = backoffDelay(
        this.attempt++,
        (this.o.random ?? Math.random)(),
        this.o.maxBackoffMs,
      );
      this.timer = setTimeout(() => this.connect(), delay);
    });
  }

  send(msg: ClientMsg): void {
    if (this.ws?.readyState === 1) this.ws.send(JSON.stringify(msg));
  }

  close(): void {
    this.closed = true;
    clearTimeout(this.timer);
    this.ws?.close();
    this.emit('closed');
  }
}

/** Where the relay lives: `VITE_RELAY_URL`, localhost in development, otherwise the production relay. */
export function relayBase(): string {
  const env = (import.meta as { env?: Record<string, string | undefined> }).env;
  const configured = env?.['VITE_RELAY_URL'];
  if (configured) return configured;
  if (typeof location !== 'undefined' && /^(localhost|127\.0\.0\.1)$/.test(location.hostname)) {
    return 'http://localhost:8787';
  }
  return 'https://relay.ad2028.com';
}

export function wsUrl(base: string, room: string): string {
  return `${base.replace(/^http/, 'ws')}/api/rooms/${room}/ws`;
}

/** Creates a room on the relay; the host token is returned once and must be kept. */
export async function createRoom(
  base: string,
  seats: number,
  fetchImpl: typeof fetch = fetch,
): Promise<{ room: string; host_token: string }> {
  const res = await fetchImpl(`${base}/api/rooms`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ seats }),
  });
  if (!res.ok) throw new Error(`relay ${res.status}`);
  return (await res.json()) as { room: string; host_token: string };
}
