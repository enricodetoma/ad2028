/** The shipped tutorial scenarios (`/data/scenarios/*.json`), validated at load time. */
import basics from '../../data/scenarios/basics.json';
import cargo from '../../data/scenarios/cargo.json';
import lifesupport from '../../data/scenarios/lifesupport.json';
import orbit from '../../data/scenarios/orbit.json';
import { parseScenario, type Scenario } from './tutorial';

export const SCENARIOS: readonly Scenario[] = [basics, lifesupport, cargo, orbit]
  .map((raw) => parseScenario(raw))
  .filter((s): s is Scenario => s !== undefined);

export type ScenarioId = 'basics' | 'lifesupport' | 'cargo' | 'orbit';
