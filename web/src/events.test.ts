import { describe, expect, it } from 'vitest';
import { REJECT_TIPS, describeEvent, isLogged, severity, summarizeTurn } from './events';
import { createTranslator } from './i18n';
import {
  ASTROBIOLOGY_PILLAR_KEYS,
  BUILDING_KEYS,
  CERES_GOAL_KEYS,
  EUROPA_GOAL_KEYS,
  GOAL_KEYS,
  INTERSTELLAR_TECH_KEYS,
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
    {
      type: 'astrobiology_discovery',
      player: 0,
      pillar: 'ceres',
      tech: 'bio_regen_ecology',
    },
    {
      type: 'surface_construction_started',
      layer: 'ceres',
      player: 0,
      kind: 'brine_extractor',
      q: 1,
      r: 0,
    },
    {
      type: 'surface_construction_completed',
      layer: 'ceres',
      player: 0,
      kind: 'belt_drydock',
      q: 0,
      r: 1,
    },
    {
      type: 'surface_structure_demolished',
      layer: 'ceres',
      player: 0,
      kind: 'outpost',
      q: -1,
      r: 1,
    },
    { type: 'surface_hex_contested', layer: 'ceres', q: 2, r: 0, contenders: [0, 1] },
    { type: 'surface_life_support_shortage', layer: 'ceres', player: 0, resource: 'water' },
    { type: 'surface_supply_requested', layer: 'ceres', player: 0, due: 9 },
    { type: 'surface_supply_delivered', layer: 'ceres', player: 0 },
    {
      type: 'surface_hazard_changed',
      layer: 'ceres',
      hazard: 1,
      hazard_key: 'vapor_outgassing',
      duration: 3,
    },
    { type: 'surface_hazard_changed', layer: 'ceres', hazard: 0, hazard_key: 'calm', duration: 0 },
    {
      type: 'surface_goal_completed',
      layer: 'ceres',
      player: 0,
      goal_index: 0,
      goal: 'ceres_foothold',
    },
    { type: 'outer_transit_started', layer: 'ceres', player: 0, arrival: 7 },
    { type: 'outer_arrived', layer: 'ceres', player: 0 },
    { type: 'outer_campaign_won', layer: 'ceres', player: 0 },
    {
      type: 'astrobiology_discovery',
      player: 0,
      pillar: 'europa',
      tech: 'radiotrophic_shielding',
    },
    {
      type: 'surface_hazard_changed',
      layer: 'europa',
      hazard: 2,
      hazard_key: 'radiation_storm',
      duration: 2,
    },
    {
      type: 'surface_hazard_changed',
      layer: 'europa',
      hazard: 0,
      hazard_key: 'quiet_tide',
      duration: 0,
    },
    {
      type: 'surface_goal_completed',
      layer: 'europa',
      player: 0,
      goal_index: 0,
      goal: 'shielded_sub_ice_colony',
    },
    { type: 'outer_campaign_won', layer: 'europa', player: 0 },
    { type: 'asi_discovered', player: 0, first: true },
    { type: 'asi_discovered', player: 1, first: false },
    { type: 'asi_uprising', initial_captures: 2 },
    { type: 'comms_cut', player: 0, layer: 'moon', source: { kind: 'earth' } },
    { type: 'asi_signal_intrusion', player: 0, layer: 'moon', level: 25 },
    { type: 'base_captured_by_asi', victim: 1, layer: 'moon', by_probe: false },
    { type: 'base_captured_by_asi', victim: 1, layer: 'mars', by_probe: true },
    { type: 'player_eliminated', player: 1 },
    {
      type: 'asi_probe_launched',
      id: 1,
      from: null,
      target: 0,
      layer: 'moon',
      arrival: 10,
      strength: 55,
    },
    { type: 'asi_probe_intercepted', by: 0, id: 1, damage: 25, remaining_strength: 30 },
    {
      type: 'asi_probe_impact',
      id: 1,
      target: 0,
      layer: 'moon',
      damage: 30,
      remaining_integrity: 70,
    },
    {
      type: 'asi_strike_launched',
      id: 2,
      by: 0,
      from: 'moon',
      origin: 1,
      layer: 'moon',
      arrival: 9,
    },
    { type: 'asi_strike_impact', by: 0, origin: 1, layer: 'moon', remaining_integrity: 40 },
    { type: 'asi_base_purged', by: 0, origin: 1, layer: 'moon', reclaimed: false },
    { type: 'asi_base_purged', by: 0, origin: 1, layer: 'mars', reclaimed: true },
    { type: 'asi_total_victory' },
    { type: 'asi_crisis_won', player: 0 },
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

  it('renders ASI_PLAYER_ID (250) and classifies ASI event severities', () => {
    const trEn = createTranslator('en');
    const trIt = createTranslator('it');
    expect(
      describeEvent({ type: 'player_eliminated', player: 250 }, { tr: trEn, viewer: 0 }),
    ).toContain('ASI Collective');
    expect(
      describeEvent({ type: 'player_eliminated', player: 250 }, { tr: trIt, viewer: 0 }),
    ).toContain('Collettivo ASI');
    expect(severity({ type: 'asi_uprising', initial_captures: 1 })).toBe('bad');
    expect(
      severity({ type: 'asi_base_purged', by: 0, origin: 1, layer: 'moon', reclaimed: false }),
    ).toBe('good');
    expect(severity({ type: 'asi_crisis_won', player: 0 })).toBe('good');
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
      for (const k of CERES_GOAL_KEYS) {
        expect(missing(`ceres_goal.${k}.name`)).toBe(false);
        expect(missing(`ceres_goal.${k}.desc`)).toBe(false);
      }
      for (const k of EUROPA_GOAL_KEYS) {
        expect(missing(`europa_goal.${k}.name`)).toBe(false);
        expect(missing(`europa_goal.${k}.desc`)).toBe(false);
      }
      for (const k of ['quiet_tide', 'tidal_flex', 'radiation_storm'] as const) {
        expect(missing(`europa_cycle.${k}`)).toBe(false);
      }
      for (const k of NODE_KEYS) expect(missing(`orbit.${k}.name`)).toBe(false);
      for (const k of SATELLITE_KEYS) expect(missing(`satellite.${k}.name`)).toBe(false);
      for (const k of SUPERPOWER_KEYS) expect(missing(`superpower.${k}.name`)).toBe(false);
      for (const k of RESOURCE_KEYS) expect(missing(`resource.${k}`)).toBe(false);
      for (const k of REJECT_KEYS) expect(missing(`reject.${k}`)).toBe(false);
      for (const k of ASTROBIOLOGY_PILLAR_KEYS)
        expect(missing(`astrobiology.pillar.${k}`)).toBe(false);
      for (const k of INTERSTELLAR_TECH_KEYS) expect(missing(`astrobiology.tech.${k}`)).toBe(false);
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
