/**
 * Tutorials: scenarios are JSON files in `/data/scenarios` made of steps; each step shows a localized
 * instruction (and optionally a reason and a hint), highlights a DOM element and waits for a condition
 * on the game, or for the player to press "Got it" (`acknowledged`) when it only explains something.
 * Numbers that come from the rules (turns to hold a goal, modules required...) are not typed into the
 * texts: they are `{placeholders}` filled from the engine's own rules by `lessonParams`.
 */
import type { MessageKey, Params, Translator } from './i18n';
import type {
  BuildingKey,
  GameConfig,
  GoalKey,
  Order,
  PlayerViewMsg,
  RulesMsg,
  SatelliteKey,
} from './protocol';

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
  | { type: 'satellite_exists' }
  /** An own satellite has reached its destination (it may still be in flight before that). */
  | { type: 'satellite_arrived' }
  /** An Earth cargo delivery is on its way. */
  | { type: 'cargo_in_flight' }
  | { type: 'satellite_count'; kind: SatelliteKey; count: number }
  | { type: 'share_at_least'; permille: number }
  | { type: 'mars_building_exists'; kind: BuildingKey }
  | { type: 'mars_building_operational'; kind: BuildingKey }
  | { type: 'mars_life_support_positive' }
  | { type: 'mars_supply_in_flight' }
  | { type: 'titan_building_exists'; kind: BuildingKey }
  | { type: 'titan_building_operational'; kind: BuildingKey }
  | { type: 'titan_life_support_positive' }
  | { type: 'titan_supply_in_flight' }
  /** An explanation step: done when the player presses "Got it". */
  | { type: 'acknowledged' };

export interface Step {
  id: string;
  /** Locale key of the instruction: what to do or look at. */
  text: MessageKey;
  /** Locale key of the reason: why this matters for the game. */
  why?: MessageKey;
  /** Locale key of a hint, shown only when the player asks for it. */
  hint?: MessageKey;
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
  /** The player pressed "Got it" on the current explanation step. */
  acknowledged?: boolean;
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
    case 'satellite_arrived':
      return s.view.satellites.some(
        (x) => x.owner === s.view.viewer && x.arrival_turn <= s.view.turn,
      );
    case 'cargo_in_flight':
      return s.view.own.cargo_due.length > 0;
    case 'satellite_count':
      return (
        s.view.satellites.filter((x) => x.owner === s.view.viewer && x.kind === c.kind).length >=
        c.count
      );
    case 'share_at_least':
      return s.view.own.share_permille >= c.permille;
    case 'mars_building_exists':
      return (
        s.view.mars?.structures.some((x) => x.owner === s.view.viewer && x.kind === c.kind) ?? false
      );
    case 'mars_building_operational':
      return (
        s.view.mars?.structures.some(
          (x) => x.owner === s.view.viewer && x.kind === c.kind && x.build_left === 0,
        ) ?? false
      );
    case 'mars_life_support_positive':
      return (['oxygen', 'water', 'food', 'energy'] as const).every(
        (k) => s.view.own.mars_last_net[k] > 0,
      );
    case 'mars_supply_in_flight':
      return s.view.own.mars_supply_due.length > 0;
    case 'titan_building_exists':
      return (
        s.view.titan?.structures.some((x) => x.owner === s.view.viewer && x.kind === c.kind) ??
        false
      );
    case 'titan_building_operational':
      return (
        s.view.titan?.structures.some(
          (x) => x.owner === s.view.viewer && x.kind === c.kind && x.build_left === 0,
        ) ?? false
      );
    case 'titan_life_support_positive':
      return (['oxygen', 'water', 'food', 'energy'] as const).every(
        (k) => s.view.own.titan_last_net[k] > 0,
      );
    case 'titan_supply_in_flight':
      return s.view.own.titan_supply_due.length > 0;
    case 'acknowledged':
      return s.acknowledged === true;
  }
}

/**
 * The interface labels lesson texts refer to (`{ui_end_turn}`, `{ui_build}`, `{b_solar_array}`...), read from the
 * active language so a text can never name a button or building differently from the screen.
 */
export function tutorialLabels(tr: Translator): Params {
  return {
    ui_build: tr.t('panel.build'),
    ui_colony: tr.t('panel.colony'),
    ui_goals: tr.t('panel.goals'),
    ui_climate: tr.t('panel.climate'),
    ui_orbit: tr.t('panel.orbit'),
    ui_rivals: tr.t('panel.rivals'),
    ui_hex: tr.t('panel.hex'),
    ui_orders: tr.t('panel.orders'),
    ui_end_turn: tr.t('turn.end'),
    ui_request_cargo: tr.t('cargo.request'),
    ui_queue_launch: tr.t('orbit.launch'),
    b_solar_array: tr.t('building.solar_array.name'),
    b_electrolyzer: tr.t('building.electrolyzer.name'),
    b_greenhouse: tr.t('building.greenhouse.name'),
    b_factory: tr.t('building.factory.name'),
    b_launchpad: tr.t('building.launchpad.name'),
    b_solar_shade: tr.t('satellite.solar_shade.name'),
    b_moxie_plant: tr.t('building.moxie_plant.name'),
    b_geothermal_plant: tr.t('building.geothermal_plant.name'),
    b_atmo_processor: tr.t('building.atmo_processor.name'),
    b_methane_harvester: tr.t('building.methane_harvester.name'),
    b_tholin_refinery: tr.t('building.tholin_refinery.name'),
    b_cryo_turbine: tr.t('building.cryo_turbine.name'),
    b_ocean_drill: tr.t('building.ocean_drill.name'),
    b_titan_spaceport: tr.t('building.titan_spaceport.name'),
  };
}

/** Placeholder values for lesson texts, read from the engine's rules so the text cannot drift from them. */
export function lessonParams(rules: RulesMsg): Record<string, number> {
  const driver = rules.buildings.find((b) => b.kind === 'mass_driver');
  const shade = rules.satellites.find((x) => x.kind === 'solar_shade');
  return {
    loop_turns: rules.closed_loop_turns,
    hold_turns: rules.shield_hold_turns,
    modules: rules.shipyard_modules_required,
    range: rules.build_max_range,
    driver_turns: driver?.build_turns ?? 0,
    cargo_delay: rules.cargo_delay,
    shade_minerals: shade?.cost.minerals ?? 0,
    shade_credits: shade?.cost.credits ?? 0,
  };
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
  'satellite_arrived',
  'cargo_in_flight',
  'satellite_count',
  'share_at_least',
  'mars_building_exists',
  'mars_building_operational',
  'mars_life_support_positive',
  'mars_supply_in_flight',
  'titan_building_exists',
  'titan_building_operational',
  'titan_life_support_positive',
  'titan_supply_in_flight',
  'acknowledged',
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
    for (const optional of ['why', 'hint']) {
      if (s[optional] !== undefined && typeof s[optional] !== 'string') return undefined;
    }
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
  private acked = false;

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

  /** The current step, or `undefined` once finished. */
  get current(): Step | undefined {
    return this.scenario.steps[this.index];
  }

  /** The player pressed "Got it" on an explanation step. */
  acknowledge(snapshot: Snapshot): void {
    this.acked = true;
    this.update(snapshot);
  }

  /** Call after every state change. Advances through all satisfied steps. */
  update(snapshot: Snapshot): void {
    let moved = false;
    while (!this.finished) {
      const step = this.scenario.steps[this.index];
      if (!step || !conditionMet(step.until, { ...snapshot, acknowledged: this.acked })) break;
      this.index++;
      this.acked = false;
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
