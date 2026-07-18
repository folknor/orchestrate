// orchestrate: emit the spec-loop workflow document, resolved for the project it
// is invoked inside. Project-specific tokens are hardcoded; the codex review
// tiers and host block are autodetected from the nearest `.review.toml`, and the
// project name from the nearest `brokkr.toml`.
//
// Default output is the resolved raw markdown. `--color` renders it to ANSI for
// a terminal (stripped when NO_COLOR is set). The `flush` subcommand is the
// anti-nesting flush the workflow relies on (see the harness-bug section of the
// document): a wall-clock sleep the orchestrator fires between Agent launches.

mod config;
mod render;
mod template;

use anyhow::{Result, bail};
use std::path::Path;
use std::time::Duration;

/// The authoring master, embedded at build time.
pub const MASTER: &str = include_str!("../orchestrate.master.md");

/// Default flush duration, matching the value the workflow document specifies.
const FLUSH_DEFAULT_SECS: u64 = 60;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("flush") => flush(&args[1..]),
        Some("-h" | "--help") => {
            print_help();
            Ok(())
        }
        _ => emit(&args),
    }
}

/// Emit the resolved workflow document. Accepts `--color`.
fn emit(args: &[String]) -> Result<()> {
    let mut color = false;
    for arg in args {
        match arg.as_str() {
            "--color" => color = true,
            other => bail!("unknown argument: {other} (try --help)"),
        }
    }

    let cwd = std::env::current_dir()?;
    let resolved = resolve(&cwd)?;

    if color {
        let no_color = std::env::var_os("NO_COLOR").is_some();
        print!("{}", render::render(&resolved, no_color));
    } else {
        print!("{resolved}");
    }
    Ok(())
}

/// The anti-nesting flush: sleep `[SECS]` wall-clock seconds (default 60) so a
/// just-finished background Agent tears down before the next one launches.
fn flush(args: &[String]) -> Result<()> {
    let secs = match args {
        [] => FLUSH_DEFAULT_SECS,
        [n] => n.parse::<u64>().map_err(|_| {
            anyhow::anyhow!("flush: SECS must be a non-negative integer, got `{n}`")
        })?,
        _ => bail!("flush: expected at most one argument (SECS)"),
    };
    std::thread::sleep(Duration::from_secs(secs));
    Ok(())
}

/// Strip the authoring metadata and substitute every token for `start`'s project.
fn resolve(start: &Path) -> Result<String> {
    let tiers = config::review_tiers(start)?;
    let project = config::project_name(start)?;
    let map = template::token_map(&tiers, &project);
    let doc = template::strip_project_variables(MASTER);
    template::substitute(&doc, &map)
}

fn print_help() {
    println!(
        "orchestrate - the spec-loop orchestration tool.\n\n\
         USAGE:\n    \
         orchestrate [--color]     Emit the workflow document, resolved for this project.\n    \
         orchestrate flush [SECS]  Sleep SECS (default 60) - the anti-nesting flush.\n\n\
         OPTIONS:\n    \
         --color      Render the document to ANSI (stripped when NO_COLOR is set).\n    \
         -h, --help   Print this help.\n\n\
         Emit reads the nearest .review.toml (codex tiers, by sandbox) and brokkr.toml\n\
         (project name), walking up from the working directory."
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flush_zero_returns_immediately() {
        flush(&["0".to_string()]).expect("zero-second flush should succeed");
    }

    #[test]
    fn flush_rejects_non_integer() {
        let err = flush(&["soon".to_string()]).expect_err("non-integer must be rejected");
        assert!(err.to_string().contains("soon"), "err: {err}");
    }

    #[test]
    fn flush_rejects_extra_args() {
        let err =
            flush(&["1".to_string(), "2".to_string()]).expect_err("extra args must be rejected");
        assert!(err.to_string().contains("at most one"), "err: {err}");
    }
}
