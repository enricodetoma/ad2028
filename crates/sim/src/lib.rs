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

use ad2028_ai::selfplay::{play_game, GameOutcome};
use ad2028_ai::AiParams;
use ad2028_core::{GameSetup, GoalId, Superpower};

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
        let outcome = play_game(&setup, &[cfg.difficulty.params(seed)], cfg.max_turns).ok();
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

/// Turn window (inclusive) in which the first finisher of a game should land (`docs/stage-4-plan.md` 4.3).
const WINNER_WINDOW: (u32, u32) = (100, 150);

/// Aggregated statistics of a batch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// Games requested.
    pub games: usize,
    /// Games that ran (the rest had no valid map).
    pub played: usize,
    /// Player seats played.
    pub seats: usize,
    /// Seats that finished Phase 1 within the turn limit.
    pub finished_seats: usize,
    /// Sorted finish turns of the seats that finished.
    pub finish_turns: Vec<u32>,
    /// Games where at least one seat finished.
    pub games_with_winner: usize,
    /// Sorted turn of the first finisher of each game that had one.
    pub winner_turns: Vec<u32>,
    /// Per goal: sorted completion turns.
    pub goal_turns: [Vec<u32>; GoalId::COUNT],
    /// Per superpower: (seats, times a seat was among the Martian pioneers).
    pub pioneer_by_superpower: [(usize, usize); Superpower::ALL.len()],
    /// Per superpower: (sum of finish turns, seats that finished).
    pub finish_by_superpower: [(u64, usize); Superpower::ALL.len()],
    /// Mean of the anomaly peak, in whole units.
    pub anomaly_peak_mean: i64,
    /// Games whose climate reached each disaster level 0..=3.
    pub climate_level_games: [usize; 4],
    /// Total contested hexes.
    pub hex_contests: u64,
    /// Total contested orbital slots.
    pub slot_contests: u64,
    /// Total life-support shortage events.
    pub shortages: u64,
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
        anomaly_peak_mean: 0,
        climate_level_games: [0; 4],
        hex_contests: 0,
        slot_contests: 0,
        shortages: 0,
        orders: 0,
        rejected: 0,
        fingerprint: 0,
    };
    let mut peak_sum = 0i64;
    for o in results.iter().flatten() {
        r.played += 1;
        peak_sum = peak_sum.saturating_add(o.anomaly_peak);
        if let Some(slot) = r
            .climate_level_games
            .get_mut(usize::from(o.climate_level_max))
        {
            *slot += 1;
        }
        r.hex_contests += u64::from(o.hex_contests);
        r.slot_contests += u64::from(o.slot_contests);
        r.shortages += u64::from(o.shortages);
        r.fingerprint ^= o.final_hash.rotate_left((r.played % 63) as u32);
        let mut any = false;
        let mut first: Option<u32> = None;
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
            for (g, t) in p.goal_turns.iter().enumerate() {
                if let (Some(t), Some(v)) = (t, r.goal_turns.get_mut(g)) {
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
        }
        if any {
            r.games_with_winner += 1;
        }
        if let Some(f) = first {
            r.winner_turns.push(f);
        }
    }
    r.anomaly_peak_mean = peak_sum / i64::try_from(r.played.max(1)).unwrap_or(1);
    r.finish_turns.sort_unstable();
    r.winner_turns.sort_unstable();
    for v in &mut r.goal_turns {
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
        let sp: Vec<String> = Superpower::ALL
            .iter()
            .zip(self.pioneer_by_superpower.iter())
            .map(|(s, (seats, wins))| {
                format!(
                    "{{\"superpower\":{},\"seats\":{seats},\"pioneer\":{wins}}}",
                    s.code()
                )
            })
            .collect();
        format!(
            "{{\"games\":{},\"played\":{},\"seats\":{},\"finished_seats\":{},\"games_with_winner\":{},\
\"finish\":{{\"min\":{},\"p50\":{},\"p90\":{},\"max\":{}}},\"goals\":[{}],\"superpowers\":[{}],\
\"anomaly_peak_mean\":{},\"climate_level_games\":{:?},\"hex_contests\":{},\"slot_contests\":{},\
\"shortages\":{},\"orders\":{},\"rejected\":{},\"fingerprint\":{}}}",
            self.games,
            self.played,
            self.seats,
            self.finished_seats,
            self.games_with_winner,
            opt(self.finish_turns.first().copied()),
            opt(percentile(&self.finish_turns, 50)),
            opt(percentile(&self.finish_turns, 90)),
            opt(self.finish_turns.last().copied()),
            goals.join(","),
            sp.join(","),
            self.anomaly_peak_mean,
            self.climate_level_games,
            self.hex_contests,
            self.slot_contests,
            self.shortages,
            self.orders,
            self.rejected,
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
        for (g, v) in GoalId::ALL.iter().zip(&self.goal_turns) {
            row(&format!("goal{}_p50", g.code()), opt(percentile(v, 50)));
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
        row("anomaly_peak_mean", self.anomaly_peak_mean.to_string());
        row("hex_contests", self.hex_contests.to_string());
        row("slot_contests", self.slot_contests.to_string());
        row("shortages", self.shortages.to_string());
        row("orders", self.orders.to_string());
        row("rejected", self.rejected.to_string());
        row("fingerprint", self.fingerprint.to_string());
        s
    }

    /// Human-readable summary.
    pub fn to_text(&self) -> String {
        let pct = |a: usize, b: usize| (a * 100).checked_div(b).unwrap_or(0);
        let mut s = format!(
            "games {} (played {}), seats {}\nPhase 1 finished: {} seats ({}%), games with a winner {} ({}%)\n",
            self.games,
            self.played,
            self.seats,
            self.finished_seats,
            pct(self.finished_seats, self.seats),
            self.games_with_winner,
            pct(self.games_with_winner, self.played)
        );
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
        s.push_str(&format!(
            "anomaly peak mean {}, games reaching climate level 0/1/2/3: {:?}\ncontests: hex {} slot {}, shortages {}, orders {} rejected {}\nfingerprint {}\n",
            self.anomaly_peak_mean,
            self.climate_level_games,
            self.hex_contests,
            self.slot_contests,
            self.shortages,
            self.orders,
            self.rejected,
            self.fingerprint
        ));
        s
    }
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
        format!(
            "{{\n  \"config\": {{\"games\": {}, \"players\": {}, \"seed\": {}, \"radius\": {}, \"max_turns\": {}, \"difficulty\": \"{}\"}},\n  \"tolerance_permille\": {},\n  \"metrics\": {{\n{}\n  }}\n}}\n",
            c.games,
            c.players,
            c.base_seed,
            c.radius,
            c.max_turns,
            match c.difficulty {
                Difficulty::Easy => "easy",
                Difficulty::Normal => "normal",
                Difficulty::Hard => "hard",
            },
            self.tolerance_permille,
            metrics.join(",\n")
        )
    }

    /// Parses a baseline file; `None` if malformed.
    pub fn parse(text: &str) -> Option<Baseline> {
        let v: serde_json::Value = serde_json::from_str(text).ok()?;
        let c = v.get("config")?;
        let config = BatchConfig {
            games: usize::try_from(c.get("games")?.as_u64()?).ok()?,
            players: u8::try_from(c.get("players")?.as_u64()?).ok()?,
            base_seed: c.get("seed")?.as_u64()?,
            radius: u32::try_from(c.get("radius")?.as_u64()?).ok()?,
            max_turns: u32::try_from(c.get("max_turns")?.as_u64()?).ok()?,
            difficulty: Difficulty::parse(c.get("difficulty")?.as_str()?)?,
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
/// Small values get an absolute slack of 2 so noise on counts like shortages does not alarm.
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
