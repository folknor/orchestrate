// orchestrate: emit a workflow document, resolved for the project it is invoked
// inside. Five documents share one pipeline. Three of them are resolution loops,
// which differ by what they consume and how heavily they review: `resolve spec`
// writes the spec first because none exists, `resolve full` starts from a
// findings document that already is the spec and reviews every round cold, and
// `resolve light` works the same documents in waves of parallel fixers without
// the cold review or the close pass. `hunt` is the reconnaissance phase that
// produces the documents the latter two consume. `spar` stands alone: a brief
// handed to a high-capability agent working with full autonomy under one gate,
// mandatory adversarial review by codex.
//
// Project-specific tokens are hardcoded, and the project name is autodetected
// from the nearest `brokkr.toml`. What `review` can launch is left out on
// purpose: the documents send the agent to `review config` instead.
//
// Output is the resolved raw markdown, plain ascii, always. The `flush`
// subcommand is a wall-clock sleep, used by the spec loop as its keepalive: the
// orchestrator rolls a background `flush 3300` through step 4 and through an
// escalation wait so a multi-hour gap does not let the conversation fall out of
// the prompt cache. Its original purpose was different - a 60s pause working
// around a Claude harness bug that mis-parented an Agent launched into a
// just-finished Agent's teardown window - and that bug no longer reproduces
// (retested 2026-08-22, six zero-delay hand-offs, all clean), which is why the
// default is 60 while the loop passes an explicit 3300.

mod config;
mod template;

use anyhow::{Result, bail};
use std::path::Path;
use std::time::Duration;

/// The authoring master for the spec loop, embedded at build time.
pub const RESOLVE_SPEC: &str = include_str!("../orchestrate.master.md");

/// The authoring master for the findings loop that reviews every round cold and
/// closes over the whole arc.
pub const RESOLVE_FULL: &str = include_str!("../bugs.master.md");

/// The authoring master for the wave-shaped findings loop, which drops the
/// per-round cold review and the close pass.
pub const RESOLVE_LIGHT: &str = include_str!("../resolve-light.master.md");

/// The authoring master for the reconnaissance phase that feeds the bug-hunt
/// loop. Emitted in one of two modes; see `template::HUNT_DEFECT`.
pub const HUNT: &str = include_str!("../hunt.master.md");

/// The authoring master for the design spar that settles a fix shape before code.
pub const SPAR: &str = include_str!("../spar.master.md");

/// Default flush duration, matching the value the workflow document specifies.
const FLUSH_DEFAULT_SECS: u64 = 60;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("flush") => flush(&args[1..]),
        Some("resolve") => emit_resolve(&args[1..]),
        Some("hunt") => emit_hunt(&args[1..]),
        Some("spar") => emit(SPAR, &args[1..]),
        None | Some("-h" | "--help") => {
            print_help();
            Ok(())
        }
        Some(other) => bail!("unknown command: {other} (try --help)"),
    }
}

/// Emit one of the three resolution loops. The mode is required: each document
/// is a whole procedure, and silently defaulting to one of them would hand the
/// caller the wrong several-thousand-word workflow to run a session under.
fn emit_resolve(args: &[String]) -> Result<()> {
    let doc = match args.first().map(String::as_str) {
        Some("spec") => RESOLVE_SPEC,
        Some("full") => RESOLVE_FULL,
        Some("light") => RESOLVE_LIGHT,
        Some(other) => bail!("unknown resolve mode: {other} (expected spec, full or light)"),
        None => bail!("resolve: which loop? (spec, full or light)"),
    };
    emit(doc, &args[1..])
}

/// Emit `doc` resolved for the working directory's project. Takes no options.
fn emit(doc: &'static str, args: &[String]) -> Result<()> {
    if let Some(other) = args.first() {
        bail!("unknown argument: {other} (try --help)");
    }

    let cwd = std::env::current_dir()?;
    print!("{}", resolve(doc, &cwd, &[])?);
    Ok(())
}

/// Emit the hunt master in one of its two modes. The procedure is one
/// procedure; the mode supplies the brief put to the hunters, the sink their
/// reports land in, and the codex archetype that suits the reading.
fn emit_hunt(args: &[String]) -> Result<()> {
    let mode = match args.first().map(String::as_str) {
        None | Some("defect") => template::HUNT_DEFECT,
        Some("design") => template::HUNT_DESIGN,
        Some("hygiene") => template::HUNT_HYGIENE,
        Some(other) => {
            bail!("unknown hunt mode: {other} (expected defect, design or hygiene)")
        }
    };
    if args.len() > 1 {
        bail!("hunt: expected at most one argument (MODE)");
    }

    let cwd = std::env::current_dir()?;
    print!("{}", resolve(HUNT, &cwd, mode)?);
    Ok(())
}

/// Sleep `[SECS]` wall-clock seconds (default 60).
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

/// Strip the authoring metadata and substitute every token for `start`'s
/// project. `extra` carries per-invocation tokens (the hunt's mode set) and is
/// merged over the standing map.
fn resolve(doc: &str, start: &Path, extra: &[(&str, &str)]) -> Result<String> {
    let project = config::project_name(start)?;
    let mut map = template::token_map(&project);
    for (key, value) in extra {
        map.insert(key, (*value).to_string());
    }
    let doc = template::strip_project_variables(doc);
    let doc = template::expand_shared(&doc);
    template::substitute(&doc, &map)
}

fn print_help() {
    println!(
        "orchestrate - emit a workflow document, resolved for this project.\n\n\
         USAGE:\n    \
         orchestrate resolve MODE  Emit a resolution loop, which lands the work.\n\
         \x20                         MODE is `spec` (an item, spec written first),\n\
         \x20                         `full` (findings, cold review every round plus a\n\
         \x20                         close pass) or `light` (findings, in waves).\n    \
         orchestrate hunt [MODE]   Emit the reconnaissance loop that feeds `resolve`.\n\
         \x20                         MODE is `defect` (default), `design` or `hygiene`.\n    \
         orchestrate spar          Emit the design spar that settles a fix shape.\n    \
         orchestrate flush [SECS]  Sleep SECS (default 60).\n\n\
         OPTIONS:\n    \
         -h, --help   Print this help.\n\n\
         Emit reads the project name from the nearest brokkr.toml, walking up from the\n\
         working directory. The documents send the agent to `review config` for the\n\
         providers, archetypes and profiles available to `review`."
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
