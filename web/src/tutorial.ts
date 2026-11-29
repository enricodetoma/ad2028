/**
 * Tutorial seams (Stage 2 step 2.16): scenarios are JSON files in `/data/scenarios` made of steps;
 * each step shows a localized text, highlights a DOM element and waits for a condition on the game.
 * Content (the real lessons) arrives in Stage 4; this is only the loader, the runner and the
 * highlight API.
 */
import type { MessageKey } from './i18n';
import type { BuildingKey, GameConfig, GoalKey, Order, PlayerViewMsg } from './protocol';

export type Condition =
  | { type: 'kind_selected' }
  | { type: 'draft_has_build'; kind: BuildingKey }
  | { type: 'turn_at_least'; turn: number }
  | { type: 'building_exists'; kind: BuildingKey }
  | { type: 'goal_done'; goal: GoalKey }
  | { type: 'building_count'; kind: BuildingKey; count: number }
  | { type: 'building_operational'; kind: BuildingKey }
  | { type: 'life_support_positive' }
  | { type: 'draft_has_cargo' }
  | { type: 'draft_has_launch' }
  | { type: 'cargo_delivered' }
  | { type: 'satellite_exists' };

export interface Step {
  id: string;
  /** Locale key of the instruction. */
  text: MessageKey;
  /** CSS selector of the element to highlight. */
  highlight?: string;
  until: Condition;
}

export interface Scenario {
  id: string;
  config: GameConfig;
  steps: Step[];
}

/** What the runner can observe about the game. */
export interface Snapshot {
  view: PlayerViewMsg;
  draft: readonly Order[];
  kindSelected: boolean;
}

export function conditionMet(c: Condition, s: Snapshot): boolean {
  switch (c.type) {
    case 'kind_selected':
      return s.kindSelected;
    case 'draft_has_build':
      return s.draft.some((o) => o.type === 'build' && o.kind === c.kind);
    case 'turn_at_least':
      return s.view.turn >= c.turn;
    case 'building_exists':
      return s.view.structures.some((x) => x.owner === s.view.viewer && x.kind === c.kind);
    case 'goal_done':
      return s.view.own.goals.done[c.goal] !== null;
    case 'building_count':
      return (
        s.view.structures.filter((x) => x.owner === s.view.viewer && x.kind === c.kind).length >=
        c.count
      );
    case 'building_operational':
      return s.view.structures.some(
        (x) => x.owner === s.view.viewer && x.kind === c.kind && x.build_left === 0,
      );
    case 'life_support_positive':
      return (['oxygen', 'water', 'food', 'energy'] as const).every(
        (k) => s.view.own.last_net[k] > 0,
      );
    case 'draft_has_cargo':
      return s.draft.some((o) => o.type === 'request_cargo');
    case 'draft_has_launch':
      return s.draft.some((o) => o.type === 'launch');
    case 'cargo_delivered':
      return s.view.own.last_cargo_turn !== null;
    case 'satellite_exists':
      return s.view.satellites.some((x) => x.owner === s.view.viewer);
  }
}

const CONDITION_TYPES = [
  'kind_selected',
  'draft_has_build',
  'turn_at_least',
  'building_exists',
  'goal_done',
  'building_count',
  'building_operational',
  'life_support_positive',
  'draft_has_cargo',
  'draft_has_launch',
  'cargo_delivered',
  'satellite_exists',
];

/** Validates untrusted JSON (a scenario file) and returns it typed, or `undefined`. */
export function parseScenario(raw: unknown): Scenario | undefined {
  if (typeof raw !== 'object' || raw === null) return undefined;
  const r = raw as Record<string, unknown>;
  if (
    typeof r['id'] !== 'string' ||
    typeof r['config'] !== 'object' ||
    !Array.isArray(r['steps'])
  ) {
    return undefined;
  }
  for (const step of r['steps']) {
    if (typeof step !== 'object' || step === null) return undefined;
    const s = step as Record<string, unknown>;
    const until = s['until'] as Record<string, unknown> | undefined;
    if (typeof s['id'] !== 'string' || typeof s['text'] !== 'string') return undefined;
    if (!until || !CONDITION_TYPES.includes(String(until['type']))) return undefined;
  }
  return raw as Scenario;
}

export interface TutorialHooks {
  /** Shows the current step (or `null` when finished). */
  onStep(step: Step | null, index: number, total: number): void;
}

/** Walks a scenario: re-evaluates the current condition on every game update. */
export class TutorialRunner {
  private index = 0;

  constructor(
    readonly scenario: Scenario,
    private readonly hooks: TutorialHooks,
    private highlighted: HTMLElement | null = null,
  ) {
    this.show();
  }

  get finished(): boolean {
    return this.index >= this.scenario.steps.length;
  }

  /** Call after every state change. Advances through all satisfied steps. */
  update(snapshot: Snapshot): void {
    let moved = false;
    while (!this.finished) {
      const step = this.scenario.steps[this.index];
      if (!step || !conditionMet(step.until, snapshot)) break;
      this.index++;
      moved = true;
    }
    if (moved) this.show();
  }

  skip(): void {
    this.index = this.scenario.steps.length;
    this.show();
  }

  private show(): void {
    this.highlighted?.classList.remove('tutorial-highlight');
    this.highlighted = null;
    const step = this.scenario.steps[this.index] ?? null;
    if (step?.highlight && typeof document !== 'undefined') {
      this.highlighted = document.querySelector<HTMLElement>(step.highlight);
      this.highlighted?.classList.add('tutorial-highlight');
    }
    this.hooks.onStep(step, this.index, this.scenario.steps.length);
  }
}
