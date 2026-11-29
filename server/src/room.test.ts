import { describe, expect, it } from 'vitest';
import { LIMITS, RELAY_PROTOCOL_VERSION, type ServerMsg } from './protocol.ts';
import {
  RoomCore,
  isRoomCode,
  newConn,
  randomRoomCode,
  type Conn,
  type Deps,
  type Effect,
} from './room.ts';

async function sha(token: string): Promise<string> {
  const d = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(token));
  return [...new Uint8Array(d)].map((b) => b.toString(16).padStart(2, '0')).join('');
}

function setup(seats = 3) {
  let now = 1_000_000;
  let n = 0;
  const deps: Deps = {
    hash: sha,
    randomToken: () => `token-${++n}-${'x'.repeat(24)}`,
    now: () => now,
  };
  return {
    deps,
    advance: (ms: number) => (now += ms),
    async room() {
      const created = await RoomCore.create('ABC234', seats, deps);
      if (!created) throw new Error('create');
      return { core: new RoomCore(created.state, deps), hostToken: created.hostToken };
    },
    conn: (id: string): Conn => newConn(id, now),
  };
}

const hostHello = (token: string) =>
  JSON.stringify({
    type: 'hello',
    protocol_version: RELAY_PROTOCOL_VERSION,
    role: 'host',
    host_token: token,
  });
const guestHello = (extra: Record<string, unknown> = {}) =>
  JSON.stringify({
    type: 'hello',
    protocol_version: RELAY_PROTOCOL_VERSION,
    role: 'guest',
    ...extra,
  });

const msgsFor = (effects: Effect[], conn: string): ServerMsg[] =>
  effects.filter((e) => e.conn === conn && e.msg).map((e) => e.msg as ServerMsg);

describe('room creation', () => {
  it('validates the seat count and never stores tokens', async () => {
    const s = setup();
    expect(await RoomCore.create('ABC234', 1, s.deps)).toBeUndefined();
    expect(await RoomCore.create('ABC234', 9, s.deps)).toBeUndefined();
    const { core, hostToken } = await s.room();
    expect(JSON.stringify(core.state)).not.toContain(hostToken);
    expect(core.state.seats.map((x) => x.kind)).toEqual(['host', 'open', 'open']);
  });

  it('room codes use the unambiguous alphabet', () => {
    const code = randomRoomCode((n) => Math.floor(Math.random() * n));
    expect(isRoomCode(code)).toBe(true);
    expect(isRoomCode('ABCDE0')).toBe(false);
    expect(isRoomCode('abc234')).toBe(false);
  });
});

describe('hello and seats', () => {
  it('lets the host in with the right token only', async () => {
    const s = setup();
    const { core, hostToken } = await s.room();
    const bad = s.conn('a');
    const eb = await core.handle(bad, hostHello('nope'));
    expect(msgsFor(eb, 'a')).toEqual([{ type: 'error', code: 'relay.bad_token' }]);
    expect(eb.some((e) => e.close)).toBe(true);
    const ok = s.conn('b');
    const e = await core.handle(ok, hostHello(hostToken));
    expect(msgsFor(e, 'b')[0]).toMatchObject({ type: 'welcome', role: 'host', seat: 0 });
  });

  it('gives guests the first open seat with a token, and refuses when full', async () => {
    const s = setup(3);
    const { core } = await s.room();
    const g1 = s.conn('g1');
    const e1 = await core.handle(g1, guestHello({ name: 'Ada' }));
    const w1 = msgsFor(e1, 'g1')[0];
    expect(w1).toMatchObject({ type: 'welcome', role: 'guest', seat: 1 });
    expect((w1 as { seat_token?: string }).seat_token).toMatch(/^token-/);
    const g2 = s.conn('g2');
    expect(msgsFor(await core.handle(g2, guestHello()), 'g2')[0]).toMatchObject({ seat: 2 });
    const g3 = s.conn('g3');
    expect(msgsFor(await core.handle(g3, guestHello()), 'g3')).toEqual([
      { type: 'error', code: 'relay.room_full' },
    ]);
    expect(core.state.seats[1]?.name).toBe('Ada');
  });

  it('a seat token reopens only its own seat and replaces the old socket', async () => {
    const s = setup(3);
    const { core } = await s.room();
    const g1 = s.conn('g1');
    const w = msgsFor(await core.handle(g1, guestHello()), 'g1')[0] as { seat_token: string };
    await core.handle(s.conn('g2'), guestHello());
    const again = s.conn('g1b');
    const e = await core.handle(again, guestHello({ seat_token: w.seat_token }));
    expect(msgsFor(e, 'g1b')[0]).toMatchObject({ type: 'welcome', seat: 1 });
    expect(e.some((x) => x.conn === 'g1' && x.close)).toBe(true);
    // Disconnect of the replaced socket must not mark the seat offline.
    core.disconnect(g1);
    expect(core.seatInfos()[1]?.connected).toBe(true);
    const forged = s.conn('f');
    expect(msgsFor(await core.handle(forged, guestHello({ seat_token: 'forged' })), 'f')).toEqual([
      { type: 'error', code: 'relay.bad_token' },
    ]);
  });

  it('rejects incompatible protocol versions, repeated hellos and frames before hello', async () => {
    const s = setup();
    const { core, hostToken } = await s.room();
    const c = s.conn('c');
    const v = await core.handle(
      c,
      JSON.stringify({ type: 'hello', protocol_version: 99, role: 'guest' }),
    );
    expect(msgsFor(v, 'c')).toEqual([{ type: 'error', code: 'relay.version_mismatch' }]);
    const d = s.conn('d');
    const nh = await core.handle(d, JSON.stringify({ type: 'ping' }));
    expect(msgsFor(nh, 'd')).toEqual([{ type: 'error', code: 'relay.not_hello' }]);
    const h = s.conn('h');
    await core.handle(h, hostHello(hostToken));
    const twice = await core.handle(h, hostHello(hostToken));
    expect(msgsFor(twice, 'h')).toEqual([{ type: 'error', code: 'relay.bad_message' }]);
  });

  it('announces presence changes to everyone else', async () => {
    const s = setup(3);
    const { core, hostToken } = await s.room();
    const host = s.conn('h');
    await core.handle(host, hostHello(hostToken));
    const g = s.conn('g');
    const e = await core.handle(g, guestHello());
    const p = msgsFor(e, 'h')[0];
    expect(p).toMatchObject({ type: 'presence' });
    expect((p as { seats: { connected: boolean }[] }).seats[1]?.connected).toBe(true);
    const left = core.disconnect(g);
    expect(msgsFor(left, 'h')[0]).toMatchObject({ type: 'presence' });
    expect(core.seatInfos()[1]?.connected).toBe(false);
  });
});

describe('forwarding', () => {
  async function joined() {
    const s = setup(3);
    const { core, hostToken } = await s.room();
    const host = s.conn('h');
    const g1 = s.conn('g1');
    const g2 = s.conn('g2');
    await core.handle(host, hostHello(hostToken));
    await core.handle(g1, guestHello());
    await core.handle(g2, guestHello());
    return { s, core, host, g1, g2 };
  }
  const fwd = (to: unknown, payload: unknown = 'x') =>
    JSON.stringify({ type: 'forward', to, payload });

  it('guests reach only the host; the host reaches any connected guest; payload is opaque', async () => {
    const { core, host, g1 } = await joined();
    const secret = '{"not":"parsed","type":"anything"}';
    const up = await core.handle(g1, fwd('host', secret));
    expect(msgsFor(up, 'h')).toEqual([{ type: 'forwarded', from: 1, payload: secret }]);
    expect(msgsFor(await core.handle(g1, fwd(2)), 'g1')).toEqual([
      { type: 'error', code: 'relay.not_host' },
    ]);
    const down = await core.handle(host, fwd(2, 'hi'));
    expect(msgsFor(down, 'g2')).toEqual([{ type: 'forwarded', from: 'host', payload: 'hi' }]);
  });

  it('reports offline and unknown seats', async () => {
    const { core, host, g2 } = await joined();
    core.disconnect(g2);
    expect(msgsFor(await core.handle(host, fwd(2)), 'h')).toEqual([
      { type: 'error', code: 'relay.seat_offline' },
    ]);
    expect(msgsFor(await core.handle(host, fwd(7)), 'h')).toEqual([
      { type: 'error', code: 'relay.no_such_seat' },
    ]);
    expect(msgsFor(await core.handle(host, fwd(0)), 'h')).toEqual([
      { type: 'error', code: 'relay.no_such_seat' },
    ]);
    expect(msgsFor(await core.handle(host, fwd('host')), 'h')).toEqual([
      { type: 'error', code: 'relay.bad_message' },
    ]);
  });

  it('a guest cannot reach an offline host', async () => {
    const { core, host, g1 } = await joined();
    core.disconnect(host);
    expect(msgsFor(await core.handle(g1, fwd('host')), 'g1')).toEqual([
      { type: 'error', code: 'relay.seat_offline' },
    ]);
  });
});

describe('caps and rate limits', () => {
  it('refuses oversized frames per role', async () => {
    const s = setup();
    const { core, hostToken } = await s.room();
    const host = s.conn('h');
    const g = s.conn('g');
    await core.handle(host, hostHello(hostToken));
    await core.handle(g, guestHello());
    const big = (n: number) =>
      JSON.stringify({ type: 'forward', to: 'host', payload: 'x'.repeat(n) });
    expect(msgsFor(await core.handle(g, big(LIMITS.guestMessageBytes)), 'g')).toEqual([
      { type: 'error', code: 'relay.too_large' },
    ]);
    // The host may send bigger frames (views), up to its own cap.
    const hostBig = JSON.stringify({ type: 'forward', to: 1, payload: 'x'.repeat(200_000) });
    expect(msgsFor(await core.handle(host, hostBig), 'g')[0]).toMatchObject({ type: 'forwarded' });
    const tooBig = JSON.stringify({
      type: 'forward',
      to: 1,
      payload: 'x'.repeat(LIMITS.hostMessageBytes),
    });
    expect(msgsFor(await core.handle(host, tooBig), 'h')).toEqual([
      { type: 'error', code: 'relay.too_large' },
    ]);
  });

  it('rate limits a flood from one connection without affecting another', async () => {
    const s = setup();
    const { core } = await s.room();
    const flooder = s.conn('f');
    const calm = s.conn('c');
    await core.handle(calm, guestHello());
    await core.handle(flooder, guestHello());
    let limited = 0;
    for (let i = 0; i < LIMITS.burst + 20; i++) {
      const e = await core.handle(flooder, JSON.stringify({ type: 'ping' }));
      if (msgsFor(e, 'f').some((m) => m.type === 'error' && m.code === 'relay.rate_limited'))
        limited++;
    }
    expect(limited).toBeGreaterThan(0);
    expect(msgsFor(await core.handle(calm, JSON.stringify({ type: 'ping' })), 'c')).toEqual([
      { type: 'pong' },
    ]);
    s.advance(3000);
    expect(msgsFor(await core.handle(flooder, JSON.stringify({ type: 'ping' })), 'f')).toEqual([
      { type: 'pong' },
    ]);
  });

  it('gives the host a larger bucket than guests (it fans out to everyone)', async () => {
    const s = setup();
    const { core, hostToken } = await s.room();
    const host = s.conn('h');
    await core.handle(host, hostHello(hostToken));
    let limited = 0;
    for (let i = 0; i < LIMITS.burst * 3; i++) {
      const e = await core.handle(host, JSON.stringify({ type: 'ping' }));
      if (msgsFor(e, 'h').some((m) => m.type === 'error')) limited++;
    }
    expect(limited).toBe(0);
  });

  it('treats malformed frames as keyed errors', async () => {
    const s = setup();
    const { core } = await s.room();
    const g = s.conn('g');
    await core.handle(g, guestHello());
    for (const raw of [
      'nope',
      '[]',
      '{"type":"forward"}',
      '{"type":"forward","to":"host","payload":5}',
      '{"type":"configure","seats":["x"]}',
      '{"type":"zzz"}',
    ]) {
      expect(msgsFor(await core.handle(g, raw), 'g')).toEqual([
        { type: 'error', code: 'relay.bad_message' },
      ]);
    }
  });
});

describe('lobby control', () => {
  it('only the host configures; AI seats can be opened and claimed seats kicked', async () => {
    const s = setup(3);
    const { core, hostToken } = await s.room();
    const host = s.conn('h');
    const g = s.conn('g');
    await core.handle(host, hostHello(hostToken));
    await core.handle(g, guestHello());
    expect(msgsFor(await core.handle(g, '{"type":"configure","seats":["ai","ai"]}'), 'g')).toEqual([
      { type: 'error', code: 'relay.not_host' },
    ]);
    const e = await core.handle(host, '{"type":"configure","seats":["ai","ai"]}');
    expect(core.state.seats.map((x) => x.kind)).toEqual(['host', 'ai', 'ai']);
    expect(msgsFor(e, 'g')[0]).toMatchObject({ type: 'error', code: 'relay.bad_token' });
    expect(e.some((x) => x.conn === 'g' && x.close)).toBe(true);
    await core.handle(host, '{"type":"configure","seats":["open","ai"]}');
    expect(core.state.seats[1]?.kind).toBe('open');
    expect(msgsFor(await core.handle(host, '{"type":"configure","seats":["open"]}'), 'h')).toEqual([
      { type: 'error', code: 'relay.bad_message' },
    ]);
  });

  it('start turns unclaimed seats into AI and closes the room to new guests, but not to returning ones', async () => {
    const s = setup(3);
    const { core, hostToken } = await s.room();
    const host = s.conn('h');
    const g = s.conn('g');
    await core.handle(host, hostHello(hostToken));
    const w = msgsFor(await core.handle(g, guestHello()), 'g')[0] as { seat_token: string };
    await core.handle(host, '{"type":"start"}');
    expect(core.state.status).toBe('in_game');
    expect(core.state.seats.map((x) => x.kind)).toEqual(['host', 'guest', 'ai']);
    expect(msgsFor(await core.handle(s.conn('late'), guestHello()), 'late')).toEqual([
      { type: 'error', code: 'relay.game_started' },
    ]);
    core.disconnect(g);
    const back = s.conn('g2');
    expect(
      msgsFor(await core.handle(back, guestHello({ seat_token: w.seat_token })), 'g2')[0],
    ).toMatchObject({ seat: 1, status: 'in_game' });
    expect(msgsFor(await core.handle(host, '{"type":"start"}'), 'h')).toEqual([
      { type: 'error', code: 'relay.bad_message' },
    ]);
  });

  it('a returning host keeps the room and the dirty flag tracks persistence', async () => {
    const s = setup();
    const { core, hostToken } = await s.room();
    expect(core.takeDirty()).toBe(false);
    const h1 = s.conn('h1');
    await core.handle(h1, hostHello(hostToken));
    expect(core.takeDirty()).toBe(true);
    expect(core.takeDirty()).toBe(false);
    core.disconnect(h1);
    const h2 = s.conn('h2');
    expect(msgsFor(await core.handle(h2, hostHello(hostToken)), 'h2')[0]).toMatchObject({
      role: 'host',
    });
  });

  it('rooms without a host expire after the ttl', async () => {
    const s = setup();
    const { core, hostToken } = await s.room();
    const h = s.conn('h');
    await core.handle(h, hostHello(hostToken));
    expect(core.expired(s.deps.now() + LIMITS.roomTtlMs * 2)).toBe(false);
    core.disconnect(h);
    expect(core.expired(s.deps.now() + LIMITS.roomTtlMs - 1000)).toBe(false);
    expect(core.expired(s.deps.now() + LIMITS.roomTtlMs + 1000)).toBe(true);
  });

  it('sanitises guest names', async () => {
    const s = setup(4);
    const { core } = await s.room();
    await core.handle(s.conn('a'), guestHello({ name: '<script>alert(1)</script>  Eve   X' }));
    await core.handle(s.conn('b'), guestHello({ name: '   ' }));
    await core.handle(s.conn('c'), guestHello({ name: 'y'.repeat(100) }));
    expect(core.state.seats[1]?.name).toBe('scriptalert1script Eve X'.slice(0, 24));
    expect(core.state.seats[2]?.name).toBe('Guest 2');
    expect(core.state.seats[3]?.name.length).toBe(24);
  });
});
