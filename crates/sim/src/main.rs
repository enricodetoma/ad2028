//! `sim` command line: `cargo run -p ad2028-sim --release -- --games 100 --players 4 --seed 42 --jobs auto`.

use ad2028_sim::{drift, run_batch, summarize, Baseline, BatchConfig, Difficulty};

const USAGE: &str = "usage: sim [--games N] [--players P] [--seed S] [--radius R] [--max-turns T]\n           [--difficulty easy|normal|hard] [--jobs auto|N] [--format text|json|csv]\n       sim --check FILE [--jobs auto|N]            compare a run with a baseline (exit 1 on drift)\n       sim --write-baseline FILE [run options]     record the current run as the baseline";

fn parse<T: std::str::FromStr>(name: &str, v: Option<String>) -> Result<T, String> {
    v.ok_or_else(|| format!("missing value for {name}"))?
        .parse()
        .map_err(|_| format!("invalid value for {name}"))
}

fn run() -> Result<(), String> {
    let mut cfg = BatchConfig {
        games: 20,
        players: 4,
        base_seed: 42,
        radius: 24,
        max_turns: 300,
        difficulty: Difficulty::Normal,
        jobs: 1,
    };
    let mut format = "text".to_string();
    let mut check: Option<String> = None;
    let mut write_baseline: Option<String> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--games" => cfg.games = parse(&a, args.next())?,
            "--players" => cfg.players = parse(&a, args.next())?,
            "--seed" => cfg.base_seed = parse(&a, args.next())?,
            "--radius" => cfg.radius = parse(&a, args.next())?,
            "--max-turns" => cfg.max_turns = parse(&a, args.next())?,
            "--difficulty" => {
                let v: String = parse(&a, args.next())?;
                cfg.difficulty = Difficulty::parse(&v).ok_or("invalid value for --difficulty")?;
            }
            "--jobs" => {
                let v: String = parse(&a, args.next())?;
                cfg.jobs = if v == "auto" {
                    std::thread::available_parallelism().map_or(1, usize::from)
                } else {
                    v.parse()
                        .map_err(|_| "invalid value for --jobs".to_string())?
                };
            }
            "--format" => format = parse(&a, args.next())?,
            "--check" => check = Some(parse(&a, args.next())?),
            "--write-baseline" => write_baseline = Some(parse(&a, args.next())?),
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if let Some(path) = check {
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
        let base =
            Baseline::parse(&text).ok_or_else(|| format!("{path} is not a valid baseline"))?;
        let run_cfg = BatchConfig {
            jobs: cfg.jobs,
            ..base.config
        };
        let now = summarize(&run_cfg, &run_batch(&run_cfg)).metrics();
        let problems = drift(&base.metrics, &now, base.tolerance_permille);
        if problems.is_empty() {
            println!(
                "balance check passed ({} metrics within {} permille)",
                now.len(),
                base.tolerance_permille
            );
            return Ok(());
        }
        for p in &problems {
            eprintln!("DRIFT {p}");
        }
        std::process::exit(1);
    }
    let report = summarize(&cfg, &run_batch(&cfg));
    if let Some(path) = write_baseline {
        let base = Baseline {
            config: cfg,
            tolerance_permille: 60,
            metrics: report.metrics(),
        };
        std::fs::write(&path, base.to_json()).map_err(|e| format!("cannot write {path}: {e}"))?;
        println!("baseline written to {path}");
        return Ok(());
    }
    let text = match format.as_str() {
        "text" => report.to_text(),
        "json" => report.to_json() + "\n",
        "csv" => report.to_csv(),
        _ => return Err("invalid value for --format".to_string()),
    };
    print!("{text}");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}\n{USAGE}");
        std::process::exit(2);
    }
}
