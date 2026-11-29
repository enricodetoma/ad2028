import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { HostCoordinator, type Clock } from './host-coordinator';
import { PROTOCOL_VERSION, type GameConfig, type Order } from './protocol';
import type { HostToGuest } from './net-protocol';
import { loopbackTransport } from './session';

const wasm = readFileSync(new URL('./wasm/ad2028_wasm_bg.wasm', import.meta.url));

class FakeClock implements Clock {
  t = 1_000_000;
  private timers: { at: number; cb: () => void; live: boolean }[] = [];
  now(): number {
    return this.t;
  }
  setTimeout(cb: () => void, ms: number): () => void {
    const timer = { at: this.t + ms, cb, live: true };
    this.timers.push(timer);
    return () => {
      timer.live = false;
    };
  }
  async advance(ms: number): Promise<void> {
    this.t += ms;
    for (const timer of this.timers.filter((x) => x.live && x.at <= this.t)) {
      timer.live = false;
      timer.cb();
    }
    await new Promise((r) => setTimeout(r, 5));
  }
}

const config: GameConfig = {
  seed: '2028',
  radius: 24,
  players: 3,
  seats: ['human', 'human', 'normal'],
};

function make(opts: { timerSeconds?: number | null; missedBeforeAi?: number } = {}) {
  const clock = new FakeClock();
  const sent: { seat: number; msg: HostToGuest }[] = [];
  const coord = new HostCoordinator({
    transport: loopbackTransport(wasm),
    config,
    guestSeats: [1],
    aiLevel: 'normal',
    timerSeconds: opts.timerSeconds ?? null,
    missedBeforeAi: opts.missedBeforeAi ?? 3,
    clock,
    send: (seat, msg) => sent.push({ seat, msg }),
  });
  const of = (type: HostToGuest['type']) =>
    sent.filter((s) => s.msg.type === type).map((s) => s.msg);
  return { coord, clock, sent, of };
}

const submit = (turn: number, orders: Order[] = []) =>
  JSON.stringify({ type: 'submit_orders', protocol_version: PROTOCOL_VERSION, turn, orders });

describe('map pings', () => {
  const ping = (q: number, r: number) =>
    JSON.stringify({ type: 'ping_map', protocol_version: PROTOCOL_VERSION, q, r });

  function team4() {
    const clock = new FakeClock();
    const sent: { seat: number; msg: HostToGuest }[] = [];
    const hostPings: [number, number, number][] = [];
    const coord = new HostCoordinator({
      transport: loopbackTransport(wasm),
      config: {
        seed: '2028',
        radius: 24,
        players: 4,
        seats: ['human', 'human', 'human', 'normal'],
        teams: [1, 1, 1, null],
      },
      guestSeats: [1, 2],
      aiLevel: 'normal',
      timerSeconds: null,
      missedBeforeAi: 3,
      clock,
      send: (seat, msg) => sent.push({ seat, msg }),
    });
    coord.onPing((from, q, r) => hostPings.push([from, q, r]));
    return { coord, clock, sent, hostPings };
  }

  it('reach teammates only (host included) and never the sender or other teams', async () => {
    const { coord, sent, hostPings } = team4();
    await coord.start();
    await coord.seatConnected(1);
    await coord.seatConnected(2);
    await coord.guestMessage(1, ping(3, -2));
    const pings = sent.filter((s) => s.msg.type === 'map_ping');
    expect(pings.map((p) => p.seat)).toEqual([2]);
    expect(pings[0]?.msg).toMatchObject({ from: 1, q: 3, r: -2 });
    expect(hostPings).toEqual([[1, 3, -2]]);
  });

  it('the host can ping its team and pings are limited to one per second per seat', async () => {
    const { coord, clock, sent } = team4();
    await coord.start();
    await coord.seatConnected(1);
    await coord.seatConnected(2);
    await coord.localPing(1, 1);
    await coord.localPing(2, 2);
    expect(sent.filter((s) => s.msg.type === 'map_ping')).toHaveLength(2); // seats 1 and 2, once
    await clock.advance(1100);
    await coord.localPing(2, 2);
    expect(sent.filter((s) => s.msg.type === 'map_ping')).toHaveLength(4);
  });

  it('a player without teammates pings nobody and malformed pings are refused', async () => {
    const { coord, sent } = make();
    await coord.start();
    await coord.seatConnected(1);
    await coord.guestMessage(1, ping(0, 0));
    expect(sent.filter((s) => s.msg.type === 'map_ping')).toHaveLength(0);
    await coord.guestMessage(
      1,
      JSON.stringify({ type: 'ping_map', protocol_version: PROTOCOL_VERSION, q: 'x', r: 1 }),
    );
    expect(sent.some((s) => s.msg.type === 'error')).toBe(true);
  });
});

describe('HostCoordinator', () => {
  it('starts the game and gives each guest only its own fogged view', async () => {
    const { coord, of } = make();
    await coord.guestsReady([1]);
    await coord.start();
    const start = of('game_start')[0];
    expect(start).toMatchObject({ type: 'game_start', seat: 1 });
    if (start?.type !== 'game_start') throw new Error('start');
    expect(start.view.viewer).toBe(1);
    expect(start.view.structures.every((s) => s.owner === 1)).toBe(true);
    expect(start.rules.buildings.length).toBeGreaterThan(0);
  });

  it('waits for every online seat, then resolves and sends per-seat results', async () => {
    const { coord, of } = make();
    await coord.start();
    await coord.seatConnected(1);
    expect(coord.waiting).toBe(2);
    await coord.localSubmit([]);
    expect(coord.turn).toBe(1);
    expect(coord.waiting).toBe(1);
    await coord.guestMessage(1, submit(1));
    expect(coord.turn).toBe(2);
    const r = of('turn_resolved')[0];
    if (r?.type !== 'turn_resolved') throw new Error('resolved');
    expect(r).toMatchObject({ resolved: 1, turn: 2 });
    expect(r.view.viewer).toBe(1);
    expect(r.view.turn).toBe(2);
    expect(of('order_ack')).toHaveLength(1);
  });

  it('refuses stale turns, bad orders, bad versions and AI seats without changing the game', async () => {
    const { coord, of } = make();
    await coord.start();
    await coord.seatConnected(1);
    await coord.guestMessage(1, submit(7));
    await coord.guestMessage(
      1,
      JSON.stringify({
        type: 'submit_orders',
        protocol_version: PROTOCOL_VERSION,
        turn: 1,
        orders: [{ type: 'nope' }],
      }),
    );
    await coord.guestMessage(1, JSON.stringify({ type: 'request_view', protocol_version: 99 }));
    await coord.guestMessage(1, 'garbage');
    const codes = of('error').map((e) => (e.type === 'error' ? e.code : ''));
    expect(codes).toEqual([
      'game.stale_turn',
      'game.bad_orders',
      'protocol.version_mismatch',
      'game.bad_orders',
    ]);
    expect(coord.turn).toBe(1);
    expect(coord.hasSubmitted(1)).toBe(false);
  });

  it('a guest can ask which hexes are valid, using only its own knowledge', async () => {
    const { coord, of } = make();
    await coord.start();
    await coord.seatConnected(1);
    await coord.guestMessage(
      1,
      JSON.stringify({ type: 'query_sites', protocol_version: PROTOCOL_VERSION, kind: 'habitat' }),
    );
    const s = of('sites')[0];
    if (s?.type !== 'sites') throw new Error('sites');
    expect(s.sites.length).toBeGreaterThan(0);
    const own = await coord.hostSites('habitat');
    expect(JSON.stringify(s.sites)).not.toBe(JSON.stringify(own));
  });

  it('an offline seat never blocks the turn', async () => {
    const { coord } = make();
    await coord.start();
    await coord.seatConnected(1);
    await coord.seatDisconnected(1);
    await coord.localSubmit([]);
    expect(coord.turn).toBe(2);
  });

  it('the timer resolves the turn with whoever submitted; absent seats are taken over by the AI and get the seat back', async () => {
    const { coord, clock, of } = make({ timerSeconds: 30, missedBeforeAi: 2 });
    await coord.start();
    await coord.seatConnected(1);
    for (let t = 1; t <= 2; t++) {
      await coord.localSubmit([]);
      expect(coord.turn).toBe(t);
      await clock.advance(31_000);
      expect(coord.turn).toBe(t + 1);
    }
    // Two missed turns: the AI played seat 1 for the third turn and does not block it any more.
    await coord.localSubmit([]);
    expect(coord.turn).toBe(4);
    const before = of('view_snapshot').length;
    await coord.guestMessage(1, submit(4));
    expect(of('error').some((e) => e.type === 'error' && e.code === 'game.not_a_human_seat')).toBe(
      true,
    );
    await coord.seatConnected(1);
    expect(of('view_snapshot')).toHaveLength(before + 1);
    await coord.guestMessage(1, submit(4));
    expect(coord.hasSubmitted(1)).toBe(true);
  });

  it('reports a deadline when a timer is set and none otherwise', async () => {
    const a = make({ timerSeconds: 60 });
    await a.coord.start();
    expect(a.coord.deadline).toBe(a.clock.t + 60_000);
    const b = make();
    await b.coord.start();
    expect(b.coord.deadline).toBeNull();
  });

  it('an online game equals the same orders played locally (state hash / save)', async () => {
    const { coord } = make();
    await coord.start();
    await coord.seatConnected(1);
    const local = loopbackTransport(wasm);
    await local.request({ op: 'new', config });
    const sites = await coord.hostSites('solar_array');
    const order: Order = {
      type: 'build',
      kind: 'solar_array',
      q: sites[0]?.[0] ?? 0,
      r: sites[0]?.[1] ?? 0,
    };
    for (let t = 1; t <= 5; t++) {
      const orders = t === 2 ? [order] : [];
      await coord.localSubmit(orders);
      await coord.guestMessage(1, submit(t));
      await local.request({ op: 'submit', player: 0, orders });
      await local.request({ op: 'submit', player: 1, orders: [] });
      await local.request({ op: 'resolve' });
    }
    const online = await coord.save();
    const offline = await local.request({ op: 'save' });
    expect(offline.ok && (JSON.parse(String(offline.value)) as { game: string }).game).toBe(
      (JSON.parse(online) as { game: string }).game,
    );
  });
});
