import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import basics from '../../data/scenarios/basics.json';
import { SCENARIOS } from './scenarios';
import { createTranslator } from './i18n';
import type { Order } from './protocol';
import { LocalSession, loopbackTransport } from './session';
import {
  TutorialRunner,
  conditionMet,
  lessonParams,
  tutorialLabels,
  parseScenario,
  type Scenario,
  type Snapshot,
} from './tutorial';
import { loadCompleted, markCompleted, markOffered, wasOffered } from './tutorial-progress';
import { nextScenario } from './scenarios';

const wasm = readFileSync(new URL('./wasm/ad2028_wasm_bg.wasm', import.meta.url));

describe('every shipped scenario', () => {
  it('is valid, has a title and step texts in both languages, and a playable setup', () => {
    expect(SCENARIOS.map((s) => s.id)).toEqual([
      'interface',
      'basics',
      'lifesupport',
      'goals',
      'cargo',
      'orbit',
      'climate',
      'mars',
      'titan',
    ]);
    for (const loc of ['en', 'it'] as const) {
      const tr = createTranslator(loc);
      for (const sc of SCENARIOS) {
        for (const part of ['title', 'summary'] as const) {
          expect(tr.t(`tutorial.${sc.id as 'basics'}.${part}`)).not.toMatch(/^tutorial\./);
        }
        for (const step of sc.steps) {
          for (const key of [step.text, step.why, step.hint]) {
            if (key) expect(tr.t(key), key).not.toBe(key);
          }
        }
      }
    }
    for (const sc of SCENARIOS) {
      expect(sc.config.seats?.[0]).toBe('human');
      expect(sc.steps.length).toBeGreaterThan(2);
    }
  });

  it('every lesson step explains why, and every action step offers a hint', () => {
    for (const sc of SCENARIOS) {
      for (const step of sc.steps) {
        expect(step.why, `${sc.id}.${step.id} needs a reason`).toBeDefined();
        if (step.until.type !== 'acknowledged') {
          expect(step.hint, `${sc.id}.${step.id} needs a hint`).toBeDefined();
        }
      }
    }
  });

  it('highlights only elements that exist on the page', () => {
    const html = readFileSync(new URL('../index.html', import.meta.url), 'utf8');
    for (const sc of SCENARIOS) {
      for (const step of sc.steps) {
        const id = /^#([\w-]+)$/.exec(step.highlight ?? '')?.[1];
        expect(id, `${sc.id}.${step.id} highlights an #id`).toBeDefined();
        expect(html, `${sc.id}.${step.id}: #${id}`).toMatch(new RegExp(`id="${id}"`));
      }
    }
  });

  it('every {placeholder} in a lesson text is a number the rules provide', async () => {
    const session = await LocalSession.create(loopbackTransport(wasm), {
      seed: '2028',
      radius: 24,
      players: 2,
    });
    const params = lessonParams(await session.rules());
    for (const v of Object.values(params)) expect(v).toBeGreaterThan(0);
    const keys = new Set<string>();
    for (const loc of ['en', 'it'] as const) {
      const json = JSON.parse(
        readFileSync(new URL(`../../locales/${loc}.json`, import.meta.url), 'utf8'),
      ) as Record<string, string>;
      for (const [k, text] of Object.entries(json)) {
        if (!k.startsWith('tutorial.')) continue;
        for (const m of text.matchAll(/\{(\w+)\}/g)) keys.add(m[1] ?? '');
      }
    }
    // `current`, `total` and `title` are filled by the card itself; `ui_*` and `b_*` are interface labels.
    const labels = tutorialLabels(createTranslator('en'));
    for (const name of keys) {
      if (['current', 'total', 'title'].includes(name)) continue;
      expect({ ...labels, ...params }, `placeholder {${name}}`).toHaveProperty(name);
    }
  });

  it('lesson texts name the interface through labels, never by hand-typed names', () => {
    // Distinctive names only: words like "Goals" or "Climate" are also ordinary words.
    const typed: Record<'en' | 'it', string[]> = {
      en: [
        'End turn',
        'Solar array',
        'Electrolyzer',
        'Greenhouse',
        'Launchpad',
        'Request Earth cargo',
        'Queue launch',
        'Queued orders',
        'Hex details',
      ],
      it: [
        'Termina turno',
        'Pannelli solari',
        'Elettrolizzatore',
        'Rampa di lancio',
        'Richiedi cargo',
        'Metti in coda il lancio',
        'Ordini in coda',
        'Dettagli esagono',
      ],
    };
    for (const loc of ['en', 'it'] as const) {
      const json = JSON.parse(
        readFileSync(new URL(`../../locales/${loc}.json`, import.meta.url), 'utf8'),
      ) as Record<string, string>;
      for (const [key, text] of Object.entries(json)) {
        if (!key.startsWith('tutorial.') || /\.(title|summary)$/.test(key)) continue;
        for (const name of typed[loc]) {
          expect(text, `${loc} ${key} types "${name}" by hand`).not.toContain(name);
        }
      }
    }
  });

  it('every text renders with no placeholder left over, in both languages', () => {
    for (const loc of ['en', 'it'] as const) {
      const tr = createTranslator(loc);
      const params = {
        ...tutorialLabels(tr),
        loop_turns: 5,
        hold_turns: 3,
        modules: 3,
        range: 3,
        driver_turns: 6,
        cargo_delay: 3,
        shade_minerals: 70,
        shade_credits: 60,
      };
      for (const sc of SCENARIOS) {
        for (const step of sc.steps) {
          for (const key of [step.text, step.why, step.hint]) {
            if (key) expect(tr.t(key, params), `${loc} ${key}`).not.toMatch(/[{}]/);
          }
        }
      }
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
    expect(seen.at(-1)).toBe('built');
    expect(runner.finished).toBe(false);
    runner.acknowledge(await snap([], false));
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

describe('explanation steps and progress', () => {
  const find = (id: string): Scenario => {
    const sc = SCENARIOS.find((x) => x.id === id);
    if (!sc) throw new Error(id);
    return sc;
  };

  it('an explanation step waits for "Got it" and nothing else', async () => {
    const sc = find('interface');
    const session = await LocalSession.create(loopbackTransport(wasm), sc.config);
    const seen: (string | null)[] = [];
    const runner = new TutorialRunner(sc, { onStep: (st) => seen.push(st?.id ?? null) });
    const snap: Snapshot = { view: await session.view(), draft: [], kindSelected: false };
    runner.update(snap);
    runner.update({ ...snap, kindSelected: true });
    expect(runner.current?.id).toBe('map');
    for (let i = 0; i < sc.steps.length - 1; i++) runner.acknowledge(snap);
    expect(runner.current?.id).toBe('end');
    expect(runner.finished).toBe(false);
    runner.acknowledge(snap);
    expect(runner.finished).toBe(true);
    expect(seen.at(-1)).toBeNull();
  });

  it('one acknowledgement moves exactly one step, even when the next also waits for one', async () => {
    const sc = find('goals');
    const session = await LocalSession.create(loopbackTransport(wasm), sc.config);
    const runner = new TutorialRunner(sc, { onStep: () => undefined });
    const snap: Snapshot = { view: await session.view(), draft: [], kindSelected: false };
    runner.acknowledge(snap);
    expect(runner.current?.id).toBe('closed_loop');
  });

  it('lessons are chained in teaching order', () => {
    expect(nextScenario('interface')?.id).toBe('basics');
    expect(nextScenario('orbit')?.id).toBe('climate');
    expect(nextScenario('climate')?.id).toBe('mars');
    expect(nextScenario('mars')?.id).toBe('titan');
    expect(nextScenario('titan')).toBeUndefined();
    expect(nextScenario('nope')).toBeUndefined();
  });

  it('completed lessons are remembered, tolerate corrupt or blocked storage', () => {
    const mem = new Map<string, string>();
    const storage = {
      getItem: (k: string) => mem.get(k) ?? null,
      setItem: (k: string, v: string) => void mem.set(k, v),
    };
    expect([...loadCompleted(storage)]).toEqual([]);
    markCompleted('basics', storage);
    markCompleted('interface', storage);
    markCompleted('basics', storage);
    expect([...loadCompleted(storage)].sort()).toEqual(['basics', 'interface']);
    mem.set('ad2028.tutorial.done', '{broken');
    expect([...loadCompleted(storage)]).toEqual([]);
    mem.set('ad2028.tutorial.done', '[1,"cargo",null]');
    expect([...loadCompleted(storage)]).toEqual(['cargo']);
    expect(() =>
      markCompleted('x', {
        getItem: () => {
          throw new Error('blocked');
        },
        setItem: () => {
          throw new Error('blocked');
        },
      }),
    ).not.toThrow();
  });

  it('the first-run offer is remembered and never repeats, even with blocked storage', () => {
    const mem = new Map<string, string>();
    const storage = {
      getItem: (k: string) => mem.get(k) ?? null,
      setItem: (k: string, v: string) => void mem.set(k, v),
    };
    expect(wasOffered(storage)).toBe(false);
    markOffered(storage);
    expect(wasOffered(storage)).toBe(true);
    const blocked = {
      getItem: () => {
        throw new Error('blocked');
      },
    };
    expect(wasOffered(blocked)).toBe(true);
  });

  it('the new conditions: satellite_count and share_at_least', async () => {
    const session = await LocalSession.create(loopbackTransport(wasm), find('orbit').config);
    const s: Snapshot = { view: await session.view(), draft: [], kindSelected: false };
    expect(conditionMet({ type: 'satellite_count', kind: 'solar_shade', count: 1 }, s)).toBe(false);
    expect(conditionMet({ type: 'satellite_count', kind: 'solar_shade', count: 0 }, s)).toBe(true);
    expect(conditionMet({ type: 'share_at_least', permille: 0 }, s)).toBe(true);
    expect(conditionMet({ type: 'share_at_least', permille: 1000 }, s)).toBe(false);
    expect(conditionMet({ type: 'acknowledged' }, s)).toBe(false);
    expect(conditionMet({ type: 'acknowledged' }, { ...s, acknowledged: true })).toBe(true);
  });
});
