/**
 * Talks to a running relay (`wrangler dev` or the Node dev server): set RELAY_URL, e.g.
 * `RELAY_URL=http://localhost:8787 npm test`. Skipped otherwise.
 */
import { describe, expect, it } from 'vitest';
import WebSocket from 'ws';
import { RELAY_PROTOCOL_VERSION, type ServerMsg } from './protocol.ts';

const base = process.env['RELAY_URL'];
const ORIGIN = 'http://localhost:5173';

class Client {
  readonly inbox: ServerMsg[] = [];
  private waiters: (() => void)[] = [];

  private constructor(readonly ws: WebSocket) {
    ws.on('message', (data) => {
      this.inbox.push(JSON.parse(data.toString()) as ServerMsg);
      this.waiters.splice(0).forEach((w) => w());
    });
  }

  static async open(room: string, origin: string | null = ORIGIN): Promise<Client> {
    const url = `${(base ?? '').replace(/^http/, 'ws')}/api/rooms/${room}/ws`;
    const ws = new WebSocket(url, origin === null ? {} : { headers: { origin } });
    await new Promise<void>((resolve, reject) => {
      ws.once('open', () => resolve());
      ws.once('error', reject);
      ws.once('unexpected-response', (_req, res) => reject(new Error(`http ${res.statusCode}`)));
    });
    return new Client(ws);
  }

  send(msg: unknown): void {
    this.ws.send(JSON.stringify(msg));
  }

  async next(type: ServerMsg['type']): Promise<ServerMsg> {
    for (let i = 0; i < 100; i++) {
      const at = this.inbox.findIndex((m) => m.type === type);
      if (at >= 0) return this.inbox.splice(at, 1)[0] as ServerMsg;
      await new Promise<void>((resolve) => {
        this.waiters.push(resolve);
        setTimeout(resolve, 100);
      });
    }
    throw new Error(`timeout waiting for ${type}`);
  }

  close(): void {
    this.ws.close();
  }
}

async function createRoom(seats = 3): Promise<{ room: string; host_token: string }> {
  const res = await fetch(`${base}/api/rooms`, {
    method: 'POST',
    headers: { origin: ORIGIN, 'content-type': 'application/json' },
    body: JSON.stringify({ seats }),
  });
  expect(res.status).toBe(201);
  return (await res.json()) as { room: string; host_token: string };
}

const hello = (extra: Record<string, unknown>) => ({
  type: 'hello',
  protocol_version: RELAY_PROTOCOL_VERSION,
  ...extra,
});

describe.skipIf(base === undefined)('relay (running server)', () => {
  it('creates rooms for allowed origins only and validates the seat count', async () => {
    const bad = await fetch(`${base}/api/rooms`, {
      method: 'POST',
      headers: { origin: 'https://evil.example' },
    });
    expect(bad.status).toBe(403);
    const none = await fetch(`${base}/api/rooms`, { method: 'POST' });
    expect(none.status).toBe(403);
    const tooMany = await fetch(`${base}/api/rooms`, {
      method: 'POST',
      headers: { origin: ORIGIN },
      body: JSON.stringify({ seats: 99 }),
    });
    expect(tooMany.status).toBe(400);
    const { room, host_token } = await createRoom(4);
    expect(room).toMatch(/^[A-HJKMNP-Z2-9]{6}$/);
    expect(host_token).toMatch(/^[0-9a-f]{32}$/);
  });

  it('refuses sockets from other origins and for unknown rooms', async () => {
    const { room } = await createRoom();
    await expect(Client.open(room, 'https://evil.example')).rejects.toThrow(/403/);
    await expect(Client.open(room, null)).rejects.toThrow(/403/);
    await expect(Client.open('ZZZZZZ')).rejects.toThrow(/404/);
  });

  it('host and guest talk through the relay and the guest can reconnect with its token', async () => {
    const { room, host_token } = await createRoom(3);
    const host = await Client.open(room);
    host.send(hello({ role: 'host', host_token }));
    expect(await host.next('welcome')).toMatchObject({ role: 'host', seat: 0 });

    const guest = await Client.open(room);
    guest.send(hello({ role: 'guest', name: 'Ada' }));
    const w = (await guest.next('welcome')) as Extract<ServerMsg, { type: 'welcome' }>;
    expect(w).toMatchObject({ role: 'guest', seat: 1 });
    expect(w.seat_token).toMatch(/^[0-9a-f]{32}$/);
    const p = (await host.next('presence')) as Extract<ServerMsg, { type: 'presence' }>;
    expect(p.seats[1]).toMatchObject({ kind: 'guest', connected: true, name: 'Ada' });

    guest.send({ type: 'forward', to: 'host', payload: '{"hello":"host"}' });
    expect(await host.next('forwarded')).toEqual({
      type: 'forwarded',
      from: 1,
      payload: '{"hello":"host"}',
    });
    host.send({ type: 'forward', to: 1, payload: 'view' });
    expect(await guest.next('forwarded')).toEqual({
      type: 'forwarded',
      from: 'host',
      payload: 'view',
    });

    // Reconnect (the Durable Object persisted the seat across the close).
    guest.close();
    await host.next('presence');
    const back = await Client.open(room);
    back.send(hello({ role: 'guest', seat_token: w.seat_token }));
    expect(await back.next('welcome')).toMatchObject({ seat: 1, role: 'guest' });
    back.send({ type: 'forward', to: 'host', payload: 'again' });
    expect(await host.next('forwarded')).toMatchObject({ from: 1, payload: 'again' });

    // A second claim fills seat 2; a third client finds the room full.
    const g2 = await Client.open(room);
    g2.send(hello({ role: 'guest' }));
    expect(await g2.next('welcome')).toMatchObject({ seat: 2 });
    const g3 = await Client.open(room);
    g3.send(hello({ role: 'guest' }));
    expect(await g3.next('error')).toEqual({ type: 'error', code: 'relay.room_full' });
    for (const c of [host, back, g2, g3]) c.close();
  });

  it('stores an opaque cloud save for the host token only, with a size cap', async () => {
    const { room, host_token } = await createRoom();
    const url = `${base}/api/rooms/${room}/save`;
    const auth = { origin: ORIGIN, 'x-host-token': host_token };
    expect((await fetch(url, { headers: auth })).status).toBe(404);
    const put = await fetch(url, { method: 'PUT', headers: auth, body: 'v1.opaque.blob' });
    expect(put.status).toBe(204);
    const got = await fetch(url, { headers: auth });
    expect(await got.text()).toBe('v1.opaque.blob');
    expect(got.headers.get('access-control-allow-origin')).toBe(ORIGIN);
    const bad = await fetch(url, { headers: { origin: ORIGIN, 'x-host-token': '0'.repeat(32) } });
    expect(bad.status).toBe(403);
    const evil = await fetch(url, { headers: { ...auth, origin: 'https://evil.example' } });
    expect(evil.status).toBe(403);
    const big = await fetch(url, { method: 'PUT', headers: auth, body: 'x'.repeat(200 * 1024) });
    expect(big.status).toBe(413);
  });

  it('rejects a wrong host token', async () => {
    const { room } = await createRoom();
    const c = await Client.open(room);
    c.send(hello({ role: 'host', host_token: '0'.repeat(32) }));
    expect(await c.next('error')).toEqual({ type: 'error', code: 'relay.bad_token' });
  });
});
