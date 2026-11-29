/**
 * Load/soak test with bot players against a running relay (Stage 3 step 3.16). Skipped unless
 * `RELAY_URL` is set. Defaults are small; scale with SOAK_ROOMS and SOAK_TURNS, e.g.
 * `RELAY_URL=http://localhost:8787 SOAK_ROOMS=50 SOAK_TURNS=100 npx vitest run src/soak`.
 * Every room is a real host (engine + coordinator) with two guest bots; each turn all submit
 * empty orders. The numbers are printed (and recorded in docs/ops/soak.md).
 */
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import WebSocket from 'ws';
import type { ClientMsg, ServerMsg } from '../../server/src/protocol';
import { systemClock } from './host-coordinator';
import { GuestSession, HostSession } from './net-session';
import { RelayClient, createRoom, wsUrl, type LinkStatus, type RelayLink } from './relay-client';
import { loopbackTransport } from './session';

const base = process.env['RELAY_URL'];
const ROOMS = Number(process.env['SOAK_ROOMS'] ?? 5);
const TURNS = Number(process.env['SOAK_TURNS'] ?? 20);
const wasm = readFileSync(new URL('./wasm/ad2028_wasm_bg.wasm', import.meta.url));

class OriginSocket extends WebSocket {
  constructor(url: string) {
    super(url, { headers: { origin: 'http://localhost:5173' } });
  }
}

interface Meter {
  sentBytes: number;
  recvBytes: number;
  maxFrame: number;
}

class MeteredLink implements RelayLink {
  constructor(
    private readonly inner: RelayLink,
    private readonly m: Meter,
  ) {}

  send(msg: ClientMsg): void {
    const n = JSON.stringify(msg).length;
    this.m.sentBytes += n;
    this.m.maxFrame = Math.max(this.m.maxFrame, n);
    this.inner.send(msg);
  }

  onMessage(cb: (m: ServerMsg) => void): void {
    this.inner.onMessage((msg) => {
      const n = JSON.stringify(msg).length;
      this.m.recvBytes += n;
      this.m.maxFrame = Math.max(this.m.maxFrame, n);
      cb(msg);
    });
  }

  onStatus(cb: (s: LinkStatus) => void): void {
    this.inner.onStatus(cb);
  }

  close(): void {
    this.inner.close();
  }
}

async function playRoom(meter: Meter, turns: number): Promise<number[]> {
  const url = base ?? '';
  const room = await createRoomWithOrigin(url);
  const connect = (code: string) => (hello: () => ClientMsg) =>
    new MeteredLink(
      new RelayClient({
        url: wsUrl(url, code),
        hello,
        WebSocketImpl: OriginSocket as unknown as typeof globalThis.WebSocket,
      }),
      meter,
    );
  const host = new HostSession({
    connect: connect(room.room),
    hostToken: room.host_token,
    room: room.room,
    transport: loopbackTransport(wasm),
    clock: systemClock,
    seatCount: 3,
    aiLevel: 'normal',
    timerSeconds: null,
    missedBeforeAi: 3,
    seed: String(1000 + Math.floor(Math.random() * 1e6)),
    radius: 24,
  });
  const guests = [1, 2].map(() => new GuestSession({ connect: connect(room.room), name: 'bot' }));
  await until(
    () =>
      guests.every((g) => g.seat > 0) && host.seats.filter((s) => s.kind === 'guest').length === 2,
  );
  await host.startGame();
  await Promise.all(guests.map((g) => g.started()));
  const latencies: number[] = [];
  for (let t = 0; t < turns; t++) {
    const t0 = Date.now();
    await Promise.all([host.endTurn([]), ...guests.map((g) => g.endTurn([]))]);
    latencies.push(Date.now() - t0);
  }
  host.close();
  for (const g of guests) g.close();
  return latencies;
}

async function createRoomWithOrigin(url: string): Promise<{ room: string; host_token: string }> {
  const f = ((u: string, init?: RequestInit) =>
    fetch(u, {
      ...init,
      headers: { ...(init?.headers as Record<string, string>), origin: 'http://localhost:5173' },
    })) as typeof fetch;
  return createRoom(url, 3, f);
}

async function until(cond: () => boolean, ms = 10_000): Promise<void> {
  const t0 = Date.now();
  while (!cond()) {
    if (Date.now() - t0 > ms) throw new Error('timeout');
    await new Promise((r) => setTimeout(r, 20));
  }
}

describe.skipIf(base === undefined)('soak: bot rooms against the relay', () => {
  it(`${ROOMS} rooms x ${TURNS} turns`, async () => {
    const meter: Meter = { sentBytes: 0, recvBytes: 0, maxFrame: 0 };
    const t0 = Date.now();
    const all = await Promise.all(Array.from({ length: ROOMS }, () => playRoom(meter, TURNS)));
    const flat = all.flat().sort((a, b) => a - b);
    const p = (q: number) => flat[Math.min(flat.length - 1, Math.floor(flat.length * q))] ?? 0;
    const total = Date.now() - t0;
    console.log(
      JSON.stringify({
        rooms: ROOMS,
        turns: TURNS,
        wallMs: total,
        turnLatencyMs: { p50: p(0.5), p90: p(0.9), p99: p(0.99), max: flat.at(-1) },
        bytesPerRoomPerTurn: Math.round((meter.sentBytes + meter.recvBytes) / ROOMS / TURNS),
        maxFrameBytes: meter.maxFrame,
      }),
    );
    expect(flat).toHaveLength(ROOMS * TURNS);
    expect(meter.maxFrame).toBeLessThan(1024 * 1024);
  }, 600_000);
});
