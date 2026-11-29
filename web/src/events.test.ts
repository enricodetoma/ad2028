import { describe, expect, it } from 'vitest';
import { REJECT_TIPS, describeEvent, isLogged, severity, summarizeTurn } from './events';
import { createTranslator } from './i18n';
import {
  BUILDING_KEYS,
  GOAL_KEYS,
  MARS_GOAL_KEYS,
  NODE_KEYS,
  REJECT_KEYS,
  RESOURCE_KEYS,
  SATELLITE_KEYS,
  SUPERPOWER_KEYS,
  type GameEvent,
} from './protocol';

describe('event descriptions', () => {
  const samples: GameEvent[] = [
    { type: 'order_rejected', player: 0, index: 2, reason: 'out_of_range' },
    { type: 'hex_contested', q: 1, r: -2, contenders: [0, 1] },
    { type: 'slot_contested', node: 'l1', contenders: [0, 1] },
    { type: 'construction_started', player: 1, kind: 'habitat', q: 3, r: 4 },
    { type: 'construction_completed', player: 0, kind: 'mass_driver', q: 0, r: 0 },
    { type: 'structure_demolished', player: 0, kind: 'outpost', q: 0, r: 0 },
    { type: 'cargo_requested', player: 0, due: 7 },
    { type: 'cargo_delivered', player: 0, permille: 600 },
    { type: 'satellite_launched', player: 0, id: 1, kind: 'solar_shade', node: 'l1', arrival: 9 },
    { type: 'satellite_arrived', player: 2, id: 1, kind: 'relay_power', node: 'l2' },
    { type: 'life_support_shortage', player: 0, resource: 'water' },
    { type: 'climate_threshold', level: 2, severity: 40 },
    { type: 'climate_eased', level: 1 },
    { type: 'goal_completed', player: 0, goal: 'solar_shield' },
    { type: 'phase1_completed', player: 0 },
    { type: 'martian_pioneer', player: 1 },
    { type: 'mars_hex_contested', q: 1, r: -1, contenders: [0, 1] },
    { type: 'mars_life_support_shortage', player: 0, resource: 'oxygen' },
    { type: 'mars_structure_demolished', player: 0, kind: 'moxie_plant', q: 0, r: 1 },
    { type: 'mars_supply_requested', player: 0, due: 12 },
    { type: 'mars_supply_delivered', player: 0 },
    { type: 'mars_dust_storm_started', level: 'regional', duration: 4 },
    { type: 'mars_dust_storm_ended' },
    { type: 'mars_atmosphere_milestone', level: 1 },
    { type: 'mars_goal_completed', player: 0, goal: 'foothold' },
    { type: 'phase2_completed', player: 0 },
    { type: 'mars_campaign_won', player: 0 },
    { type: 'turn_advanced', turn: 5 },
  ];

  it.each(['en', 'it'] as const)('every event has a complete, placeholder-free %s text', (loc) => {
    const tr = createTranslator(loc);
    for (const e of samples) {
      const text = describeEvent(e, { tr, viewer: 0 });
      expect(text.length).toBeGreaterThan(3);
      expect(text).not.toMatch(/\{\w+\}/);
      expect(text).not.toMatch(/^(event|reject|building|orbit|goal|resource)\./);
    }
  });

  it('uses "You" for the viewer and a numbered name for others', () => {
    const tr = createTranslator('en');
    const mine = describeEvent(samples[3] as GameEvent, { tr, viewer: 1 });
    const theirs = describeEvent(samples[3] as GameEvent, { tr, viewer: 0 });
    expect(mine).toContain('You');
    expect(theirs).toContain('Player 2');
  });

  it('has a locale entry for every key family the protocol can produce', () => {
    for (const loc of ['en', 'it'] as const) {
      const tr = createTranslator(loc);
      const missing = (k: string) => tr.t(k as never) === k;
      for (const k of BUILDING_KEYS) expect(missing(`building.${k}.name`)).toBe(false);
      for (const k of BUILDING_KEYS) expect(missing(`building.${k}.desc`)).toBe(false);
      for (const k of GOAL_KEYS) expect(missing(`goal.${k}.name`)).toBe(false);
      for (const k of MARS_GOAL_KEYS) {
        expect(missing(`mars_goal.${k}.name`)).toBe(false);
        expect(missing(`mars_goal.${k}.desc`)).toBe(false);
      }
      for (const k of NODE_KEYS) expect(missing(`orbit.${k}.name`)).toBe(false);
      for (const k of SATELLITE_KEYS) expect(missing(`satellite.${k}.name`)).toBe(false);
      for (const k of SUPERPOWER_KEYS) expect(missing(`superpower.${k}.name`)).toBe(false);
      for (const k of RESOURCE_KEYS) expect(missing(`resource.${k}`)).toBe(false);
      for (const k of REJECT_KEYS) expect(missing(`reject.${k}`)).toBe(false);
    }
  });

  it('classifies severity and hides the turn marker from the log', () => {
    expect(severity(samples[10] as GameEvent)).toBe('bad');
    expect(severity(samples[13] as GameEvent)).toBe('good');
    expect(severity(samples[3] as GameEvent)).toBe('info');
    expect(isLogged(samples.at(-1) as GameEvent)).toBe(false);
    expect(isLogged(samples[0] as GameEvent)).toBe(true);
  });

  it('summarises a turn into three headline counts', () => {
    const events: GameEvent[] = [
      { type: 'construction_completed', player: 0, kind: 'habitat', q: 0, r: 0 },
      { type: 'construction_completed', player: 0, kind: 'outpost', q: 1, r: 0 },
      { type: 'order_rejected', player: 0, index: 0, reason: 'occupied' },
      { type: 'life_support_shortage', player: 0, resource: 'water' },
      { type: 'climate_threshold', level: 1, severity: 5 },
      { type: 'goal_completed', player: 0, goal: 'closed_loop' },
    ];
    expect(summarizeTurn(events)).toEqual({ completed: 2, refused: 1, alerts: 2 });
    expect(summarizeTurn([])).toEqual({ completed: 0, refused: 0, alerts: 0 });
  });
});

describe('refusal tips', () => {
  it.each(['en', 'it'] as const)('every common refusal says what to do next (%s)', (loc) => {
    const tr = createTranslator(loc);
    for (const reason of REJECT_TIPS) {
      expect(REJECT_KEYS as readonly string[]).toContain(reason);
      const text = describeEvent(
        { type: 'order_rejected', player: 0, index: 0, reason } as GameEvent,
        { tr, viewer: 0 },
      );
      const tip = tr.t(`tip.reject.${reason}` as 'tip.reject.occupied');
      expect(tip).not.toMatch(/^tip\./);
      expect(text).toContain(tip);
    }
  });

  it('a refusal without a tip is just the reason', () => {
    const tr = createTranslator('en');
    const text = describeEvent(
      { type: 'order_rejected', player: 0, index: 0, reason: 'too_many_orders' } as GameEvent,
      { tr, viewer: 0 },
    );
    expect(text).toBe('Order 1 refused: too many orders');
  });
});
