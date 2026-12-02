/** The shipped tutorial lessons (`/data/scenarios/*.json`), validated at load time, in teaching order. */
import basics from '../../data/scenarios/basics.json';
import cargo from '../../data/scenarios/cargo.json';
import climate from '../../data/scenarios/climate.json';
import goals from '../../data/scenarios/goals.json';
import iface from '../../data/scenarios/interface.json';
import lifesupport from '../../data/scenarios/lifesupport.json';
import mars from '../../data/scenarios/mars.json';
import orbit from '../../data/scenarios/orbit.json';
import titan from '../../data/scenarios/titan.json';
import { parseScenario, type Scenario } from './tutorial';

export const SCENARIOS: readonly Scenario[] = [
  iface,
  basics,
  lifesupport,
  goals,
  cargo,
  orbit,
  climate,
  mars,
  titan,
]
  .map((raw) => parseScenario(raw))
  .filter((s): s is Scenario => s !== undefined);

export type ScenarioId =
  | 'interface'
  | 'basics'
  | 'lifesupport'
  | 'goals'
  | 'cargo'
  | 'orbit'
  | 'climate'
  | 'mars'
  | 'titan';

/** The lesson that follows `id` in the teaching order, if any. */
export function nextScenario(id: string): Scenario | undefined {
  const i = SCENARIOS.findIndex((s) => s.id === id);
  return i >= 0 ? SCENARIOS[i + 1] : undefined;
}
