import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import basics from '../../data/scenarios/basics.json';
import { SCENARIOS } from './scenarios';
import { createTranslator } from './i18n';
import type { Order } from './protocol';
import { LocalSession, loopbackTransport } from './session';
import { TutorialRunner, conditionMet, parseScenario, type Snapshot } from './tutorial';

const wasm = readFileSync(new URL('./wasm/ad2028_wasm_bg.wasm', import.meta.url));

describe('every shipped scenario', () => {
  it('is valid, has a title and step texts in both languages, and a playable setup', () => {
    expect(SCENARIOS.map((s) => s.id)).toEqual(['basics', 'lifesupport', 'cargo', 'orbit']);
    for (const loc of ['en', 'it'] as const) {
      const tr = createTranslator(loc);
      for (const sc of SCENARIOS) {
        const title = tr.t(`tutorial.${sc.id as 'basics'}.title`);
        expect(title).not.toMatch(/^tutorial\./);
        for (const step of sc.steps) expect(tr.t(step.text)).not.toBe(step.text);
      }
    }
    for (const sc of SCENARIOS) {
      expect(sc.config.seats?.[0]).toBe('human');
      expect(sc.steps.length).toBeGreaterThan(2);
    }
  });

  it('the new conditions read the real view', async () => {
    const session = await LocalSession.create(loopbackTransport(wasm), {
      seed: '2028',
      radius: 24,
      players: 2,
    });
    const view = await session.view();
    const s = {
      view,
      draft: [
        { type: 'request_cargo' },
        { type: 'launch', kind: 'solar_shade', to: 'l1' },
      ] as Order[],
      kindSelected: false,
    };
    expect(conditionMet({ type: 'draft_has_cargo' }, s)).toBe(true);
    expect(conditionMet({ type: 'draft_has_launch' }, s)).toBe(true);
    expect(conditionMet({ type: 'cargo_delivered' }, s)).toBe(false);
    expect(conditionMet({ type: 'satellite_exists' }, s)).toBe(false);
    expect(conditionMet({ type: 'life_support_positive' }, s)).toBe(false);
    expect(conditionMet({ type: 'building_count', kind: 'base', count: 1 }, s)).toBe(true);
    expect(conditionMet({ type: 'building_operational', kind: 'base' }, s)).toBe(true);
    expect(conditionMet({ type: 'building_operational', kind: 'factory' }, s)).toBe(false);
  });
});

describe('scenarios', () => {
  it('the shipped scenario is valid and all its texts exist in both languages', () => {
    const scenario = parseScenario(basics);
    expect(scenario?.steps.length).toBeGreaterThan(0);
    for (const loc of ['en', 'it'] as const) {
      const tr = createTranslator(loc);
      for (const step of scenario?.steps ?? []) {
        expect(tr.t(step.text)).not.toBe(step.text);
      }
    }
  });

  it('rejects malformed scenario files', () => {
    expect(parseScenario(null)).toBeUndefined();
    expect(parseScenario({ id: 'x' })).toBeUndefined();
    expect(
      parseScenario({
        id: 'x',
        config: {},
        steps: [{ id: 'a', text: 't', until: { type: 'nope' } }],
      }),
    ).toBeUndefined();
  });
});

describe('a trivial scenario loads and completes against the real engine', () => {
  it('walks every step as the player acts', async () => {
    const scenario = parseScenario(basics);
    if (!scenario) throw new Error('scenario');
    const session = await LocalSession.create(loopbackTransport(wasm), scenario.config);
    const seen: (string | null)[] = [];
    const runner = new TutorialRunner(scenario, {
      onStep: (step) => seen.push(step?.id ?? null),
    });
    const snap = async (draft: Order[], kindSelected: boolean): Promise<Snapshot> => ({
      view: await session.view(),
      draft,
      kindSelected,
    });

    runner.update(await snap([], false));
    expect(seen.at(-1)).toBe('pick');
    runner.update(await snap([], true));
    expect(seen.at(-1)).toBe('queue');
    const [q, r] = (await session.validSites('solar_array'))[0] ?? [0, 0];
    const order: Order = { type: 'build', kind: 'solar_array', q, r };
    runner.update(await snap([order], true));
    expect(seen.at(-1)).toBe('end');
    await session.endTurn([order]);
    runner.update(await snap([], false));
    expect(runner.finished).toBe(true);
    expect(seen.at(-1)).toBeNull();
  });

  it('conditions evaluate against the view', async () => {
    const session = await LocalSession.create(loopbackTransport(wasm), {
      seed: '2028',
      radius: 24,
      players: 2,
    });
    const s: Snapshot = { view: await session.view(), draft: [], kindSelected: false };
    expect(conditionMet({ type: 'turn_at_least', turn: 2 }, s)).toBe(false);
    expect(conditionMet({ type: 'goal_done', goal: 'mass_driver' }, s)).toBe(false);
    expect(conditionMet({ type: 'building_exists', kind: 'base' }, s)).toBe(true);
  });
});
