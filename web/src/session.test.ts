import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { EngineError } from './core-game';
import { PROTOCOL_VERSION, type GameConfig, type Order } from './protocol';
import { LocalSession, loopbackTransport } from './session';

const wasm = readFileSync(new URL('./wasm/ad2028_wasm_bg.wasm', import.meta.url));
const config: GameConfig = {
  seed: '2028',
  radius: 24,
  players: 3,
  seats: ['human', 'normal', 'hard'],
};

describe('LocalSession over the loopback transport', () => {
  it('serves a tagged, versioned, fog-filtered view', async () => {
    const s = await LocalSession.create(loopbackTransport(wasm), config);
    const v = await s.view();
    expect(v.type).toBe('player_view');
    expect(v.protocol_version).toBe(PROTOCOL_VERSION);
    expect(v.turn).toBe(1);
    expect(v.structures.every((x) => x.owner === 0)).toBe(true);
    expect(v.tiles.length).toBe(5 * (3 * 24 * 25 + 1));
    s.close();
  });

  it('exposes the rules table so the UI never duplicates numbers', async () => {
    const s = await LocalSession.create(loopbackTransport(wasm), config);
    const r = await s.rules();
    const md = r.buildings.find((b) => b.kind === 'mass_driver');
    expect(md?.cost.minerals).toBeGreaterThan(0);
    expect(r.nodes.find((n) => n.node === 'l1')?.slots).toBeGreaterThan(0);
  });

  it('plays turns: AI seats act, the human queue applies, turns advance', async () => {
    const s = await LocalSession.create(loopbackTransport(wasm), config);
    const sites = await s.validSites('solar_array');
    expect(sites.length).toBeGreaterThan(0);
    const [q, r] = sites[0] ?? [0, 0];
    const orders: Order[] = [{ type: 'build', kind: 'solar_array', q, r }];
    const res = await s.endTurn(orders);
    expect(res.resolved).toBe(1);
    expect(res.turn).toBe(2);
    const mine = res.events['0'] ?? [];
    expect(mine.some((e) => e.type === 'construction_started')).toBe(true);
    expect(Object.keys(res.events)).toEqual(['0']);
    const v = await s.view();
    expect(v.structures.some((x) => x.kind === 'solar_array' && x.q === q && x.r === r)).toBe(true);
  });

  it('rejected orders come back keyed and never abort the turn', async () => {
    const s = await LocalSession.create(loopbackTransport(wasm), config);
    const res = await s.endTurn([{ type: 'build', kind: 'habitat', q: 999, r: 999 }]);
    const rejected = (res.events['0'] ?? []).find((e) => e.type === 'order_rejected');
    expect(rejected).toMatchObject({ reason: 'off_map' });
  });

  it('saves and restores a session with an identical continuation', async () => {
    const a = await LocalSession.create(loopbackTransport(wasm), config);
    for (let i = 0; i < 4; i++) await a.endTurn([]);
    const save = await a.save();
    const b = await LocalSession.load(loopbackTransport(wasm), save);
    expect((await b.view()).turn).toBe(5);
    await a.endTurn([]);
    await b.endTurn([]);
    expect(await b.view()).toEqual(await a.view());
  });

  it('reports engine failures as stable codes', async () => {
    await expect(
      LocalSession.create(loopbackTransport(wasm), { ...config, seats: ['human'] }),
    ).rejects.toMatchObject({ code: 'game.invalid_config' });
    await expect(LocalSession.load(loopbackTransport(wasm), 'nope')).rejects.toMatchObject({
      code: 'save.bad_format',
    });
    const s = await LocalSession.create(loopbackTransport(wasm), config);
    await expect(s.validSites('nope')).rejects.toBeInstanceOf(EngineError);
  });
});
