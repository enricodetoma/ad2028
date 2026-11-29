//! `sim` command line: `cargo run -p ad2028-sim --release -- --games 100 --players 4 --seed 42 --jobs auto`.

use ad2028_sim::{run_batch, summarize, BatchConfig, Difficulty};

const USAGE: &str = "usage: sim [--games N] [--players P] [--seed S] [--radius R] [--max-turns T]\n           [--difficulty easy|normal|hard] [--jobs auto|N] [--format text|json|csv]";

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
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    let report = summarize(&cfg, &run_batch(&cfg));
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
