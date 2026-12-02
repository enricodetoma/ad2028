/**
 * Every lesson must be finishable: a scripted player follows the steps against the real engine and the
 * runner has to reach the end. A lesson that cannot be completed (too expensive, an unreachable
 * condition) is the worst kind of unclear tutorial, so this is a test and not a hope.
 */
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { DepositKind } from './core';
import type { BuildingKey, Order } from './protocol';
import { SCENARIOS } from './scenarios';
import { LocalSession, loopbackTransport } from './session';
import { TutorialRunner, type Condition, type Snapshot } from './tutorial';
import { titanMapFromView } from './view-model';

const wasm = readFileSync(new URL('./wasm/ad2028_wasm_bg.wasm', import.meta.url));
const MAX_TURNS = 80;

/** The orders a sensible player would queue this turn to move the current step forward. */
async function ordersFor(
  session: LocalSession,
  until: Condition,
  queued: Order[],
): Promise<Order[]> {
  const view = await session.view();
  const mine = (kind: BuildingKey): number =>
    view.structures.filter((x) => x.owner === view.viewer && x.kind === kind).length +
    queued.filter((o) => o.type === 'build' && o.kind === kind).length;
  const build = async (kind: BuildingKey): Promise<Order[]> => {
    const taken = new Set(
      queued
        .filter((o) => o.type === 'build')
        .map((o) => `${(o as { q: number }).q},${(o as { r: number }).r}`),
    );
    const site = (await session.validSites(kind)).find(([q, r]) => !taken.has(`${q},${r}`));
    if (site) return [{ type: 'build', kind, q: site[0], r: site[1] }];
    // Out of range (typically ice): an outpost extends the reach, as the lesson text says.
    const outpost = (await session.validSites('outpost')).find(([q, r]) => !taken.has(`${q},${r}`));
    return outpost ? [{ type: 'build', kind: 'outpost', q: outpost[0], r: outpost[1] }] : [];
  };
  const mineMars = (kind: BuildingKey): number =>
    (view.mars?.structures.filter((x) => x.owner === view.viewer && x.kind === kind).length ?? 0) +
    queued.filter((o) => o.type === 'build_mars' && o.kind === kind).length;
  const buildMars = async (kind: BuildingKey): Promise<Order[]> => {
    const taken = new Set(
      queued
        .filter((o) => o.type === 'build_mars')
        .map((o) => `${(o as { q: number }).q},${(o as { r: number }).r}`),
    );
    const site = (await session.validSites(kind, 'mars')).find(([q, r]) => !taken.has(`${q},${r}`));
    if (site) return [{ type: 'build_mars', kind, q: site[0], r: site[1] }];
    const outpost = (await session.validSites('outpost', 'mars')).find(
      ([q, r]) => !taken.has(`${q},${r}`),
    );
    return outpost ? [{ type: 'build_mars', kind: 'outpost', q: outpost[0], r: outpost[1] }] : [];
  };
  const mineTitan = (kind: BuildingKey): number =>
    (view.titan?.structures.filter((x) => x.owner === view.viewer && x.kind === kind).length ?? 0) +
    queued.filter((o) => o.type === 'build_titan' && o.kind === kind).length;
  const buildTitan = async (kind: BuildingKey): Promise<Order[]> => {
    const taken = new Set(
      queued
        .filter((o) => o.type === 'build_titan')
        .map((o) => `${(o as { q: number }).q},${(o as { r: number }).r}`),
    );
    const site = (await session.validSites(kind, 'titan')).find(
      ([q, r]) => !taken.has(`${q},${r}`),
    );
    if (site) return [{ type: 'build_titan', kind, q: site[0], r: site[1] }];
    const outposts = (await session.validSites('outpost', 'titan')).filter(
      ([q, r]) => !taken.has(`${q},${r}`),
    );
    if (outposts.length === 0) return [];
    const titanMap = titanMapFromView(view);
    const wantDeposit =
      kind === 'ocean_drill'
        ? DepositKind.CryoVent
        : kind === 'methane_harvester'
          ? DepositKind.HydrocarbonLake
          : kind === 'tholin_refinery'
            ? DepositKind.TholinDunes
            : undefined;
    const targets =
      wantDeposit !== undefined && titanMap
        ? titanMap.tiles.filter((t) => t.known && t.deposit?.kind === wantDeposit)
        : [];
    let best = outposts[0];
    if (targets.length > 0 && best) {
      let bestDist = Infinity;
      for (const [oq, or] of outposts) {
        for (const t of targets) {
          const dq = t.q - oq;
          const dr = t.r - or;
          const dist = (Math.abs(dq) + Math.abs(dq + dr) + Math.abs(dr)) / 2;
          if (dist < bestDist) {
            bestDist = dist;
            best = [oq, or];
          }
        }
      }
    }
    return best ? [{ type: 'build_titan', kind: 'outpost', q: best[0], r: best[1] }] : [];
  };
  switch (until.type) {
    case 'building_count':
    case 'draft_has_build':
      return mine(until.kind) < (until.type === 'building_count' ? until.count : 1)
        ? build(until.kind)
        : [];
    case 'building_exists':
      return mine(until.kind) < 1 ? build(until.kind) : [];
    case 'mars_building_exists':
    case 'mars_building_operational':
      return mineMars(until.kind) < 1 ? buildMars(until.kind) : [];
    case 'mars_supply_in_flight':
      return queued.some((o) => o.type === 'send_mars_supply')
        ? []
        : [{ type: 'send_mars_supply' }];
    case 'titan_building_exists':
    case 'titan_building_operational':
      return mineTitan(until.kind) < 1 ? buildTitan(until.kind) : [];
    case 'titan_supply_in_flight':
      return queued.some((o) => o.type === 'send_titan_supply')
        ? []
        : [{ type: 'send_titan_supply' }];
    case 'draft_has_cargo':
    case 'cargo_in_flight':
      return queued.some((o) => o.type === 'request_cargo') ? [] : [{ type: 'request_cargo' }];
    case 'draft_has_launch':
    case 'satellite_exists':
      return queued.some((o) => o.type === 'launch')
        ? []
        : [{ type: 'launch', kind: 'solar_shade', to: 'l1' }];
    default:
      return [];
  }
}

describe('every lesson can be finished against the real engine', () => {
  for (const scenario of SCENARIOS) {
    it(`lesson "${scenario.id}"`, async () => {
      const session = await LocalSession.create(loopbackTransport(wasm), scenario.config);
      const runner = new TutorialRunner(scenario, { onStep: () => undefined });
      let turns = 0;
      /** Orders queued so far this turn: they stay in the draft when a step advances, like in the UI. */
      let draft: Order[] = [];
      let selected = false;
      const snapshot = async (acknowledged = false): Promise<Snapshot> => ({
        view: await session.view(),
        draft,
        kindSelected: selected,
        acknowledged,
      });
      runner.update(await snapshot());
      while (!runner.finished) {
        const step = runner.current;
        if (!step) break;
        if (step.until.type === 'acknowledged') {
          runner.acknowledge(await snapshot());
          continue;
        }
        // Picking a building in the Build panel is an interface action; the player does it first.
        selected = true;
        draft = [...draft, ...(await ordersFor(session, step.until, draft))];
        runner.update(await snapshot());
        if (runner.current !== step) continue;
        expect(turns, `${scenario.id}: stuck on "${step.id}"`).toBeLessThan(MAX_TURNS);
        await session.endTurn(draft);
        turns++;
        draft = [];
        selected = false;
        runner.update(await snapshot());
      }
      expect(runner.finished, `${scenario.id} finished after ${turns} turns`).toBe(true);
    }, 60_000);
  }
});
