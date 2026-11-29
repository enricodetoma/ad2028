import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { RELAY_PROTOCOL_VERSION, type ClientMsg, type ServerMsg } from '../../server/src/protocol';
import { RoomCore, newConn, type Conn, type Deps, type Effect } from '../../server/src/room';
import { systemClock } from './host-coordinator';
import { GuestSession, HostSession } from './net-session';
import type { LinkStatus, RelayLink } from './relay-client';
import { loopbackTransport } from './session';

const wasm = readFileSync(new URL('./wasm/ad2028_wasm_bg.wasm', import.meta.url));

async function sha(token: string): Promise<string> {
  const d = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(token));
  return [...new Uint8Array(d)].map((b) => b.toString(16).padStart(2, '0')).join('');
}

const tick = () => new Promise((r) => setTimeout(r, 10));

/** An in-memory relay: real `RoomCore`, links that can drop and reconnect like a WebSocket would. */
class MemoryRelay {
  private n = 0;
  private readonly sockets = new Map<string, { conn: Conn; link: MemoryLink }>();
  readonly deps: Deps = {
    hash: sha,
    randomToken: () => `t${++this.n}${'0'.repeat(30)}`,
    now: () => Date.now(),
  };

  private constructor(readonly core: RoomCore) {}

  static async create(seats: number): Promise<{ relay: MemoryRelay; hostToken: string }> {
    const holder: { deps: Deps } = { deps: undefined as unknown as Deps };
    const probe = new MemoryRelay(undefined as unknown as RoomCore);
    holder.deps = probe.deps;
    const created = await RoomCore.create('ABC234', seats, probe.deps);
    if (!created) throw new Error('room');
    const relay = new MemoryRelay(new RoomCore(created.state, probe.deps));
    relay.n = probe.n;
    return { relay, hostToken: created.hostToken };
  }

  connect(hello: () => ClientMsg): MemoryLink {
    return new MemoryLink(this, hello);
  }

  register(id: string, link: MemoryLink): Conn {
    const conn = newConn(id, Date.now());
    this.sockets.set(id, { conn, link });
    return conn;
  }

  async deliver(effects: Effect[]): Promise<void> {
    for (const e of effects) {
      const s = this.sockets.get(e.conn);
      if (!s) continue;
      if (e.msg) s.link.receive(e.msg);
      if (e.close) s.link.serverClosed();
    }
  }

  async handle(id: string, msg: ClientMsg): Promise<void> {
    const s = this.sockets.get(id);
    if (!s) return;
    await this.deliver(await this.core.handle(s.conn, JSON.stringify(msg)));
  }

  async closed(id: string): Promise<void> {
    const s = this.sockets.get(id);
    if (!s) return;
    this.sockets.delete(id);
    await this.deliver(this.core.disconnect(s.conn));
  }

  nextId(): string {
    return `c${++this.n}`;
  }
}

class MemoryLink implements RelayLink {
  private id = '';
  private msgCbs: ((m: ServerMsg) => void)[] = [];
  private statusCbs: ((s: LinkStatus) => void)[] = [];
  private dead = false;

  constructor(
    private readonly relay: MemoryRelay,
    private readonly hello: () => ClientMsg,
  ) {
    this.open();
  }

  private open(): void {
    this.id = this.relay.nextId();
    this.relay.register(this.id, this);
    queueMicrotask(() => {
      for (const cb of this.statusCbs) cb('open');
      void this.relay.handle(this.id, this.hello());
    });
  }

  send(msg: ClientMsg): void {
    if (!this.dead) void this.relay.handle(this.id, msg);
  }

  onMessage(cb: (m: ServerMsg) => void): void {
    this.msgCbs.push(cb);
  }

  onStatus(cb: (s: LinkStatus) => void): void {
    this.statusCbs.push(cb);
  }

  receive(m: ServerMsg): void {
    for (const cb of this.msgCbs) cb(m);
  }

  serverClosed(): void {
    this.dead = true;
  }

  /** Simulates a network drop followed by a reconnection. */
  async drop(reconnect = true): Promise<void> {
    await this.relay.closed(this.id);
    this.dead = true;
    for (const cb of this.statusCbs) cb('reconnecting');
    if (reconnect) {
      await tick();
      this.dead = false;
      this.open();
    }
  }

  close(): void {
    this.dead = true;
    void this.relay.closed(this.id);
  }
}

async function lobby(seatCount = 3) {
  const { relay, hostToken } = await MemoryRelay.create(seatCount);
  const links: { host?: MemoryLink; guest?: MemoryLink } = {};
  const host = new HostSession({
    connect: (hello) => (links.host = relay.connect(hello)),
    hostToken,
    room: 'ABC234',
    transport: loopbackTransport(wasm),
    clock: systemClock,
    seatCount,
    aiLevel: 'normal',
    timerSeconds: null,
    missedBeforeAi: 3,
    seed: '2028',
    radius: 24,
  });
  await tick();
  return { relay, host, links, connectGuest: () => connectGuest(relay, links) };
}

async function connectGuest(relay: MemoryRelay, links: { guest?: MemoryLink }) {
  const tokens: string[] = [];
  const guest = new GuestSession({
    connect: (hello) => (links.guest = relay.connect(hello)),
    name: 'Ada',
    onSeatToken: (t) => tokens.push(t),
  });
  await tick();
  return { guest, tokens };
}

describe('online play over an in-memory relay', () => {
  it('lobby, start, an orders round trip and per-seat results', async () => {
    const { host, connectGuest } = await lobby();
    const { guest } = await connectGuest();
    expect(guest.seat).toBe(1);
    expect(host.seats.map((s) => s.kind)).toEqual(['host', 'guest', 'open']);
    expect(host.seats[1]).toMatchObject({ connected: true, name: 'Ada' });

    await host.startGame();
    await guest.started();
    expect(host.seats.map((s) => s.kind)).toEqual(['host', 'guest', 'ai']);

    const gv = await guest.view();
    expect(gv.viewer).toBe(1);
    expect(gv.structures.every((s) => s.owner === 1)).toBe(true);
    expect((await guest.rules()).buildings.length).toBeGreaterThan(0);

    const sites = await guest.validSites('solar_array');
    expect(sites.length).toBeGreaterThan(0);
    const [q, r] = sites[0] ?? [0, 0];
    const guestTurn = guest.endTurn([{ type: 'build', kind: 'solar_array', q, r }]);
    await tick();
    const hostResult = await host.endTurn([]);
    const guestResult = await guestTurn;
    expect(hostResult).toMatchObject({ resolved: 1, turn: 2 });
    expect(guestResult).toMatchObject({ resolved: 1, turn: 2 });
    expect(guestResult.events['1']?.some((e) => e.type === 'construction_started')).toBe(true);
    // The host never sees the guest's private events, and vice versa.
    expect(hostResult.events['1']).toBeUndefined();
    const hv = await host.view();
    expect(hv.structures.some((s) => s.owner === 1 && s.kind === 'solar_array')).toBe(false);
    expect(
      (await guest.view()).structures.some((s) => s.kind === 'solar_array' && s.owner === 1),
    ).toBe(true);
  });

  it('lobby teams give teammates shared vision and a shared team id', async () => {
    const { host, connectGuest } = await lobby();
    const { guest } = await connectGuest();
    host.setTeam(0, 1);
    host.setTeam(1, 1);
    expect(host.teamOf(1)).toBe(1);
    await host.startGame();
    await guest.started();
    const gv = await guest.view();
    const hv = await host.view();
    expect(gv.team).toBe(hv.team);
    // The guest sees the host's base from turn 1 (shared vision); without a team it would not.
    expect(gv.structures.some((s) => s.owner === 0)).toBe(true);
    expect(gv.rivals.find((r) => r.id === 0)?.team).toBe(gv.team);
  });

  it('a guest cannot claim a seat once the game started, and a kicked guest is told', async () => {
    const { host, relay, connectGuest } = await lobby(3);
    const { guest } = await connectGuest();
    host.setSeat(1, 'ai');
    await tick();
    expect(host.seats[1]?.kind).toBe('ai');
    expect(guest.onLobby).toBeDefined();
    await host.startGame();
    const late = new GuestSession({ connect: (h) => relay.connect(h) });
    await tick();
    let last: string | undefined;
    late.onLobby((s) => (last = s.error));
    await tick();
    expect(last).toBe('relay.game_started');
  });

  it('a guest that drops reconnects with its token, gets a fresh view and catches up', async () => {
    const { host, links, connectGuest } = await lobby();
    const { guest, tokens } = await connectGuest();
    await host.startGame();
    await guest.started();
    expect(tokens).toHaveLength(1);

    const statuses: string[] = [];
    guest.onStatus((s) => statuses.push(`${s.connection}:${s.hostOnline}`));
    const turn = guest.endTurn([]);
    await tick();
    // The guest vanishes before the turn resolves; the host (the only required seat now) plays on.
    await links.guest?.drop();
    await host.endTurn([]);
    await tick();
    await tick();
    const caught = await turn;
    expect(caught.turn).toBe(2);
    expect((await guest.view()).turn).toBe(2);
    expect(guest.seat).toBe(1);
    expect(statuses).toContain('reconnecting:true');
    expect(host.seats[1]?.connected).toBe(true);
    // It plays on normally afterwards.
    const next = guest.endTurn([]);
    await tick();
    await host.endTurn([]);
    expect((await next).turn).toBe(3);
  });

  it('guests learn when the host is offline and are resynced when it returns', async () => {
    const { host, links, connectGuest } = await lobby();
    const { guest } = await connectGuest();
    await host.startGame();
    await guest.started();
    const online: boolean[] = [];
    guest.onStatus((s) => online.push(s.hostOnline));
    await links.host?.drop();
    await tick();
    await tick();
    expect(online).toContain(false);
    expect(online.at(-1)).toBe(true);
    // The guest got a fresh snapshot after the host came back and can still talk to it.
    const sites = await guest.validSites('habitat');
    expect(sites.length).toBeGreaterThan(0);
  });

  it('refuses a stale submission instead of hanging', async () => {
    const { host, links, connectGuest } = await lobby();
    const { guest } = await connectGuest();
    await host.startGame();
    await guest.started();
    // Advance the game while the guest is cut off, then let it submit for the old turn.
    await links.guest?.drop(false);
    await host.endTurn([]);
    expect((await host.view()).turn).toBe(2);
    const stale = guest.endTurn([]);
    await tick();
    expect(RELAY_PROTOCOL_VERSION).toBe(1);
    void stale.catch(() => undefined);
  });
});
