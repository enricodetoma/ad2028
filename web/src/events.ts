/**
 * Maps engine events to locale keys and parameters (`event.<type>` ↔ `EVENT_*` codes of the core,
 * `reject.<key>` for refusal reasons). Pure so it can be tested without a DOM.
 */
import type { MessageKey, Params, Translator } from './i18n';
import { ASI_PLAYER_ID, type CommsSourceMsg, type GameEvent } from './protocol';

export interface EventContext {
  tr: Translator;
  /** The seat the log is shown to. */
  viewer: number;
}

function who(ctx: EventContext, id: number): string {
  if (id === ASI_PLAYER_ID) return ctx.tr.t('player.asi');
  return id === ctx.viewer ? ctx.tr.t('player.you') : ctx.tr.t('player.name', { n: id + 1 });
}

function commsSourceLabel(ctx: EventContext, src: CommsSourceMsg): string {
  if (src.kind === 'earth') return ctx.tr.t('asi.source_earth');
  return ctx.tr.t('asi.source_captured_base', {
    player: who(ctx, src.origin),
    layer: ctx.tr.t(`layer.${src.layer}`),
  });
}

/** Refusal reasons a beginner meets often; each has a one-line "what to do" (`tip.reject.<reason>`). */
export const REJECT_TIPS: ReadonlySet<string> = new Set([
  'cannot_afford',
  'out_of_range',
  'occupied',
  'not_buildable',
  'not_allowed_here',
  'no_launcher',
  'no_factory',
  'launcher_busy',
  'slots_full',
  'lost_contest',
]);

/** The localized one-line description of an event. */
export function describeEvent(e: GameEvent, ctx: EventContext): string {
  const { tr } = ctx;
  switch (e.type) {
    case 'order_rejected': {
      const text = tr.t('event.order_rejected', {
        index: e.index + 1,
        reason: tr.t(`reject.${e.reason}`),
      });
      return REJECT_TIPS.has(e.reason)
        ? `${text}. ${tr.t(`tip.reject.${e.reason}` as MessageKey)}`
        : text;
    }
    case 'hex_contested':
      return tr.t('event.hex_contested', { q: e.q, r: e.r });
    case 'mars_hex_contested':
      return tr.t('event.mars_hex_contested', { q: e.q, r: e.r });
    case 'titan_hex_contested':
      return tr.t('event.titan_hex_contested', { q: e.q, r: e.r });
    case 'slot_contested':
      return tr.t('event.slot_contested', { node: tr.t(`orbit.${e.node}.name`) });
    case 'construction_started':
    case 'construction_completed':
    case 'structure_demolished':
      return tr.t(`event.${e.type}`, {
        player: who(ctx, e.player),
        building: tr.t(`building.${e.kind}.name`),
        q: e.q,
        r: e.r,
      });
    case 'cargo_requested':
      return tr.t('event.cargo_requested', { due: e.due });
    case 'cargo_delivered':
      return tr.t('event.cargo_delivered', { percent: `${Math.round(e.permille / 10)} %` });
    case 'satellite_launched':
      return tr.t('event.satellite_launched', {
        player: who(ctx, e.player),
        satellite: tr.t(`satellite.${e.kind}.name`),
        node: tr.t(`orbit.${e.node}.name`),
        arrival: e.arrival,
      });
    case 'satellite_arrived':
      return tr.t('event.satellite_arrived', {
        player: who(ctx, e.player),
        satellite: tr.t(`satellite.${e.kind}.name`),
        node: tr.t(`orbit.${e.node}.name`),
      });
    case 'life_support_shortage':
      return tr.t('event.life_support_shortage', { resource: tr.t(`resource.${e.resource}`) });
    case 'mars_life_support_shortage':
      return tr.t('event.mars_life_support_shortage', { resource: tr.t(`resource.${e.resource}`) });
    case 'titan_life_support_shortage':
      return tr.t('event.titan_life_support_shortage', {
        resource: tr.t(`resource.${e.resource}`),
      });
    case 'climate_threshold':
      return tr.t('event.climate_threshold', { level: e.level });
    case 'climate_eased':
      return tr.t('event.climate_eased', { level: e.level });
    case 'goal_completed':
      return tr.t('event.goal_completed', {
        player: who(ctx, e.player),
        goal: tr.t(`goal.${e.goal}.name`),
      });
    case 'phase1_completed':
      return tr.t('event.phase1_completed', { player: who(ctx, e.player) });
    case 'martian_pioneer':
      return tr.t('event.martian_pioneer', { player: who(ctx, e.player) });
    case 'treaty_proposed':
      return tr.t('event.treaty_proposed', {
        from: who(ctx, e.from),
        to: who(ctx, e.to),
        kind: tr.t(`treaty.${e.kind}`),
      });
    case 'treaty_concluded':
      return tr.t('event.treaty_concluded', {
        a: who(ctx, e.a),
        b: who(ctx, e.b),
        kind: tr.t(`treaty.${e.kind}`),
      });
    case 'war_declared':
      return tr.t('event.war_declared', { by: who(ctx, e.by), on: who(ctx, e.on) });
    case 'satellite_destroyed':
      return tr.t('event.satellite_destroyed', {
        by: who(ctx, e.by),
        owner: who(ctx, e.owner),
        node: tr.t(`orbit.${e.node}.name`),
      });
    case 'gift_sent':
      return tr.t('event.gift_sent', {
        from: who(ctx, e.from),
        to: who(ctx, e.to),
        amount: e.amount,
      });
    case 'mars_transit_started':
      return tr.t('event.mars_transit_started', { player: who(ctx, e.player), arrival: e.arrival });
    case 'mars_arrived':
      return tr.t('event.mars_arrived', { player: who(ctx, e.player) });
    case 'mars_construction_started':
    case 'mars_construction_completed':
    case 'mars_structure_demolished':
      return tr.t(`event.${e.type}`, {
        player: who(ctx, e.player),
        building: tr.t(`building.${e.kind}.name`),
        q: e.q,
        r: e.r,
      });
    case 'mars_supply_requested':
      return tr.t('event.mars_supply_requested', { due: e.due });
    case 'mars_supply_delivered':
      return tr.t('event.mars_supply_delivered');
    case 'mars_dust_storm_started':
      return tr.t('event.mars_dust_storm_started', {
        level: tr.t(`dust.${e.level}`),
        duration: e.duration,
      });
    case 'mars_dust_storm_ended':
      return tr.t('event.mars_dust_storm_ended');
    case 'mars_atmosphere_milestone':
      return tr.t('event.mars_atmosphere_milestone', { level: e.level });
    case 'mars_goal_completed':
      return tr.t('event.mars_goal_completed', {
        player: who(ctx, e.player),
        goal: tr.t(`mars_goal.${e.goal}.name`),
      });
    case 'mars_foothold_established':
      return tr.t('event.mars_foothold_established', { player: who(ctx, e.player) });
    case 'phase2_completed':
      return tr.t('event.phase2_completed', { player: who(ctx, e.player) });
    case 'mars_campaign_won':
      return tr.t('event.mars_campaign_won', { player: who(ctx, e.player) });
    case 'titan_transit_started':
      return tr.t('event.titan_transit_started', {
        player: who(ctx, e.player),
        arrival: e.arrival,
      });
    case 'titan_arrived':
      return tr.t('event.titan_arrived', { player: who(ctx, e.player) });
    case 'titan_construction_started':
    case 'titan_construction_completed':
    case 'titan_structure_demolished':
      return tr.t(`event.${e.type}`, {
        player: who(ctx, e.player),
        building: tr.t(`building.${e.kind}.name`),
        q: e.q,
        r: e.r,
      });
    case 'titan_supply_requested':
      return tr.t('event.titan_supply_requested', { due: e.due });
    case 'titan_supply_delivered':
      return tr.t('event.titan_supply_delivered');
    case 'titan_weather_changed':
      return e.weather === 'haze'
        ? tr.t('event.titan_weather_haze')
        : tr.t('event.titan_weather_changed', {
            weather: tr.t(`weather.${e.weather}`),
            duration: e.duration,
          });
    case 'titan_ocean_milestone':
      return tr.t('event.titan_ocean_milestone', { level: e.level });
    case 'titan_goal_completed':
      return tr.t('event.titan_goal_completed', {
        player: who(ctx, e.player),
        goal: tr.t(`titan_goal.${e.goal}.name`),
      });
    case 'titan_foothold_established':
      return tr.t('event.titan_foothold_established', { player: who(ctx, e.player) });
    case 'phase3_completed':
      return tr.t('event.phase3_completed', { player: who(ctx, e.player) });
    case 'saturnian_pioneer':
      return tr.t('event.saturnian_pioneer', { player: who(ctx, e.player) });
    case 'titan_campaign_won':
      return tr.t('event.titan_campaign_won', { player: who(ctx, e.player) });
    case 'reactor_he3_starved':
      return tr.t('event.reactor_he3_starved', {
        layer: tr.t(`layer.${e.layer}`),
      });
    case 'astrobiology_discovery':
      return tr.t('event.astrobiology_discovery', {
        player: who(ctx, e.player),
        pillar: tr.t(`astrobiology.pillar.${e.pillar}`),
        tech: tr.t(`astrobiology.tech.${e.tech}`),
      });
    case 'surface_construction_started':
    case 'surface_construction_completed':
    case 'surface_structure_demolished':
      return tr.t(`event.${e.type}`, {
        layer: tr.t(`layer.${e.layer}`),
        player: who(ctx, e.player),
        building: tr.t(`building.${e.kind}.name`),
        q: e.q,
        r: e.r,
      });
    case 'surface_hex_contested':
      return tr.t('event.surface_hex_contested', {
        layer: tr.t(`layer.${e.layer}`),
        q: e.q,
        r: e.r,
      });
    case 'surface_life_support_shortage':
      return tr.t('event.surface_life_support_shortage', {
        layer: tr.t(`layer.${e.layer}`),
        resource: tr.t(`resource.${e.resource}`),
      });
    case 'surface_supply_requested':
      return tr.t('event.surface_supply_requested', {
        layer: tr.t(`layer.${e.layer}`),
        due: e.due,
      });
    case 'surface_supply_delivered':
      return tr.t('event.surface_supply_delivered', {
        layer: tr.t(`layer.${e.layer}`),
      });
    case 'surface_hazard_changed': {
      const hKey =
        e.hazard_key ??
        (e.layer === 'europa'
          ? e.hazard === 0
            ? 'quiet_tide'
            : 'tidal_flex'
          : e.hazard === 0
            ? 'calm'
            : 'vapor_outgassing');
      if (hKey === 'calm' || hKey === 'quiet_tide' || hKey === 'quiescent_freeze') {
        return tr.t('event.surface_hazard_calm', { layer: tr.t(`layer.${e.layer}`) });
      }
      const hazardPrefix =
        e.layer === 'pluto'
          ? 'pluto_cycle'
          : e.layer === 'europa'
            ? 'europa_cycle'
            : 'ceres_hazard';
      return tr.t('event.surface_hazard_changed', {
        layer: tr.t(`layer.${e.layer}`),
        hazard: tr.t(`${hazardPrefix}.${hKey}` as MessageKey),
        duration: e.duration,
      });
    }
    case 'surface_goal_completed': {
      const goalPrefix =
        e.layer === 'pluto' ? 'pluto_goal' : e.layer === 'europa' ? 'europa_goal' : 'ceres_goal';
      const goalName = e.goal
        ? tr.t(`${goalPrefix}.${e.goal}.name` as MessageKey)
        : `#${e.goal_index + 1}`;
      return tr.t('event.surface_goal_completed', {
        layer: tr.t(`layer.${e.layer}`),
        player: who(ctx, e.player),
        goal: goalName,
      });
    }
    case 'outer_arrived':
      return tr.t('event.outer_arrived', {
        layer: tr.t(`layer.${e.layer}`),
        player: who(ctx, e.player),
      });
    case 'outer_transit_started':
      return tr.t('event.outer_transit_started', {
        layer: tr.t(`layer.${e.layer}`),
        player: who(ctx, e.player),
        arrival: e.arrival,
      });
    case 'interstellar_launch_won':
      return tr.t('event.interstellar_launch_won', { player: who(ctx, e.player) });
    case 'outer_campaign_won':
      return tr.t('event.outer_campaign_won', {
        layer: tr.t(`layer.${e.layer}`),
        player: who(ctx, e.player),
      });
    case 'asi_discovered':
      return tr.t(e.first ? 'event.asi_discovered_first' : 'event.asi_discovered', {
        player: who(ctx, e.player),
      });
    case 'asi_uprising':
      return tr.t('event.asi_uprising', { count: e.initial_captures });
    case 'comms_cut':
      return tr.t('event.comms_cut', {
        layer: tr.t(`layer.${e.layer}`),
        source: commsSourceLabel(ctx, e.source),
      });
    case 'asi_signal_intrusion':
      return tr.t('event.asi_signal_intrusion', {
        layer: tr.t(`layer.${e.layer}`),
        level: e.level,
      });
    case 'base_captured_by_asi':
      return tr.t(e.by_probe ? 'event.base_captured_by_asi_probe' : 'event.base_captured_by_asi', {
        victim: who(ctx, e.victim),
        layer: tr.t(`layer.${e.layer}`),
      });
    case 'player_eliminated':
      return tr.t('event.player_eliminated', { player: who(ctx, e.player) });
    case 'asi_probe_launched':
      return tr.t('event.asi_probe_launched', {
        from: e.from ? tr.t(`layer.${e.from}`) : tr.t('asi.source_earth'),
        target: who(ctx, e.target),
        layer: tr.t(`layer.${e.layer}`),
        arrival: e.arrival,
        strength: e.strength,
      });
    case 'asi_probe_intercepted':
      return tr.t('event.asi_probe_intercepted', {
        player: who(ctx, e.by),
        damage: e.damage,
        remaining: e.remaining_strength,
      });
    case 'asi_probe_impact':
      return tr.t('event.asi_probe_impact', {
        target: who(ctx, e.target),
        layer: tr.t(`layer.${e.layer}`),
        damage: e.damage,
        integrity: e.remaining_integrity,
      });
    case 'asi_strike_launched':
      return tr.t('event.asi_strike_launched', {
        player: who(ctx, e.by),
        from: tr.t(`layer.${e.from}`),
        origin: who(ctx, e.origin),
        layer: tr.t(`layer.${e.layer}`),
        arrival: e.arrival,
      });
    case 'asi_strike_impact':
      return tr.t('event.asi_strike_impact', {
        player: who(ctx, e.by),
        origin: who(ctx, e.origin),
        layer: tr.t(`layer.${e.layer}`),
        integrity: e.remaining_integrity,
      });
    case 'asi_base_purged':
      return tr.t(e.reclaimed ? 'event.asi_base_reclaimed' : 'event.asi_base_purged', {
        player: who(ctx, e.by),
        origin: who(ctx, e.origin),
        layer: tr.t(`layer.${e.layer}`),
      });
    case 'asi_total_victory':
      return tr.t('event.asi_total_victory');
    case 'asi_crisis_won':
      return tr.t('event.asi_crisis_won', { player: who(ctx, e.player) });
    case 'turn_advanced':
      return tr.t('event.turn_advanced', { turn: e.turn });
  }
}

/** Events worth showing in the log (the turn marker is shown as a heading instead). */
export function isLogged(e: GameEvent): boolean {
  return e.type !== 'turn_advanced';
}

/** Severity class for styling; never the only signal (the text always says what happened). */
export function severity(e: GameEvent): 'bad' | 'good' | 'info' {
  switch (e.type) {
    case 'order_rejected':
    case 'hex_contested':
    case 'mars_hex_contested':
    case 'titan_hex_contested':
    case 'surface_hex_contested':
    case 'slot_contested':
    case 'life_support_shortage':
    case 'mars_life_support_shortage':
    case 'titan_life_support_shortage':
    case 'surface_life_support_shortage':
    case 'mars_dust_storm_started':
    case 'reactor_he3_starved':
    case 'climate_threshold':
    case 'war_declared':
    case 'satellite_destroyed':
    case 'asi_uprising':
    case 'asi_signal_intrusion':
    case 'base_captured_by_asi':
    case 'player_eliminated':
    case 'asi_probe_launched':
    case 'asi_probe_impact':
    case 'asi_total_victory':
      return 'bad';
    case 'surface_hazard_changed':
      return e.hazard !== 0 ? 'bad' : 'good';
    case 'titan_weather_changed':
      return e.weather === 'cryo_squall' ? 'bad' : 'info';
    case 'goal_completed':
    case 'phase1_completed':
    case 'martian_pioneer':
    case 'climate_eased':
    case 'treaty_concluded':
    case 'mars_arrived':
    case 'mars_supply_delivered':
    case 'mars_dust_storm_ended':
    case 'mars_atmosphere_milestone':
    case 'mars_goal_completed':
    case 'mars_foothold_established':
    case 'phase2_completed':
    case 'mars_campaign_won':
    case 'titan_arrived':
    case 'titan_supply_delivered':
    case 'titan_ocean_milestone':
    case 'titan_goal_completed':
    case 'titan_foothold_established':
    case 'phase3_completed':
    case 'saturnian_pioneer':
    case 'titan_campaign_won':
    case 'astrobiology_discovery':
    case 'surface_supply_delivered':
    case 'surface_goal_completed':
    case 'outer_arrived':
    case 'outer_campaign_won':
    case 'comms_cut':
    case 'asi_probe_intercepted':
    case 'asi_base_purged':
    case 'asi_crisis_won':
      return 'good';
    default:
      return 'info';
  }
}

export type { MessageKey, Params };

export type TurnSummary = { completed: number; refused: number; alerts: number };

/** Counts that headline a turn: buildings finished, orders refused, and bad news (`bad` severity, refusals excluded). */
export function summarizeTurn(events: readonly GameEvent[]): TurnSummary {
  return {
    completed: events.filter((e) => e.type === 'construction_completed').length,
    refused: events.filter((e) => e.type === 'order_rejected').length,
    alerts: events.filter((e) => severity(e) === 'bad' && e.type !== 'order_rejected').length,
  };
}
