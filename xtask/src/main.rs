//! `cargo xtask <task>`: corpus fetch/run/bless, explain, freq, oracle, fix-oracle, fix-compare, bench-check,
//! bench-compare, bench-fix, bench-matrix, release-diff, ci. Run from anywhere inside the repository.

mod bench_check;
mod bench_compare;
mod bench_fix;
mod bench_matrix;
mod ci;
mod corpus;
mod explain;
mod fix_classify;
mod fix_compare;
mod fix_compare_cds;
mod fix_compare_comments;
mod fix_compare_names;
mod fix_compare_warn;
mod fix_oracle;
mod fix_oracle_cds;
mod fix_oracle_warn;
mod freq;
mod idempotency;
mod oracle;
mod release_diff;
mod stress;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};

pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// `f` over `items` on one thread per core, results in the order of `items`.
pub fn parallel<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let mut out: Vec<(usize, R)> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..threads())
            .map(|_| {
                s.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(i) else {
                            return done;
                        };
                        done.push((i, f(item)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().expect("worker thread"))
            .collect()
    });
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, r)| r).collect()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match a.as_slice() {
        ["corpus", "fetch"] => corpus::fetch(),
        ["corpus", "run"] => corpus::run(false),
        ["corpus", "bless"] => corpus::run(true),
        ["corpus", "run", "--hashes", file] => corpus::run(false).and_then(|()| corpus::hashes(file)),
        ["explain", "--corpus"] => explain::corpus(),
        ["explain", file] => explain::file(file),
        ["freq"] => freq::run(40),
        ["freq", n] => freq::run(n.parse().unwrap_or(40)),
        ["oracle"] => oracle::run(),
        ["fix-oracle"] => fix_oracle::run(),
        ["fix-oracle", "warnings"] => fix_oracle_warn::alone(),
        ["fix-compare", rest @ ..] => fix_compare::run(rest),
        ["bench-check", rest @ ..] => bench_check::run(rest),
        ["bench-compare"] => bench_compare::run(),
        ["bench-compare", "--report"] => bench_compare::report_only(),
        ["bench-fix"] => bench_fix::run(),
        ["bench-fix", "--report"] => bench_fix::report_only(),
        ["bench-matrix"] => bench_matrix::run(),
        ["bench-matrix", "--report"] => bench_matrix::report_only(),
        ["release-diff", rest @ ..] => release_diff::run(rest),
        ["stress", rest @ ..] => stress::run(rest),
        ["idempotency"] => idempotency::run(),
        ["ci", rest @ ..] => ci::run(rest),
        _ => Err(
            "usage: cargo xtask <corpus fetch|corpus run [--hashes FILE]|corpus bless|explain FILE|explain --corpus|freq [N]|oracle|fix-oracle [warnings]|fix-compare [work-dir]|bench-check [hyperfine.json...]|bench-compare [--report]|bench-fix [--report]|bench-matrix [--report]|release-diff [tag]|stress [n] [seed]|idempotency|ci [--full]>"
                .into(),
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xtask: {e}");
            ExitCode::FAILURE
        }
    }
}
