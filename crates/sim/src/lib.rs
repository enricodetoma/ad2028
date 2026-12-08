//! Batch simulation of AI-vs-AI games.
//!
//! Games are independent and seeded from `base_seed + index`, results are collected by game index,
//! so the report is identical for any number of jobs.

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

pub use ad2028_ai::selfplay::SimMode;
use ad2028_ai::selfplay::{play_game_with_mode, GameOutcome};
use ad2028_ai::AiParams;
use ad2028_core::{
    CeresGoalId, EuropaGoalId, GameSetup, GoalId, MarsGoalId, Superpower, TitanGoalId,
};

/// AI strength mix for a batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    /// All seats easy.
    Easy,
    /// All seats normal.
    Normal,
    /// All seats hard.
    Hard,
}

impl Difficulty {
    /// Parses `easy`, `normal` or `hard`.
    pub fn parse(s: &str) -> Option<Difficulty> {
        match s {
            "easy" => Some(Difficulty::Easy),
            "normal" => Some(Difficulty::Normal),
            "hard" => Some(Difficulty::Hard),
            _ => None,
        }
    }

    /// The command-line spelling.
    pub fn key(self) -> &'static str {
        match self {
            Difficulty::Easy => "easy",
            Difficulty::Normal => "normal",
            Difficulty::Hard => "hard",
        }
    }

    fn params(self, seed: u64) -> AiParams {
        match self {
            Difficulty::Easy => AiParams::easy(seed),
            Difficulty::Normal => AiParams::normal(seed),
            Difficulty::Hard => AiParams::hard(seed),
        }
    }
}

/// What to simulate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatchConfig {
    /// Number of games.
    pub games: usize,
    /// Players per game.
    pub players: u8,
    /// Seed of game 0; game `i` uses `base_seed + i`.
    pub base_seed: u64,
    /// Lunar map radius.
    pub radius: u32,
    /// Turn limit per game.
    pub max_turns: u32,
    /// AI strength.
    pub difficulty: Difficulty,
    /// Simulation mode (`Phase1`, `Full`, `Mars`, `Grand`, `Titan`, `Ceres`, `Europa`, `Pluto`, or `AsiCrisis`).
    pub mode: SimMode,
    /// Enable the opt-in ASI discovery & uprising mechanic (also forced on in `SimMode::AsiCrisis`).
    pub asi_enabled: bool,
    /// Rotate superpowers across seats by game index (game `i`, seat `j` plays `Superpower::ALL[(i + j) % 5]`),
    /// so a seat-order effect is not mistaken for a superpower effect. Off by default: seat `j` plays `ALL[j % 5]`.
    pub rotate_superpowers: bool,
    /// Worker threads (at least 1).
    pub jobs: usize,
}

/// Per-game result; `None` when the map could not be generated for that seed.
pub type GameResult = Option<GameOutcome>;

/// Runs the batch and returns results in game-index order.
pub fn run_batch(cfg: &BatchConfig) -> Vec<GameResult> {
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, GameResult)>> = Mutex::new(Vec::with_capacity(cfg.games));
    let work = || loop {
        let i = next.fetch_add(1, Ordering::Relaxed);
        if i >= cfg.games {
            break;
        }
        let seed = cfg.base_seed.wrapping_add(i as u64);
        let mut setup = GameSetup::standard(seed, cfg.players);
        setup.radius = cfg.radius;
        if cfg.asi_enabled || cfg.mode == SimMode::AsiCrisis {
            setup.asi_enabled = true;
        }
        if cfg.rotate_superpowers {
            let n = Superpower::ALL.len();
            for (j, slot) in setup
                .superpowers
                .iter_mut()
                .take(usize::from(cfg.players))
                .enumerate()
            {
                *slot = Superpower::ALL.get((i + j) % n).copied();
            }
        }
        let outcome = play_game_with_mode(
            &setup,
            &[cfg.difficulty.params(seed)],
            cfg.max_turns,
            cfg.mode,
        )
        .ok();
        if let Ok(mut r) = results.lock() {
            r.push((i, outcome));
        }
    };
    std::thread::scope(|s| {
        for _ in 0..cfg.jobs.max(1) {
            s.spawn(work);
        }
    });
    let mut out = results.into_inner().unwrap_or_default();
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, r)| r).collect()
}

/// Turn window (inclusive) in which the first finisher of a Phase 1 game should land.
const WINNER_WINDOW: (u32, u32) = (100, 150);

/// Aggregated statistics of a batch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// Simulation mode used.
    pub mode: SimMode,
    /// Superpowers rotated across seats (adds per-superpower win shares to the metrics).
    pub rotated: bool,
    /// Games requested.
    pub games: usize,
    /// Games that ran (the rest had no valid map).
    pub played: usize,
    /// Player seats played.
    pub seats: usize,
    /// Seats that finished Phase 1 within the turn limit.
    pub finished_seats: usize,
    /// Sorted Phase 1 finish turns of the seats that finished.
    pub finish_turns: Vec<u32>,
    /// Games where at least one seat finished Phase 1.
    pub games_with_winner: usize,
    /// Sorted turn of the first Phase 1 finisher of each game.
    pub winner_turns: Vec<u32>,
    /// Per Phase 1 goal: sorted completion turns.
    pub goal_turns: [Vec<u32>; GoalId::COUNT],
    /// Per superpower: (seats, times a seat was among the Martian pioneers).
    pub pioneer_by_superpower: [(usize, usize); Superpower::ALL.len()],
    /// Per superpower: (sum of Phase 1 finish turns, seats that finished).
    pub finish_by_superpower: [(u64, usize); Superpower::ALL.len()],
    /// Seats that finished all 3 Mars goals within the turn limit.
    pub mars_finished_seats: usize,
    /// Sorted Mars campaign finish turns.
    pub mars_finish_turns: Vec<u32>,
    /// Games with at least one Mars campaign winner.
    pub mars_games_with_winner: usize,
    /// Sorted turn of the first Mars winner per game.
    pub mars_winner_turns: Vec<u32>,
    /// Sorted Mars arrival turns.
    pub mars_arrival_turns: Vec<u32>,
    /// Per Mars goal: sorted completion turns.
    pub mars_goal_turns: [Vec<u32>; MarsGoalId::COUNT],
    /// Per superpower: (seats, Mars campaign wins).
    pub mars_win_by_superpower: [(usize, usize); Superpower::ALL.len()],
    /// Per superpower: (sum of Mars finish turns, seats that finished Mars).
    pub mars_finish_by_superpower: [(u64, usize); Superpower::ALL.len()],
    /// Games won by a Martian Pioneer vs total games with a Mars winner.
    pub pioneer_mars_wins: usize,
    /// Seats that finished all 3 Titan goals within the turn limit.
    pub titan_finished_seats: usize,
    /// Sorted Titan campaign finish turns.
    pub titan_finish_turns: Vec<u32>,
    /// Games with at least one Titan campaign winner.
    pub titan_games_with_winner: usize,
    /// Sorted turn of the first Titan winner per game.
    pub titan_winner_turns: Vec<u32>,
    /// Sorted Titan arrival turns.
    pub titan_arrival_turns: Vec<u32>,
    /// Per Titan goal: sorted completion turns.
    pub titan_goal_turns: [Vec<u32>; TitanGoalId::COUNT],
    /// Per superpower: (seats, Titan campaign wins).
    pub titan_win_by_superpower: [(usize, usize); Superpower::ALL.len()],
    /// Per superpower: (sum of Titan finish turns, seats that finished Titan).
    pub titan_finish_by_superpower: [(u64, usize); Superpower::ALL.len()],
    /// Games won by a Saturnian Pioneer vs total games with a Titan winner.
    pub pioneer_titan_wins: usize,
    /// Seats that finished all 3 Ceres goals within the turn limit.
    pub ceres_finished_seats: usize,
    /// Sorted Ceres campaign finish turns.
    pub ceres_finish_turns: Vec<u32>,
    /// Games with at least one Ceres winner.
    pub ceres_games_with_winner: usize,
    /// Sorted turn of the first Ceres winner per game.
    pub ceres_winner_turns: Vec<u32>,
    /// Sorted Ceres arrival turns.
    pub ceres_arrival_turns: Vec<u32>,
    /// Per Ceres goal: sorted completion turns.
    pub ceres_goal_turns: [Vec<u32>; CeresGoalId::COUNT],
    /// Per superpower: (seats, Ceres scenario wins).
    pub ceres_win_by_superpower: [(usize, usize); Superpower::ALL.len()],
    /// Per superpower: (sum of Ceres finish turns, seats that finished Ceres).
    pub ceres_finish_by_superpower: [(u64, usize); Superpower::ALL.len()],
    /// Seats that finished all 3 Europa goals within the turn limit.
    pub europa_finished_seats: usize,
    /// Sorted Europa campaign finish turns.
    pub europa_finish_turns: Vec<u32>,
    /// Games with at least one Europa winner.
    pub europa_games_with_winner: usize,
    /// Sorted turn of the first Europa winner per game.
    pub europa_winner_turns: Vec<u32>,
    /// Sorted Europa arrival turns.
    pub europa_arrival_turns: Vec<u32>,
    /// Per Europa goal: sorted completion turns.
    pub europa_goal_turns: [Vec<u32>; EuropaGoalId::COUNT],
    /// Per superpower: (seats, Europa scenario wins).
    pub europa_win_by_superpower: [(usize, usize); Superpower::ALL.len()],
    /// Per superpower: (sum of Europa finish turns, seats that finished Europa).
    pub europa_finish_by_superpower: [(u64, usize); Superpower::ALL.len()],
    /// Mean of the anomaly peak, in whole units.
    pub anomaly_peak_mean: i64,
    /// Games whose climate reached each disaster level 0..=3.
    pub climate_level_games: [usize; 4],
    /// Total contested hexes.
    pub hex_contests: u64,
    /// Total contested orbital slots.
    pub slot_contests: u64,
    /// Total lunar life-support shortage events.
    pub shortages: u64,
    /// Total Mars life-support shortage events.
    pub mars_shortages: u64,
    /// Total Mars dust storms triggered.
    pub dust_storms: u64,
    /// Total Titan life-support shortage events.
    pub titan_shortages: u64,
    /// Total Titan cryogenic squalls triggered.
    pub titan_squalls: u64,
    /// Total Ceres life-support shortage events.
    pub ceres_shortages: u64,
    /// Total Ceres hazards triggered.
    pub ceres_hazards: u64,
    /// Total Europa life-support shortage events.
    pub europa_shortages: u64,
    /// Total Europa cycles (`TidalFlex`/`RadiationStorm`) triggered.
    pub europa_cycles: u64,
    /// Sorted interstellar departure turns, one per winning Pluto simulation.
    pub pluto_launch_turns: Vec<u32>,
    /// Games in which ASI was discovered by at least one superpower.
    pub asi_discovered_games: usize,
    /// Games in which the ASI uprising triggered.
    pub asi_uprising_games: usize,
    /// Games ending in `AsiPhase::TotalDefeat`.
    pub asi_total_defeats: usize,
    /// Games won by surviving players in `VictoryMode::AsiCrisis`.
    pub asi_crisis_wins: usize,
    /// Total bases captured by ASI across all games.
    pub asi_bases_captured: u64,
    /// Total ASI-captured bases purged or reclaimed by players.
    pub asi_bases_purged: u64,
    /// Per superpower: (seats, ASI Crisis wins, bases lost to ASI).
    pub asi_by_superpower: [(usize, usize, u64); Superpower::ALL.len()],
    /// Total physical ASI probes launched.
    pub asi_probes_launched: u64,
    /// Total player active probe interceptions executed.
    pub asi_probes_intercepted: u64,
    /// Total orders submitted.
    pub orders: u64,
    /// Total orders rejected.
    pub rejected: u64,
    /// XOR-fold of all final hashes (cheap determinism fingerprint).
    pub fingerprint: u64,
}

/// Aggregates per-game results.
pub fn summarize(cfg: &BatchConfig, results: &[GameResult]) -> Report {
    let mut r = Report {
        mode: cfg.mode,
        rotated: cfg.rotate_superpowers,
        games: cfg.games,
        played: 0,
        seats: 0,
        finished_seats: 0,
        finish_turns: Vec::new(),
        games_with_winner: 0,
        winner_turns: Vec::new(),
        goal_turns: Default::default(),
        pioneer_by_superpower: [(0, 0); Superpower::ALL.len()],
        finish_by_superpower: [(0, 0); Superpower::ALL.len()],
        mars_finished_seats: 0,
        mars_finish_turns: Vec::new(),
        mars_games_with_winner: 0,
        mars_winner_turns: Vec::new(),
        mars_arrival_turns: Vec::new(),
        mars_goal_turns: Default::default(),
        mars_win_by_superpower: [(0, 0); Superpower::ALL.len()],
        mars_finish_by_superpower: [(0, 0); Superpower::ALL.len()],
        pioneer_mars_wins: 0,
        titan_finished_seats: 0,
        titan_finish_turns: Vec::new(),
        titan_games_with_winner: 0,
        titan_winner_turns: Vec::new(),
        titan_arrival_turns: Vec::new(),
        titan_goal_turns: Default::default(),
        titan_win_by_superpower: [(0, 0); Superpower::ALL.len()],
        titan_finish_by_superpower: [(0, 0); Superpower::ALL.len()],
        pioneer_titan_wins: 0,
        ceres_finished_seats: 0,
        ceres_finish_turns: Vec::new(),
        ceres_games_with_winner: 0,
        ceres_winner_turns: Vec::new(),
        ceres_arrival_turns: Vec::new(),
        ceres_goal_turns: Default::default(),
        ceres_win_by_superpower: [(0, 0); Superpower::ALL.len()],
        ceres_finish_by_superpower: [(0, 0); Superpower::ALL.len()],
        europa_finished_seats: 0,
        europa_finish_turns: Vec::new(),
        europa_games_with_winner: 0,
        europa_winner_turns: Vec::new(),
        europa_arrival_turns: Vec::new(),
        europa_goal_turns: Default::default(),
        europa_win_by_superpower: [(0, 0); Superpower::ALL.len()],
        europa_finish_by_superpower: [(0, 0); Superpower::ALL.len()],
        anomaly_peak_mean: 0,
        climate_level_games: [0; 4],
        hex_contests: 0,
        slot_contests: 0,
        shortages: 0,
        mars_shortages: 0,
        dust_storms: 0,
        titan_shortages: 0,
        titan_squalls: 0,
        ceres_shortages: 0,
        ceres_hazards: 0,
        europa_shortages: 0,
        europa_cycles: 0,
        pluto_launch_turns: Vec::new(),
        asi_discovered_games: 0,
        asi_uprising_games: 0,
        asi_total_defeats: 0,
        asi_crisis_wins: 0,
        asi_bases_captured: 0,
        asi_bases_purged: 0,
        asi_by_superpower: [(0, 0, 0); Superpower::ALL.len()],
        asi_probes_launched: 0,
        asi_probes_intercepted: 0,
        orders: 0,
        rejected: 0,
        fingerprint: 0,
    };
    let mut peak_sum = 0i64;
    for o in results.iter().flatten() {
        r.played += 1;
        peak_sum = peak_sum.saturating_add(o.anomaly_peak);
        if o.asi_discovered {
            r.asi_discovered_games += 1;
        }
        if o.asi_uprising {
            r.asi_uprising_games += 1;
        }
        if o.asi_total_defeat {
            r.asi_total_defeats += 1;
        }
        if !o.asi_crisis_winners.is_empty() {
            r.asi_crisis_wins += 1;
        }
        r.asi_bases_captured += u64::from(o.asi_bases_captured);
        r.asi_bases_purged += u64::from(o.asi_bases_purged);
        r.asi_probes_launched += u64::from(o.asi_probes_launched);
        r.asi_probes_intercepted += u64::from(o.asi_probes_intercepted);
        if let Some(slot) = r
            .climate_level_games
            .get_mut(usize::from(o.climate_level_max))
        {
            *slot += 1;
        }
        r.hex_contests += u64::from(o.hex_contests);
        r.slot_contests += u64::from(o.slot_contests);
        r.shortages += u64::from(o.shortages);
        r.mars_shortages += u64::from(o.mars_shortages);
        r.dust_storms += u64::from(o.dust_storms);
        r.titan_shortages += u64::from(o.titan_shortages);
        r.titan_squalls += u64::from(o.titan_squalls);
        r.ceres_shortages += u64::from(o.ceres_shortages);
        r.ceres_hazards += u64::from(o.ceres_hazards);
        r.europa_shortages += u64::from(o.europa_shortages);
        r.europa_cycles += u64::from(o.europa_cycles);
        r.pluto_launch_turns.extend(o.pluto_launch_turn);
        r.fingerprint ^= o.final_hash.rotate_left((r.played % 63) as u32);
        let mut any = false;
        let mut first: Option<u32> = None;
        let mut any_mars = false;
        let mut first_mars: Option<u32> = None;
        let mut any_titan = false;
        let mut first_titan: Option<u32> = None;
        let mut any_ceres = false;
        let mut first_ceres: Option<u32> = None;
        let mut any_europa = false;
        let mut first_europa: Option<u32> = None;
        if !o.mars_winners.is_empty() && o.mars_winners.iter().any(|w| o.pioneers.contains(w)) {
            r.pioneer_mars_wins += 1;
        }
        if !o.titan_winners.is_empty()
            && o.titan_winners.iter().any(|w| o.titan_pioneers.contains(w))
        {
            r.pioneer_titan_wins += 1;
        }
        for p in &o.players {
            r.seats += 1;
            r.orders += u64::from(p.orders);
            r.rejected += u64::from(p.rejected);
            if let Some(t) = p.finished {
                r.finished_seats += 1;
                r.finish_turns.push(t);
                any = true;
                first = Some(first.map_or(t, |f| f.min(t)));
                if let Some(slot) = r
                    .finish_by_superpower
                    .get_mut(usize::from(p.superpower.code()))
                {
                    slot.0 += u64::from(t);
                    slot.1 += 1;
                }
            }
            if let Some(a) = p.mars_arrival {
                r.mars_arrival_turns.push(a);
            }
            if let Some(mt) = p.mars_finished {
                r.mars_finished_seats += 1;
                r.mars_finish_turns.push(mt);
                any_mars = true;
                first_mars = Some(first_mars.map_or(mt, |f| f.min(mt)));
                if let Some(slot) = r
                    .mars_finish_by_superpower
                    .get_mut(usize::from(p.superpower.code()))
                {
                    slot.0 += u64::from(mt);
                    slot.1 += 1;
                }
            }
            if let Some(tt) = p.titan_finished {
                r.titan_finished_seats += 1;
                r.titan_finish_turns.push(tt);
                any_titan = true;
                first_titan = Some(first_titan.map_or(tt, |f| f.min(tt)));
                if let Some(slot) = r
                    .titan_finish_by_superpower
                    .get_mut(usize::from(p.superpower.code()))
                {
                    slot.0 += u64::from(tt);
                    slot.1 += 1;
                }
            }
            if let Some(ta) = p.titan_arrival {
                r.titan_arrival_turns.push(ta);
            }
            if let Some(ct) = p.ceres_finished {
                r.ceres_finished_seats += 1;
                r.ceres_finish_turns.push(ct);
                any_ceres = true;
                first_ceres = Some(first_ceres.map_or(ct, |f| f.min(ct)));
                if let Some(slot) = r
                    .ceres_finish_by_superpower
                    .get_mut(usize::from(p.superpower.code()))
                {
                    slot.0 += u64::from(ct);
                    slot.1 += 1;
                }
            }
            if let Some(ca) = p.ceres_arrival {
                r.ceres_arrival_turns.push(ca);
            }
            if let Some(et) = p.europa_finished {
                r.europa_finished_seats += 1;
                r.europa_finish_turns.push(et);
                any_europa = true;
                first_europa = Some(first_europa.map_or(et, |f| f.min(et)));
                if let Some(slot) = r
                    .europa_finish_by_superpower
                    .get_mut(usize::from(p.superpower.code()))
                {
                    slot.0 += u64::from(et);
                    slot.1 += 1;
                }
            }
            if let Some(ea) = p.europa_arrival {
                r.europa_arrival_turns.push(ea);
            }
            for (g, t) in p.goal_turns.iter().enumerate() {
                if let (Some(t), Some(v)) = (t, r.goal_turns.get_mut(g)) {
                    v.push(*t);
                }
            }
            for (g, t) in p.mars_goal_turns.iter().enumerate() {
                if let (Some(t), Some(v)) = (t, r.mars_goal_turns.get_mut(g)) {
                    v.push(*t);
                }
            }
            for (g, t) in p.titan_goal_turns.iter().enumerate() {
                if let (Some(t), Some(v)) = (t, r.titan_goal_turns.get_mut(g)) {
                    v.push(*t);
                }
            }
            for (g, t) in p.ceres_goal_turns.iter().enumerate() {
                if let (Some(t), Some(v)) = (t, r.ceres_goal_turns.get_mut(g)) {
                    v.push(*t);
                }
            }
            for (g, t) in p.europa_goal_turns.iter().enumerate() {
                if let (Some(t), Some(v)) = (t, r.europa_goal_turns.get_mut(g)) {
                    v.push(*t);
                }
            }
            if let Some(slot) = r
                .pioneer_by_superpower
                .get_mut(usize::from(p.superpower.code()))
            {
                slot.0 += 1;
                if o.pioneers.contains(&p.id) {
                    slot.1 += 1;
                }
            }
            if let Some(slot) = r
                .mars_win_by_superpower
                .get_mut(usize::from(p.superpower.code()))
            {
                slot.0 += 1;
                if o.mars_winners.contains(&p.id) {
                    slot.1 += 1;
                }
            }
            if let Some(slot) = r
                .titan_win_by_superpower
                .get_mut(usize::from(p.superpower.code()))
            {
                slot.0 += 1;
                if o.titan_winners.contains(&p.id) {
                    slot.1 += 1;
                }
            }
            if let Some(slot) = r
                .ceres_win_by_superpower
                .get_mut(usize::from(p.superpower.code()))
            {
                slot.0 += 1;
                if o.ceres_winners.contains(&p.id) {
                    slot.1 += 1;
                }
            }
            if let Some(slot) = r
                .europa_win_by_superpower
                .get_mut(usize::from(p.superpower.code()))
            {
                slot.0 += 1;
                if o.europa_winners.contains(&p.id) {
                    slot.1 += 1;
                }
            }
            if let Some(slot) = r
                .asi_by_superpower
                .get_mut(usize::from(p.superpower.code()))
            {
                slot.0 += 1;
                if o.asi_crisis_winners.contains(&p.id) {
                    slot.1 += 1;
                }
                slot.2 += u64::from(p.asi_bases_lost);
            }
        }
        if any {
            r.games_with_winner += 1;
        }
        if let Some(f) = first {
            r.winner_turns.push(f);
        }
        if any_mars {
            r.mars_games_with_winner += 1;
        }
        if let Some(f) = first_mars {
            r.mars_winner_turns.push(f);
        }
        if any_titan {
            r.titan_games_with_winner += 1;
        }
        if let Some(f) = first_titan {
            r.titan_winner_turns.push(f);
        }
        if any_ceres {
            r.ceres_games_with_winner += 1;
        }
        if let Some(f) = first_ceres {
            r.ceres_winner_turns.push(f);
        }
        if any_europa {
            r.europa_games_with_winner += 1;
        }
        if let Some(f) = first_europa {
            r.europa_winner_turns.push(f);
        }
    }
    r.anomaly_peak_mean = peak_sum / i64::try_from(r.played.max(1)).unwrap_or(1);
    r.finish_turns.sort_unstable();
    r.winner_turns.sort_unstable();
    r.mars_finish_turns.sort_unstable();
    r.mars_winner_turns.sort_unstable();
    r.mars_arrival_turns.sort_unstable();
    r.titan_finish_turns.sort_unstable();
    r.titan_winner_turns.sort_unstable();
    r.titan_arrival_turns.sort_unstable();
    r.ceres_finish_turns.sort_unstable();
    r.ceres_winner_turns.sort_unstable();
    r.ceres_arrival_turns.sort_unstable();
    r.pluto_launch_turns.sort_unstable();
    r.europa_finish_turns.sort_unstable();
    r.europa_winner_turns.sort_unstable();
    r.europa_arrival_turns.sort_unstable();
    for v in &mut r.goal_turns {
        v.sort_unstable();
    }
    for v in &mut r.mars_goal_turns {
        v.sort_unstable();
    }
    for v in &mut r.titan_goal_turns {
        v.sort_unstable();
    }
    for v in &mut r.ceres_goal_turns {
        v.sort_unstable();
    }
    for v in &mut r.europa_goal_turns {
        v.sort_unstable();
    }
    r
}

fn percentile(sorted: &[u32], p: usize) -> Option<u32> {
    if sorted.is_empty() {
        return None;
    }
    let idx = (sorted.len() - 1) * p / 100;
    sorted.get(idx).copied()
}

fn opt(v: Option<u32>) -> String {
    v.map_or_else(|| "null".to_string(), |x| x.to_string())
}

/// Key numbers of a report, as integers, for baseline comparison.
pub type Metrics = std::collections::BTreeMap<String, i64>;

impl Report {
    /// The numbers the nightly balance check watches.
    pub fn metrics(&self) -> Metrics {
        let mut m = Metrics::new();
        let permille =
            |a: usize, b: usize| i64::try_from((a * 1000).checked_div(b).unwrap_or(0)).unwrap_or(0);
        let mut put = |k: &str, v: i64| {
            m.insert(k.to_string(), v);
        };
        if matches!(self.mode, SimMode::Phase1 | SimMode::Full | SimMode::Grand) {
            put(
                "finished_seats_permille",
                permille(self.finished_seats, self.seats),
            );
            put(
                "games_with_winner_permille",
                permille(self.games_with_winner, self.played),
            );
            put(
                "finish_p50",
                percentile(&self.finish_turns, 50).map_or(-1, i64::from),
            );
            put(
                "finish_p90",
                percentile(&self.finish_turns, 90).map_or(-1, i64::from),
            );
            for (g, v) in GoalId::ALL.iter().zip(&self.goal_turns) {
                put(
                    &format!("goal{}_p50", g.code()),
                    percentile(v, 50).map_or(-1, i64::from),
                );
            }
            put("anomaly_peak_mean", self.anomaly_peak_mean);
            put(
                "shortages",
                i64::try_from(self.shortages).unwrap_or(i64::MAX),
            );
            put(
                "rejected_permille",
                permille(
                    usize::try_from(self.rejected).unwrap_or(0),
                    usize::try_from(self.orders).unwrap_or(0),
                ),
            );
            for (sp, (sum, n)) in Superpower::ALL.iter().zip(&self.finish_by_superpower) {
                put(
                    &format!("superpower{}_finish_mean", sp.code()),
                    i64::try_from(sum.checked_div(*n as u64).unwrap_or(0)).unwrap_or(0),
                );
            }
        }
        if matches!(self.mode, SimMode::Full | SimMode::Mars | SimMode::Grand) {
            put(
                "mars_finished_seats_permille",
                permille(self.mars_finished_seats, self.seats),
            );
            put(
                "mars_games_with_winner_permille",
                permille(self.mars_games_with_winner, self.played),
            );
            put(
                "mars_finish_p50",
                percentile(&self.mars_finish_turns, 50).map_or(-1, i64::from),
            );
            put(
                "mars_finish_p90",
                percentile(&self.mars_finish_turns, 90).map_or(-1, i64::from),
            );
            for (g, v) in MarsGoalId::ALL.iter().zip(&self.mars_goal_turns) {
                put(
                    &format!("mars_goal{}_p50", g.code()),
                    percentile(v, 50).map_or(-1, i64::from),
                );
            }
            put(
                "mars_shortages",
                i64::try_from(self.mars_shortages).unwrap_or(i64::MAX),
            );
            put(
                "dust_storms",
                i64::try_from(self.dust_storms).unwrap_or(i64::MAX),
            );
            put(
                "rejected_permille",
                permille(
                    usize::try_from(self.rejected).unwrap_or(0),
                    usize::try_from(self.orders).unwrap_or(0),
                ),
            );
            for (sp, (sum, n)) in Superpower::ALL.iter().zip(&self.mars_finish_by_superpower) {
                put(
                    &format!("superpower{}_mars_finish_mean", sp.code()),
                    i64::try_from(sum.checked_div(*n as u64).unwrap_or(0)).unwrap_or(0),
                );
            }
        }
        if matches!(self.mode, SimMode::Grand | SimMode::Titan) {
            put(
                "titan_finished_seats_permille",
                permille(self.titan_finished_seats, self.seats),
            );
            put(
                "titan_games_with_winner_permille",
                permille(self.titan_games_with_winner, self.played),
            );
            put(
                "titan_finish_p50",
                percentile(&self.titan_finish_turns, 50).map_or(-1, i64::from),
            );
            put(
                "titan_finish_p90",
                percentile(&self.titan_finish_turns, 90).map_or(-1, i64::from),
            );
            for (g, v) in TitanGoalId::ALL.iter().zip(&self.titan_goal_turns) {
                put(
                    &format!("titan_goal{}_p50", g.code()),
                    percentile(v, 50).map_or(-1, i64::from),
                );
            }
            put(
                "titan_shortages",
                i64::try_from(self.titan_shortages).unwrap_or(i64::MAX),
            );
            put(
                "titan_squalls",
                i64::try_from(self.titan_squalls).unwrap_or(i64::MAX),
            );
            put(
                "rejected_permille",
                permille(
                    usize::try_from(self.rejected).unwrap_or(0),
                    usize::try_from(self.orders).unwrap_or(0),
                ),
            );
            for (sp, (sum, n)) in Superpower::ALL.iter().zip(&self.titan_finish_by_superpower) {
                put(
                    &format!("superpower{}_titan_finish_mean", sp.code()),
                    i64::try_from(sum.checked_div(*n as u64).unwrap_or(0)).unwrap_or(0),
                );
            }
        }
        if self.mode == SimMode::Ceres {
            put(
                "ceres_finished_seats_permille",
                permille(self.ceres_finished_seats, self.seats),
            );
            put(
                "ceres_games_with_winner_permille",
                permille(self.ceres_games_with_winner, self.played),
            );
            put(
                "ceres_finish_p50",
                percentile(&self.ceres_finish_turns, 50).map_or(-1, i64::from),
            );
            put(
                "ceres_finish_p90",
                percentile(&self.ceres_finish_turns, 90).map_or(-1, i64::from),
            );
            for (g, v) in CeresGoalId::ALL.iter().zip(&self.ceres_goal_turns) {
                put(
                    &format!("ceres_goal{}_p50", g.code()),
                    percentile(v, 50).map_or(-1, i64::from),
                );
            }
            put(
                "ceres_shortages",
                i64::try_from(self.ceres_shortages).unwrap_or(i64::MAX),
            );
            put(
                "ceres_hazards",
                i64::try_from(self.ceres_hazards).unwrap_or(i64::MAX),
            );
            put(
                "rejected_permille",
                permille(
                    usize::try_from(self.rejected).unwrap_or(0),
                    usize::try_from(self.orders).unwrap_or(0),
                ),
            );
            for (sp, (sum, n)) in Superpower::ALL.iter().zip(&self.ceres_finish_by_superpower) {
                put(
                    &format!("superpower{}_ceres_finish_mean", sp.code()),
                    i64::try_from(sum.checked_div(*n as u64).unwrap_or(0)).unwrap_or(0),
                );
            }
        }
        if self.mode == SimMode::Pluto {
            put("pluto_launches", self.pluto_launch_turns.len() as i64);
            put(
                "pluto_launch_p50",
                percentile(&self.pluto_launch_turns, 50).map_or(-1, i64::from),
            );
        }
        if self.mode == SimMode::Europa {
            put(
                "europa_finished_seats_permille",
                permille(self.europa_finished_seats, self.seats),
            );
            put(
                "europa_games_with_winner_permille",
                permille(self.europa_games_with_winner, self.played),
            );
            put(
                "europa_finish_p50",
                percentile(&self.europa_finish_turns, 50).map_or(-1, i64::from),
            );
            put(
                "europa_finish_p90",
                percentile(&self.europa_finish_turns, 90).map_or(-1, i64::from),
            );
            for (g, v) in EuropaGoalId::ALL.iter().zip(&self.europa_goal_turns) {
                put(
                    &format!("europa_goal{}_p50", g.code()),
                    percentile(v, 50).map_or(-1, i64::from),
                );
            }
            put(
                "europa_shortages",
                i64::try_from(self.europa_shortages).unwrap_or(i64::MAX),
            );
            put(
                "europa_cycles",
                i64::try_from(self.europa_cycles).unwrap_or(i64::MAX),
            );
            put(
                "rejected_permille",
                permille(
                    usize::try_from(self.rejected).unwrap_or(0),
                    usize::try_from(self.orders).unwrap_or(0),
                ),
            );
            for (sp, (sum, n)) in Superpower::ALL
                .iter()
                .zip(&self.europa_finish_by_superpower)
            {
                put(
                    &format!("superpower{}_europa_finish_mean", sp.code()),
                    i64::try_from(sum.checked_div(*n as u64).unwrap_or(0)).unwrap_or(0),
                );
            }
        }
        if self.mode == SimMode::AsiCrisis {
            put(
                "asi_discovered_permille",
                permille(self.asi_discovered_games, self.played),
            );
            put(
                "asi_uprising_permille",
                permille(self.asi_uprising_games, self.played),
            );
            put(
                "asi_total_defeats_permille",
                permille(self.asi_total_defeats, self.played),
            );
            put(
                "asi_crisis_wins_permille",
                permille(self.asi_crisis_wins, self.played),
            );
            put(
                "asi_bases_captured",
                i64::try_from(self.asi_bases_captured).unwrap_or(i64::MAX),
            );
            put(
                "asi_bases_purged",
                i64::try_from(self.asi_bases_purged).unwrap_or(i64::MAX),
            );
            put(
                "asi_probes_launched",
                i64::try_from(self.asi_probes_launched).unwrap_or(i64::MAX),
            );
            put(
                "asi_probes_intercepted",
                i64::try_from(self.asi_probes_intercepted).unwrap_or(i64::MAX),
            );
            put(
                "rejected_permille",
                permille(
                    usize::try_from(self.rejected).unwrap_or(0),
                    usize::try_from(self.orders).unwrap_or(0),
                ),
            );
        }
        if self.rotated {
            // With rotated seats every superpower sits the same number of times, so these win
            // shares are the per-superpower balance signal (ties count for every tied seat).
            let wins: Vec<(usize, usize)> = match self.mode {
                SimMode::Phase1 => self.pioneer_by_superpower.to_vec(),
                SimMode::Full | SimMode::Mars => self.mars_win_by_superpower.to_vec(),
                SimMode::Grand | SimMode::Titan => self.titan_win_by_superpower.to_vec(),
                SimMode::Ceres => self.ceres_win_by_superpower.to_vec(),
                SimMode::Europa => self.europa_win_by_superpower.to_vec(),
                SimMode::AsiCrisis => self
                    .asi_by_superpower
                    .iter()
                    .map(|&(s, w, _)| (s, w))
                    .collect(),
                SimMode::Pluto => Vec::new(),
            };
            for (sp, (seats, won)) in Superpower::ALL.iter().zip(wins) {
                put(
                    &format!("superpower{}_win_permille", sp.code()),
                    permille(won, seats),
                );
            }
        }
        m
    }

    /// Machine-readable JSON (integers only).
    pub fn to_json(&self) -> String {
        let goals: Vec<String> = self
            .goal_turns
            .iter()
            .map(|v| {
                format!(
                    "{{\"completed\":{},\"p50\":{},\"p90\":{}}}",
                    v.len(),
                    opt(percentile(v, 50)),
                    opt(percentile(v, 90))
                )
            })
            .collect();
        let mars_goals: Vec<String> = self
            .mars_goal_turns
            .iter()
            .map(|v| {
                format!(
                    "{{\"completed\":{},\"p50\":{},\"p90\":{}}}",
                    v.len(),
                    opt(percentile(v, 50)),
                    opt(percentile(v, 90))
                )
            })
            .collect();
        let titan_goals: Vec<String> = self
            .titan_goal_turns
            .iter()
            .map(|v| {
                format!(
                    "{{\"completed\":{},\"p50\":{},\"p90\":{}}}",
                    v.len(),
                    opt(percentile(v, 50)),
                    opt(percentile(v, 90))
                )
            })
            .collect();
        let ceres_goals: Vec<String> = self
            .ceres_goal_turns
            .iter()
            .map(|v| {
                format!(
                    "{{\"completed\":{},\"p50\":{},\"p90\":{}}}",
                    v.len(),
                    opt(percentile(v, 50)),
                    opt(percentile(v, 90))
                )
            })
            .collect();
        let europa_goals: Vec<String> = self
            .europa_goal_turns
            .iter()
            .map(|v| {
                format!(
                    "{{\"completed\":{},\"p50\":{},\"p90\":{}}}",
                    v.len(),
                    opt(percentile(v, 50)),
                    opt(percentile(v, 90))
                )
            })
            .collect();
        let sp: Vec<String> = Superpower::ALL
            .iter()
            .zip(self.pioneer_by_superpower.iter())
            .zip(self.mars_win_by_superpower.iter())
            .zip(self.titan_win_by_superpower.iter())
            .zip(self.ceres_win_by_superpower.iter())
            .zip(self.europa_win_by_superpower.iter())
            .zip(self.asi_by_superpower.iter())
            .map(|((((((s, (seats, wins)), (_, mwins)), (_, twins)), (_, cwins)), (_, ewins)), (_, awins, alost))| {
                // Sum and count of finish turns per layer, so callers can compute exact means.
                let i = usize::from(s.code());
                let fin = |a: &[(u64, usize)]| {
                    let (sum, n) = a.get(i).copied().unwrap_or((0, 0));
                    format!("[{sum},{n}]")
                };
                format!(
                    "{{\"superpower\":{},\"seats\":{seats},\"pioneer\":{wins},\"mars_win\":{mwins},\"titan_win\":{twins},\"ceres_win\":{cwins},\"europa_win\":{ewins},\"asi_win\":{awins},\"asi_bases_lost\":{alost},\"finish\":{},\"mars_finish\":{},\"titan_finish\":{},\"ceres_finish\":{},\"europa_finish\":{}}}",
                    s.code(),
                    fin(&self.finish_by_superpower),
                    fin(&self.mars_finish_by_superpower),
                    fin(&self.titan_finish_by_superpower),
                    fin(&self.ceres_finish_by_superpower),
                    fin(&self.europa_finish_by_superpower),
                )
            })
            .collect();
        format!(
            "{{\"mode\":\"{}\",\"games\":{},\"played\":{},\"seats\":{},\"finished_seats\":{},\"games_with_winner\":{},\
\"finish\":{{\"min\":{},\"p50\":{},\"p90\":{},\"max\":{}}},\"mars_finished_seats\":{},\"mars_games_with_winner\":{},\
\"mars_finish\":{{\"min\":{},\"p50\":{},\"p90\":{},\"max\":{}}},\"titan_finished_seats\":{},\"titan_games_with_winner\":{},\
\"titan_finish\":{{\"min\":{},\"p50\":{},\"p90\":{},\"max\":{}}},\"ceres_finished_seats\":{},\"ceres_games_with_winner\":{},\
\"ceres_finish\":{{\"min\":{},\"p50\":{},\"p90\":{},\"max\":{}}},\"europa_finished_seats\":{},\"europa_games_with_winner\":{},\
\"europa_finish\":{{\"min\":{},\"p50\":{},\"p90\":{},\"max\":{}}},\"goals\":[{}],\"mars_goals\":[{}],\"titan_goals\":[{}],\"ceres_goals\":[{}],\"europa_goals\":[{}],\"superpowers\":[{}],\
\"anomaly_peak_mean\":{},\"climate_level_games\":{:?},\"hex_contests\":{},\"slot_contests\":{},\
\"shortages\":{},\"mars_shortages\":{},\"dust_storms\":{},\"titan_shortages\":{},\"titan_squalls\":{},\"ceres_shortages\":{},\"ceres_hazards\":{},\"europa_shortages\":{},\"europa_cycles\":{},\"asi_discovered_games\":{},\"asi_uprising_games\":{},\"asi_total_defeats\":{},\"asi_crisis_wins\":{},\"asi_bases_captured\":{},\"asi_bases_purged\":{},\"asi_probes_launched\":{},\"asi_probes_intercepted\":{},\"orders\":{},\"rejected\":{},\"pluto_launch_turns\":{:?},\"fingerprint\":{}}}",
            self.mode.key(),
            self.games,
            self.played,
            self.seats,
            self.finished_seats,
            self.games_with_winner,
            opt(self.finish_turns.first().copied()),
            opt(percentile(&self.finish_turns, 50)),
            opt(percentile(&self.finish_turns, 90)),
            opt(self.finish_turns.last().copied()),
            self.mars_finished_seats,
            self.mars_games_with_winner,
            opt(self.mars_finish_turns.first().copied()),
            opt(percentile(&self.mars_finish_turns, 50)),
            opt(percentile(&self.mars_finish_turns, 90)),
            opt(self.mars_finish_turns.last().copied()),
            self.titan_finished_seats,
            self.titan_games_with_winner,
            opt(self.titan_finish_turns.first().copied()),
            opt(percentile(&self.titan_finish_turns, 50)),
            opt(percentile(&self.titan_finish_turns, 90)),
            opt(self.titan_finish_turns.last().copied()),
            self.ceres_finished_seats,
            self.ceres_games_with_winner,
            opt(self.ceres_finish_turns.first().copied()),
            opt(percentile(&self.ceres_finish_turns, 50)),
            opt(percentile(&self.ceres_finish_turns, 90)),
            opt(self.ceres_finish_turns.last().copied()),
            self.europa_finished_seats,
            self.europa_games_with_winner,
            opt(self.europa_finish_turns.first().copied()),
            opt(percentile(&self.europa_finish_turns, 50)),
            opt(percentile(&self.europa_finish_turns, 90)),
            opt(self.europa_finish_turns.last().copied()),
            goals.join(","),
            mars_goals.join(","),
            titan_goals.join(","),
            ceres_goals.join(","),
            europa_goals.join(","),
            sp.join(","),
            self.anomaly_peak_mean,
            self.climate_level_games,
            self.hex_contests,
            self.slot_contests,
            self.shortages,
            self.mars_shortages,
            self.dust_storms,
            self.titan_shortages,
            self.titan_squalls,
            self.ceres_shortages,
            self.ceres_hazards,
            self.europa_shortages,
            self.europa_cycles,
            self.asi_discovered_games,
            self.asi_uprising_games,
            self.asi_total_defeats,
            self.asi_crisis_wins,
            self.asi_bases_captured,
            self.asi_bases_purged,
            self.asi_probes_launched,
            self.asi_probes_intercepted,
            self.orders,
            self.rejected,
            self.pluto_launch_turns,
            self.fingerprint
        )
    }

    /// One CSV row per metric: `metric,value`.
    pub fn to_csv(&self) -> String {
        let mut s = String::from("metric,value\n");
        let mut row = |k: &str, v: String| {
            s.push_str(k);
            s.push(',');
            s.push_str(&v);
            s.push('\n');
        };
        row("mode", self.mode.key().to_string());
        row("games", self.games.to_string());
        row("played", self.played.to_string());
        row("seats", self.seats.to_string());
        row("finished_seats", self.finished_seats.to_string());
        row("games_with_winner", self.games_with_winner.to_string());
        for (name, p) in [("min", 0), ("p50", 50), ("p90", 90), ("max", 100)] {
            row(
                &format!("finish_{name}"),
                opt(percentile(&self.finish_turns, p)),
            );
        }
        row("mars_finished_seats", self.mars_finished_seats.to_string());
        row(
            "mars_games_with_winner",
            self.mars_games_with_winner.to_string(),
        );
        for (name, p) in [("min", 0), ("p50", 50), ("p90", 90), ("max", 100)] {
            row(
                &format!("mars_finish_{name}"),
                opt(percentile(&self.mars_finish_turns, p)),
            );
        }
        row(
            "titan_finished_seats",
            self.titan_finished_seats.to_string(),
        );
        row(
            "titan_games_with_winner",
            self.titan_games_with_winner.to_string(),
        );
        for (name, p) in [("min", 0), ("p50", 50), ("p90", 90), ("max", 100)] {
            row(
                &format!("titan_finish_{name}"),
                opt(percentile(&self.titan_finish_turns, p)),
            );
        }
        row(
            "ceres_finished_seats",
            self.ceres_finished_seats.to_string(),
        );
        row(
            "ceres_games_with_winner",
            self.ceres_games_with_winner.to_string(),
        );
        for (name, p) in [("min", 0), ("p50", 50), ("p90", 90), ("max", 100)] {
            row(
                &format!("ceres_finish_{name}"),
                opt(percentile(&self.ceres_finish_turns, p)),
            );
        }
        row(
            "europa_finished_seats",
            self.europa_finished_seats.to_string(),
        );
        row(
            "europa_games_with_winner",
            self.europa_games_with_winner.to_string(),
        );
        for (name, p) in [("min", 0), ("p50", 50), ("p90", 90), ("max", 100)] {
            row(
                &format!("europa_finish_{name}"),
                opt(percentile(&self.europa_finish_turns, p)),
            );
        }
        for (g, v) in GoalId::ALL.iter().zip(&self.goal_turns) {
            row(&format!("goal{}_p50", g.code()), opt(percentile(v, 50)));
        }
        for (g, v) in MarsGoalId::ALL.iter().zip(&self.mars_goal_turns) {
            row(
                &format!("mars_goal{}_p50", g.code()),
                opt(percentile(v, 50)),
            );
        }
        for (g, v) in TitanGoalId::ALL.iter().zip(&self.titan_goal_turns) {
            row(
                &format!("titan_goal{}_p50", g.code()),
                opt(percentile(v, 50)),
            );
        }
        for (g, v) in CeresGoalId::ALL.iter().zip(&self.ceres_goal_turns) {
            row(
                &format!("ceres_goal{}_p50", g.code()),
                opt(percentile(v, 50)),
            );
        }
        for (g, v) in EuropaGoalId::ALL.iter().zip(&self.europa_goal_turns) {
            row(
                &format!("europa_goal{}_p50", g.code()),
                opt(percentile(v, 50)),
            );
        }
        for (sp, (seats, wins)) in Superpower::ALL.iter().zip(&self.pioneer_by_superpower) {
            row(
                &format!("superpower{}_pioneer_per_seat_permille", sp.code()),
                if *seats == 0 {
                    "null".into()
                } else {
                    (wins * 1000 / seats).to_string()
                },
            );
        }
        for (sp, (seats, wins)) in Superpower::ALL.iter().zip(&self.mars_win_by_superpower) {
            row(
                &format!("superpower{}_mars_win_per_seat_permille", sp.code()),
                if *seats == 0 {
                    "null".into()
                } else {
                    (wins * 1000 / seats).to_string()
                },
            );
        }
        row("anomaly_peak_mean", self.anomaly_peak_mean.to_string());
        row("hex_contests", self.hex_contests.to_string());
        row("slot_contests", self.slot_contests.to_string());
        row("shortages", self.shortages.to_string());
        row("mars_shortages", self.mars_shortages.to_string());
        row("dust_storms", self.dust_storms.to_string());
        row("titan_shortages", self.titan_shortages.to_string());
        row("titan_squalls", self.titan_squalls.to_string());
        row("ceres_shortages", self.ceres_shortages.to_string());
        row("ceres_hazards", self.ceres_hazards.to_string());
        row("europa_shortages", self.europa_shortages.to_string());
        row("europa_cycles", self.europa_cycles.to_string());
        row("pluto_launches", self.pluto_launch_turns.len().to_string());
        row(
            "pluto_launch_p50",
            opt(percentile(&self.pluto_launch_turns, 50)),
        );
        row(
            "asi_discovered_games",
            self.asi_discovered_games.to_string(),
        );
        row("asi_uprising_games", self.asi_uprising_games.to_string());
        row("asi_total_defeats", self.asi_total_defeats.to_string());
        row("asi_crisis_wins", self.asi_crisis_wins.to_string());
        row("asi_bases_captured", self.asi_bases_captured.to_string());
        row("asi_bases_purged", self.asi_bases_purged.to_string());
        row("asi_probes_launched", self.asi_probes_launched.to_string());
        row(
            "asi_probes_intercepted",
            self.asi_probes_intercepted.to_string(),
        );
        row("orders", self.orders.to_string());
        row("rejected", self.rejected.to_string());
        row("fingerprint", self.fingerprint.to_string());
        s
    }

    /// Human-readable summary.
    pub fn to_text(&self) -> String {
        let pct = |a: usize, b: usize| (a * 100).checked_div(b).unwrap_or(0);
        let mut s = format!(
            "mode {}, games {} (played {}), seats {}\n",
            self.mode.key(),
            self.games,
            self.played,
            self.seats,
        );
        if matches!(self.mode, SimMode::Phase1 | SimMode::Full | SimMode::Grand) {
            s.push_str(&format!(
                "Phase 1 finished: {} seats ({}%), games with a winner {} ({}%)\n",
                self.finished_seats,
                pct(self.finished_seats, self.seats),
                self.games_with_winner,
                pct(self.games_with_winner, self.played)
            ));
            s.push_str(&format!(
                "finish turn: min {} p50 {} p90 {} max {}\n",
                opt(self.finish_turns.first().copied()),
                opt(percentile(&self.finish_turns, 50)),
                opt(percentile(&self.finish_turns, 90)),
                opt(self.finish_turns.last().copied())
            ));
            let in_window = self
                .winner_turns
                .iter()
                .filter(|t| (WINNER_WINDOW.0..=WINNER_WINDOW.1).contains(*t))
                .count();
            s.push_str(&format!(
                "first finisher: p50 {} p90 {}, {}% of games between turn {} and {}\n",
                opt(percentile(&self.winner_turns, 50)),
                opt(percentile(&self.winner_turns, 90)),
                pct(in_window, self.winner_turns.len()),
                WINNER_WINDOW.0,
                WINNER_WINDOW.1
            ));
            for (g, v) in GoalId::ALL.iter().zip(&self.goal_turns) {
                s.push_str(&format!(
                    "goal {} completed {} p50 {} p90 {}\n",
                    g.code(),
                    v.len(),
                    opt(percentile(v, 50)),
                    opt(percentile(v, 90))
                ));
            }
            for (sp, (seats, wins)) in Superpower::ALL.iter().zip(&self.pioneer_by_superpower) {
                let (sum, n) = self
                    .finish_by_superpower
                    .get(usize::from(sp.code()))
                    .copied()
                    .unwrap_or((0, 0));
                s.push_str(&format!(
                    "superpower {}: seats {seats}, pioneers {wins} ({}%), mean finish turn {}\n",
                    sp.code(),
                    pct(*wins, *seats),
                    sum.checked_div(n as u64)
                        .map_or_else(|| "-".to_string(), |m| m.to_string())
                ));
            }
        }
        if matches!(self.mode, SimMode::Full | SimMode::Mars | SimMode::Grand) {
            s.push_str(&format!(
                "Mars finished: {} seats ({}%), games with a Mars winner {} ({}%), pioneer Mars wins {} ({}%)\n",
                self.mars_finished_seats,
                pct(self.mars_finished_seats, self.seats),
                self.mars_games_with_winner,
                pct(self.mars_games_with_winner, self.played),
                self.pioneer_mars_wins,
                pct(self.pioneer_mars_wins, self.mars_games_with_winner),
            ));
            s.push_str(&format!(
                "Mars winner turn: min {} p50 {} p90 {} | all Mars finish: p50 {} p90 {}\n",
                opt(self.mars_winner_turns.first().copied()),
                opt(percentile(&self.mars_winner_turns, 50)),
                opt(percentile(&self.mars_winner_turns, 90)),
                opt(percentile(&self.mars_finish_turns, 50)),
                opt(percentile(&self.mars_finish_turns, 90)),
            ));
            if self.mode == SimMode::Full {
                s.push_str(&format!(
                    "Mars arrival turn: min {} p50 {} p90 {}\n",
                    opt(self.mars_arrival_turns.first().copied()),
                    opt(percentile(&self.mars_arrival_turns, 50)),
                    opt(percentile(&self.mars_arrival_turns, 90)),
                ));
            }
            for (g, v) in MarsGoalId::ALL.iter().zip(&self.mars_goal_turns) {
                s.push_str(&format!(
                    "Mars goal {} ({}) completed {} p50 {} p90 {}\n",
                    g.code(),
                    g.key(),
                    v.len(),
                    opt(percentile(v, 50)),
                    opt(percentile(v, 90))
                ));
            }
            for (sp, (seats, wins)) in Superpower::ALL.iter().zip(&self.mars_win_by_superpower) {
                let (sum, n) = self
                    .mars_finish_by_superpower
                    .get(usize::from(sp.code()))
                    .copied()
                    .unwrap_or((0, 0));
                s.push_str(&format!(
                    "Mars superpower {} ({}): seats {seats}, wins {wins} ({}%), mean Mars finish {}\n",
                    sp.code(),
                    sp.key(),
                    pct(*wins, *seats),
                    sum.checked_div(n as u64)
                        .map_or_else(|| "-".to_string(), |m| m.to_string())
                ));
            }
        }
        if matches!(self.mode, SimMode::Grand | SimMode::Titan) {
            s.push_str(&format!(
                "Titan finished: {} seats ({}%), games with a Titan winner {} ({}%), pioneer Titan wins {} ({}%)\n",
                self.titan_finished_seats,
                pct(self.titan_finished_seats, self.seats),
                self.titan_games_with_winner,
                pct(self.titan_games_with_winner, self.played),
                self.pioneer_titan_wins,
                pct(self.pioneer_titan_wins, self.titan_games_with_winner),
            ));
            s.push_str(&format!(
                "Titan winner turn: min {} p50 {} p90 {} | all Titan finish: p50 {} p90 {}\n",
                opt(self.titan_winner_turns.first().copied()),
                opt(percentile(&self.titan_winner_turns, 50)),
                opt(percentile(&self.titan_winner_turns, 90)),
                opt(percentile(&self.titan_finish_turns, 50)),
                opt(percentile(&self.titan_finish_turns, 90)),
            ));
            if self.mode == SimMode::Grand {
                s.push_str(&format!(
                    "Titan arrival turn: min {} p50 {} p90 {}\n",
                    opt(self.titan_arrival_turns.first().copied()),
                    opt(percentile(&self.titan_arrival_turns, 50)),
                    opt(percentile(&self.titan_arrival_turns, 90)),
                ));
            }
            for (g, v) in TitanGoalId::ALL.iter().zip(&self.titan_goal_turns) {
                s.push_str(&format!(
                    "Titan goal {} ({}) completed {} p50 {} p90 {}\n",
                    g.code(),
                    g.key(),
                    v.len(),
                    opt(percentile(v, 50)),
                    opt(percentile(v, 90))
                ));
            }
            for (sp, (seats, wins)) in Superpower::ALL.iter().zip(&self.titan_win_by_superpower) {
                let (sum, n) = self
                    .titan_finish_by_superpower
                    .get(usize::from(sp.code()))
                    .copied()
                    .unwrap_or((0, 0));
                s.push_str(&format!(
                    "Titan superpower {} ({}): seats {seats}, wins {wins} ({}%), mean Titan finish {}\n",
                    sp.code(),
                    sp.key(),
                    pct(*wins, *seats),
                    sum.checked_div(n as u64)
                        .map_or_else(|| "-".to_string(), |m| m.to_string())
                ));
            }
        }
        if self.mode == SimMode::Ceres {
            s.push_str(&format!(
                "Ceres finished: {} seats ({}%), games with a Ceres winner {} ({}%)\n",
                self.ceres_finished_seats,
                pct(self.ceres_finished_seats, self.seats),
                self.ceres_games_with_winner,
                pct(self.ceres_games_with_winner, self.played),
            ));
            s.push_str(&format!(
                "Ceres winner turn: min {} p50 {} p90 {} | all Ceres finish: p50 {} p90 {}\n",
                opt(self.ceres_winner_turns.first().copied()),
                opt(percentile(&self.ceres_winner_turns, 50)),
                opt(percentile(&self.ceres_winner_turns, 90)),
                opt(percentile(&self.ceres_finish_turns, 50)),
                opt(percentile(&self.ceres_finish_turns, 90)),
            ));
            for (g, v) in CeresGoalId::ALL.iter().zip(&self.ceres_goal_turns) {
                s.push_str(&format!(
                    "Ceres goal {} ({}) completed {} p50 {} p90 {}\n",
                    g.code(),
                    g.key(),
                    v.len(),
                    opt(percentile(v, 50)),
                    opt(percentile(v, 90))
                ));
            }
            for (sp, (seats, wins)) in Superpower::ALL.iter().zip(&self.ceres_win_by_superpower) {
                let (sum, n) = self
                    .ceres_finish_by_superpower
                    .get(usize::from(sp.code()))
                    .copied()
                    .unwrap_or((0, 0));
                s.push_str(&format!(
                    "Ceres superpower {} ({}): seats {seats}, wins {wins} ({}%), mean Ceres finish {}\n",
                    sp.code(),
                    sp.key(),
                    pct(*wins, *seats),
                    sum.checked_div(n as u64)
                        .map_or_else(|| "-".to_string(), |m| m.to_string())
                ));
            }
        }
        if self.mode == SimMode::Pluto {
            s.push_str(&format!(
                "Pluto departures: {}/{} games, median turn {}\n",
                self.pluto_launch_turns.len(),
                self.played,
                opt(percentile(&self.pluto_launch_turns, 50))
            ));
        }
        if self.mode == SimMode::Europa {
            s.push_str(&format!(
                "Europa finished: {} seats ({}%), games with a Europa winner {} ({}%)\n",
                self.europa_finished_seats,
                pct(self.europa_finished_seats, self.seats),
                self.europa_games_with_winner,
                pct(self.europa_games_with_winner, self.played),
            ));
            s.push_str(&format!(
                "Europa winner turn: min {} p50 {} p90 {} | all Europa finish: p50 {} p90 {}\n",
                opt(self.europa_winner_turns.first().copied()),
                opt(percentile(&self.europa_winner_turns, 50)),
                opt(percentile(&self.europa_winner_turns, 90)),
                opt(percentile(&self.europa_finish_turns, 50)),
                opt(percentile(&self.europa_finish_turns, 90)),
            ));
            for (g, v) in EuropaGoalId::ALL.iter().zip(&self.europa_goal_turns) {
                s.push_str(&format!(
                    "Europa goal {} ({}) completed {} p50 {} p90 {}\n",
                    g.code(),
                    g.key(),
                    v.len(),
                    opt(percentile(v, 50)),
                    opt(percentile(v, 90))
                ));
            }
            for (sp, (seats, wins)) in Superpower::ALL.iter().zip(&self.europa_win_by_superpower) {
                let (sum, n) = self
                    .europa_finish_by_superpower
                    .get(usize::from(sp.code()))
                    .copied()
                    .unwrap_or((0, 0));
                s.push_str(&format!(
                    "Europa superpower {} ({}): seats {seats}, wins {wins} ({}%), mean Europa finish {}\n",
                    sp.code(),
                    sp.key(),
                    pct(*wins, *seats),
                    sum.checked_div(n as u64)
                        .map_or_else(|| "-".to_string(), |m| m.to_string())
                ));
            }
        }
        if self.mode == SimMode::AsiCrisis {
            s.push_str(&format!(
                "ASI crisis: discovered {}/{}, uprising {}, total defeats {}, crisis wins {}, bases captured {}, purged {}, probes launched {}, intercepted {}\n",
                self.asi_discovered_games,
                self.played,
                self.asi_uprising_games,
                self.asi_total_defeats,
                self.asi_crisis_wins,
                self.asi_bases_captured,
                self.asi_bases_purged,
                self.asi_probes_launched,
                self.asi_probes_intercepted,
            ));
            for (sp, (seats, wins, lost)) in Superpower::ALL.iter().zip(&self.asi_by_superpower) {
                s.push_str(&format!(
                    "ASI superpower {} ({}): seats {seats}, crisis wins {wins} ({}%), bases lost {lost}
",
                    sp.code(),
                    sp.key(),
                    pct(*wins, *seats),
                ));
            }
        }
        s.push_str(&format!(
            "anomaly peak mean {}, games reaching climate level 0/1/2/3: {:?}\ncontests: hex {} slot {}, shortages {}, mars shortages {}, dust storms {}, titan shortages {}, titan squalls {}, ceres shortages {}, ceres hazards {}, europa shortages {}, europa cycles {}, orders {} rejected {}\nfingerprint {}\n",
            self.anomaly_peak_mean,
            self.climate_level_games,
            self.hex_contests,
            self.slot_contests,
            self.shortages,
            self.mars_shortages,
            self.dust_storms,
            self.titan_shortages,
            self.titan_squalls,
            self.ceres_shortages,
            self.ceres_hazards,
            self.europa_shortages,
            self.europa_cycles,
            self.orders,
            self.rejected,
            self.fingerprint
        ));
        s
    }
}

/// A committed baseline: the batch to run, the metrics it produced and how much drift is tolerated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Baseline {
    /// What to simulate.
    pub config: BatchConfig,
    /// Allowed relative drift in permille (e.g. 60 = 6 %).
    pub tolerance_permille: i64,
    /// Expected metrics.
    pub metrics: Metrics,
}

impl Baseline {
    /// JSON text of the baseline.
    pub fn to_json(&self) -> String {
        let c = &self.config;
        let metrics: Vec<String> = self
            .metrics
            .iter()
            .map(|(k, v)| format!("    \"{k}\": {v}"))
            .collect();
        let mode_field = if c.mode == SimMode::Phase1 {
            String::new()
        } else {
            format!(", \"mode\": \"{}\"", c.mode.key())
        };
        let asi_field = if c.asi_enabled { ", \"asi\": true" } else { "" };
        let rotate_field = if c.rotate_superpowers {
            ", \"rotate\": true"
        } else {
            ""
        };
        format!(
            "{{\n  \"config\": {{\"games\": {}, \"players\": {}, \"seed\": {}, \"radius\": {}, \"max_turns\": {}, \"difficulty\": \"{}\"{}{}{}}},\n  \"tolerance_permille\": {},\n  \"metrics\": {{\n{}\n  }}\n}}\n",
            c.games,
            c.players,
            c.base_seed,
            c.radius,
            c.max_turns,
            c.difficulty.key(),
            mode_field,
            asi_field,
            rotate_field,
            self.tolerance_permille,
            metrics.join(",\n")
        )
    }

    /// Parses a baseline file; `None` if malformed.
    pub fn parse(text: &str) -> Option<Baseline> {
        let v: serde_json::Value = serde_json::from_str(text).ok()?;
        let c = v.get("config")?;
        let mode = match c.get("mode").and_then(|x| x.as_str()) {
            Some(s) => SimMode::parse(s)?,
            None => SimMode::Phase1,
        };
        let asi_enabled = c
            .get("asi")
            .and_then(|x| x.as_bool())
            .unwrap_or(mode == SimMode::AsiCrisis);
        let config = BatchConfig {
            games: usize::try_from(c.get("games")?.as_u64()?).ok()?,
            players: u8::try_from(c.get("players")?.as_u64()?).ok()?,
            base_seed: c.get("seed")?.as_u64()?,
            radius: u32::try_from(c.get("radius")?.as_u64()?).ok()?,
            max_turns: u32::try_from(c.get("max_turns")?.as_u64()?).ok()?,
            difficulty: Difficulty::parse(c.get("difficulty")?.as_str()?)?,
            mode,
            asi_enabled,
            rotate_superpowers: c.get("rotate").and_then(|x| x.as_bool()).unwrap_or(false),
            jobs: 1,
        };
        let metrics = v
            .get("metrics")?
            .as_object()?
            .iter()
            .map(|(k, x)| Some((k.clone(), x.as_i64()?)))
            .collect::<Option<Metrics>>()?;
        Some(Baseline {
            config,
            tolerance_permille: v.get("tolerance_permille")?.as_i64()?,
            metrics,
        })
    }
}

/// Human-readable descriptions of every metric that drifted beyond the tolerance (empty = fine).
pub fn drift(baseline: &Metrics, now: &Metrics, tolerance_permille: i64) -> Vec<String> {
    let mut out = Vec::new();
    for (k, base) in baseline {
        match now.get(k) {
            None => out.push(format!("{k}: missing from the new run")),
            Some(v) => {
                let allowed = (base.abs() * tolerance_permille / 1000).max(2);
                if (v - base).abs() > allowed {
                    out.push(format!(
                        "{k}: baseline {base}, now {v} (allowed ±{allowed})"
                    ));
                }
            }
        }
    }
    for k in now.keys() {
        if !baseline.contains_key(k) {
            out.push(format!("{k}: not in the baseline (update it deliberately)"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(jobs: usize) -> BatchConfig {
        BatchConfig {
            games: 6,
            players: 3,
            base_seed: 40,
            radius: 24,
            max_turns: 150,
            difficulty: Difficulty::Normal,
            mode: SimMode::Phase1,
            asi_enabled: false,
            rotate_superpowers: false,
            jobs,
        }
    }

    #[test]
    fn same_seed_gives_the_same_report_with_one_or_many_jobs() {
        let a = summarize(&cfg(1), &run_batch(&cfg(1)));
        let b = summarize(&cfg(4), &run_batch(&cfg(4)));
        assert_eq!(a, b);
        assert_eq!(a.to_json(), b.to_json());
        assert_eq!(a.played, 6);
    }

    #[test]
    fn mars_mode_is_deterministic_and_reports_mars_metrics() {
        let mut c = cfg(1);
        c.mode = SimMode::Mars;
        c.max_turns = 160;
        let a = summarize(&c, &run_batch(&c));
        c.jobs = 4;
        let b = summarize(&c, &run_batch(&c));
        assert_eq!(a, b);
        assert!(a.mars_finished_seats > 0);
        assert!(a.metrics().contains_key("mars_finish_p50"));
        assert!(a.to_text().contains("Mars finished"));
    }

    #[test]
    fn titan_mode_is_deterministic_and_reports_titan_metrics() {
        let mut c = cfg(1);
        c.mode = SimMode::Titan;
        c.max_turns = 180;
        let a = summarize(&c, &run_batch(&c));
        c.jobs = 4;
        let b = summarize(&c, &run_batch(&c));
        assert_eq!(a, b);
        assert!(a.titan_finished_seats > 0);
        assert!(a.metrics().contains_key("titan_finish_p50"));
        assert!(a.to_text().contains("Titan finished"));
    }

    #[test]
    fn ceres_mode_is_deterministic_and_reports_ceres_metrics() {
        let mut c = cfg(1);
        c.mode = SimMode::Ceres;
        c.max_turns = 180;
        let a = summarize(&c, &run_batch(&c));
        c.jobs = 4;
        let b = summarize(&c, &run_batch(&c));
        assert_eq!(a, b);
        assert!(a.ceres_finished_seats > 0);
        assert!(a.metrics().contains_key("ceres_finish_p50"));
        assert!(a.to_text().contains("Ceres finished"));
    }

    #[test]
    fn europa_mode_is_deterministic_and_reports_europa_metrics() {
        let mut c = cfg(1);
        c.mode = SimMode::Europa;
        c.max_turns = 180;
        let a = summarize(&c, &run_batch(&c));
        c.jobs = 4;
        let b = summarize(&c, &run_batch(&c));
        assert_eq!(a, b);
        assert!(a.europa_finished_seats > 0);
        assert!(a.metrics().contains_key("europa_finish_p50"));
        assert!(a.to_text().contains("Europa finished"));
    }

    #[test]
    fn rotated_batches_report_per_superpower_win_shares() {
        let mut c = cfg(1);
        c.players = 5;
        c.games = 5;
        let plain = summarize(&c, &run_batch(&c)).metrics();
        assert!(!plain.contains_key("superpower0_win_permille"));
        c.rotate_superpowers = true;
        let report = summarize(&c, &run_batch(&c));
        let m = report.metrics();
        for code in 0..5 {
            let k = format!("superpower{code}_win_permille");
            let v = m.get(&k).copied().unwrap_or(-1);
            assert!((0..=1000).contains(&v), "{k} = {v}");
        }
        // Every superpower sits once per game when five seats rotate.
        assert!(report
            .pioneer_by_superpower
            .iter()
            .all(|(seats, _)| *seats == 5));
    }

    #[test]
    fn asi_crisis_mode_is_deterministic_and_reports_asi_metrics() {
        let mut c = cfg(1);
        c.mode = SimMode::AsiCrisis;
        c.asi_enabled = true;
        c.max_turns = 120;
        let a = summarize(&c, &run_batch(&c));
        c.jobs = 4;
        let b = summarize(&c, &run_batch(&c));
        assert_eq!(a, b);
        assert!(a.asi_discovered_games > 0);
        assert!(a.metrics().contains_key("asi_uprising_permille"));
        assert!(a.to_text().contains("ASI crisis"));
    }

    #[test]
    fn smoke_report_has_sane_numbers_and_formats() {
        let r = summarize(&cfg(2), &run_batch(&cfg(2)));
        assert_eq!(r.seats, 18);
        assert!(r.finished_seats > 0);
        assert!(r.finish_turns.windows(2).all(|w| w[0] <= w[1]));
        let json = r.to_json();
        assert!(json.starts_with('{') && json.ends_with('}'));
        assert!(r.to_csv().starts_with("metric,value\n"));
        assert!(r.to_text().contains("Phase 1 finished"));
    }

    #[test]
    fn unplayable_maps_are_counted_not_fatal() {
        let c = BatchConfig {
            games: 3,
            players: 8,
            radius: 10,
            ..cfg(1)
        };
        let r = summarize(&c, &run_batch(&c));
        assert_eq!(r.games, 3);
        assert!(r.played <= 3);
    }

    #[test]
    fn baseline_round_trips_and_drift_is_detected() {
        let c = cfg(2);
        let report = summarize(&c, &run_batch(&c));
        let base = Baseline {
            config: c,
            tolerance_permille: 60,
            metrics: report.metrics(),
        };
        let parsed = Baseline::parse(&base.to_json()).expect("parse");
        assert_eq!(parsed.metrics, base.metrics);
        assert_eq!(parsed.config.games, c.games);
        assert!(drift(&base.metrics, &report.metrics(), 60).is_empty());
        let mut worse = report.metrics();
        if let Some(v) = worse.get_mut("finish_p50") {
            *v += 40;
        }
        let d = drift(&base.metrics, &worse, 60);
        assert_eq!(d.len(), 1);
        assert!(d[0].starts_with("finish_p50"));
        assert!(Baseline::parse("nope").is_none());
    }

    #[test]
    fn percentiles_handle_edges() {
        assert_eq!(percentile(&[], 50), None);
        assert_eq!(percentile(&[7], 90), Some(7));
        assert_eq!(percentile(&[1, 2, 3, 4], 100), Some(4));
    }
}
