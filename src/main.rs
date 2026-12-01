// orchestrate: emit a workflow document, resolved for the project it is invoked
// inside. Every document shares one pipeline. The `resolve` modes are resolution
// loops, named for their mechanism, and each works an item list the user names
// from whatever sources it likes. `resolve waves` triages the list and works what
// it keeps in waves of parallel fixers over disjoint footprints. `resolve spec`
// and `resolve spar` take what the triage sets aside as too deep for a wave, one
// item at a time: `spec` writes, critiques and then builds a spec, and `spar` has
// a scout inventory the item's context before an implementer works it under
// `spar`, so the review happens before the code rather than after it. `resolve
// swarm` is `resolve spar` with several items in flight at once over disjoint
// footprints: its document layers on the spar loop's, which it tells the
// orchestrator to run, and states only what sharing the tree changes. `hunt` is
// the reconnaissance phase that produces the findings documents. `spar` itself
// also stands alone: a brief
// handed to a high-capability agent working with full autonomy under one gate,
// mandatory adversarial review by codex.
//
// Project-specific tokens are hardcoded, and the project name is autodetected
// from the nearest `brokkr.toml`. What `hrafnar` can launch is left out on
// purpose: the documents send the agent to `hrafnar list` instead.
//
// Output is the resolved raw markdown, plain ascii, always. The `flush`
// subcommand is a wall-clock sleep. The masters keep a long wait inside the
// prompt cache with the `orchestrator-watch` mod instead; `flush` stays as a
// keepalive an orchestrator can run by hand, as a background command whose exit
// wakes it. Its original purpose was a 60s pause working around a Claude
// harness bug that mis-parented an Agent launched into a just-finished Agent's
// teardown window, which no longer reproduces (retested 2026-08-22, six
// zero-delay hand-offs, all clean); that is where the default of 60 comes from.
//
// The `transcripts` subcommand is the one that reads rather than emits: it lists
// the subagents a Claude Code session launched and the hrafnar sessions each ran,
// for the agent that audits a resolve-spar session's scout laterals.

mod config;
mod git;
mod package;
mod template;
mod transcripts;
mod xdg;

use anyhow::{Result, bail};
use std::path::Path;
use std::time::Duration;

/// The authoring master for the spec loop, embedded at build time.
pub const RESOLVE_SPEC: &str = include_str!("../orchestrate.master.md");

/// The authoring master for the triage-then-waves loop that most findings go
/// through.
pub const RESOLVE_WAVES: &str = include_str!("../resolve-waves.master.md");

/// The authoring master for the one-item-at-a-time loop whose implementer works
/// under the spar procedure, after a scout.
pub const RESOLVE_SPAR: &str = include_str!("../resolve-spar.master.md");

/// The authoring master for the spar loop run with several items in flight at
/// once. It layers on `resolve spar`, which it tells the orchestrator to run.
pub const RESOLVE_SWARM: &str = include_str!("../resolve-swarm.master.md");

/// The authoring master for the reconnaissance phase that feeds the resolution
/// loops. Emitted in one of the modes in `hunt/`.
pub const HUNT: &str = include_str!("../hunt.master.md");

/// The authoring master for the design spar that settles a fix shape before code.
pub const SPAR: &str = include_str!("../spar.master.md");

/// Default flush duration, in seconds, when no SECS is given.
const FLUSH_DEFAULT_SECS: u64 = 60;

/// What one invocation asks for. Parsing is kept apart from acting on it so the
/// emitted documents can be checked against the same parser: every
/// `orchestrate ...` command a document tells an agent to run must parse.
#[derive(Debug)]
enum Command {
    Help,
    /// Sleep this many wall-clock seconds.
    Flush(u64),
    /// Emit `doc`, with `extra` merged over the standing token map.
    Emit {
        doc: &'static str,
        extra: Vec<(String, String)>,
    },
    /// List a session's subagents and their hrafnar sessions.
    Transcripts(transcripts::Query),
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse(&args)? {
        Command::Help => print_help(),
        Command::Flush(secs) => std::thread::sleep(Duration::from_secs(secs)),
        Command::Emit { doc, extra } => {
            let cwd = std::env::current_dir()?;
            print!("{}", resolve(doc, &cwd, &extra)?);
        }
        Command::Transcripts(query) => transcripts::run(&query)?,
    }
    Ok(())
}

fn parse<S: AsRef<str>>(args: &[S]) -> Result<Command> {
    let args: Vec<&str> = args.iter().map(AsRef::as_ref).collect();
    match args.first().copied() {
        Some("flush") => parse_flush(&args[1..]),
        Some("resolve") => parse_resolve(&args[1..]),
        Some("hunt") => parse_hunt(&args[1..]),
        Some("spar") => emit(SPAR, Vec::new(), &args[1..]),
        Some("transcripts") => Ok(Command::Transcripts(transcripts::parse(&args[1..])?)),
        None | Some("-h" | "--help") => Ok(Command::Help),
        Some(other) => bail!("unknown command: {other} (try --help)"),
    }
}

/// One of the resolution loops. The mode is required: each document is a
/// whole procedure, and silently defaulting to one of them would hand the
/// caller the wrong several-thousand-word workflow to run a session under.
fn parse_resolve(args: &[&str]) -> Result<Command> {
    let doc = match args.first().copied() {
        Some("waves") => RESOLVE_WAVES,
        Some("spec") => RESOLVE_SPEC,
        Some("spar") => RESOLVE_SPAR,
        Some("swarm") => RESOLVE_SWARM,
        Some(other) => {
            bail!("unknown resolve mode: {other} (expected waves, spec, spar or swarm)")
        }
        None => bail!("resolve: which loop? (waves, spec, spar or swarm)"),
    };
    emit(doc, Vec::new(), &args[1..])
}

/// Emit `doc` resolved for the working directory's project. Takes no options.
fn emit(doc: &'static str, extra: Vec<(String, String)>, rest: &[&str]) -> Result<Command> {
    if let Some(other) = rest.first() {
        bail!("unknown argument: {other} (try --help)");
    }
    Ok(Command::Emit { doc, extra })
}

/// The hunt master in one of its modes. The procedure is one procedure; the
/// mode supplies the brief put to the hunters and the sink their reports land
/// in. The mode is required, as `resolve`'s is: no one question is what a bare
/// hunt obviously means.
fn parse_hunt(args: &[&str]) -> Result<Command> {
    let Some(name) = args.first().copied() else {
        bail!("hunt: which mode? ({})", hunt_mode_names());
    };
    let Some(mode) = template::hunt_mode(name) else {
        bail!("unknown hunt mode: {name} (expected {})", hunt_mode_names());
    };
    emit(HUNT, mode, &args[1..])
}

/// The hunt mode names, as `defect, design or hygiene` prose.
fn hunt_mode_names() -> String {
    let names: Vec<&str> = template::hunt_modes().collect();
    match names.split_last() {
        Some((last, [])) => (*last).to_string(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
        None => String::new(),
    }
}

/// `[SECS]` wall-clock seconds to sleep (default 60).
fn parse_flush(args: &[&str]) -> Result<Command> {
    let secs = match args {
        [] => FLUSH_DEFAULT_SECS,
        [n] => n.parse::<u64>().map_err(|_| {
            anyhow::anyhow!("flush: SECS must be a non-negative integer, got `{n}`")
        })?,
        _ => bail!("flush: expected at most one argument (SECS)"),
    };
    Ok(Command::Flush(secs))
}

/// Strip the authoring metadata and substitute every token for `start`'s
/// project. `extra` carries per-invocation tokens (the hunt's mode set) and is
/// merged over the standing map.
fn resolve(doc: &str, start: &Path, extra: &[(String, String)]) -> Result<String> {
    // An explicit `--project NAME` is not wired yet; it will be passed here.
    let project = config::project_name(start, None)?;
    template::resolve(doc, &project, extra)
}

fn print_help() {
    println!(
        "orchestrate - emit a workflow document, resolved for this project.\n\n\
         USAGE:\n    \
         orchestrate resolve MODE  Emit a resolution loop, which lands the work.\n\
         \x20                         MODE is `waves` (triage, then parallel fixers in\n\
         \x20                         waves), `spec` (one item, spec written first),\n\
         \x20                         `spar` (one item, scouted, built under spar) or\n\
         \x20                         `swarm` (spar, several items in flight at once).\n    \
         orchestrate hunt MODE     Emit the reconnaissance loop that feeds `resolve`.\n\
         \x20                         MODE is {}.\n    \
         orchestrate spar          Emit the design spar that settles a fix shape.\n    \
         orchestrate flush [SECS]  Sleep SECS (default 60).\n    \
         orchestrate transcripts SESSION [ITEM...] [--grep PATTERN]\n\
         \x20                         List the subagents a Claude Code session\n\
         \x20                         launched - description, model, state, times,\n\
         \x20                         transcript and the hrafnar sessions each ran -\n\
         \x20                         or only those whose description names an ITEM.\n\
         \x20                         --grep prints each message hit instead.\n\n\
         OPTIONS:\n    \
         -h, --help   Print this help.\n\n\
         Emit reads the project name from the nearest brokkr.toml, walking up from the\n\
         working directory. The documents send the agent to `hrafnar list` for the\n\
         providers and profiles available to `hrafnar`.",
        hunt_mode_names()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flush_parses_its_seconds() {
        let cmd = parse(&["flush", "0"]).expect("zero-second flush should parse");
        assert!(matches!(cmd, Command::Flush(0)), "got {cmd:?}");
    }

    #[test]
    fn flush_rejects_non_integer() {
        let err = parse(&["flush", "soon"]).expect_err("non-integer must be rejected");
        assert!(err.to_string().contains("soon"), "err: {err}");
    }

    #[test]
    fn flush_rejects_extra_args() {
        let err = parse(&["flush", "1", "2"]).expect_err("extra args must be rejected");
        assert!(err.to_string().contains("at most one"), "err: {err}");
    }

    /// Every `orchestrate ...` code span in an emitted document, as the
    /// argument list after the program name.
    fn commands_named_in(doc: &str) -> Vec<Vec<&str>> {
        const OPEN: &str = "`orchestrate ";
        let mut out = Vec::new();
        let mut rest = doc;
        while let Some(pos) = rest.find(OPEN) {
            let span = &rest[pos + OPEN.len()..];
            let end = span.find('`').expect("code span is closed");
            out.push(span[..end].split_whitespace().collect());
            rest = &span[end..];
        }
        out
    }

    /// A document that tells an agent to run a command the CLI rejects sends it
    /// down a dead end, and the prose around it reads fine. Renaming a verb or a
    /// mode must therefore fail the build until every document follows.
    #[test]
    fn every_command_an_emitted_document_names_parses() {
        let mut seen = Vec::new();
        for doc in template::tests::every_emit() {
            for args in commands_named_in(&doc) {
                if let Err(err) = parse(&args) {
                    panic!("document names `orchestrate {}`: {err}", args.join(" "));
                }
                seen.push(args.join(" "));
            }
        }
        // Guards the scan itself: a scanner that matched nothing would pass.
        for expected in ["hunt design", "resolve waves", "spar"] {
            assert!(
                seen.iter().any(|s| s == expected),
                "scan did not find `orchestrate {expected}`; saw {seen:?}"
            );
        }
    }

    #[test]
    fn hunt_requires_a_mode() {
        let err = parse(&["hunt"]).expect_err("a bare hunt must be refused");
        assert!(err.to_string().contains("verification"), "err: {err}");
    }

    #[test]
    fn every_hunt_mode_parses() {
        for name in template::hunt_modes() {
            parse(&["hunt", name]).expect("a listed mode parses");
        }
    }

    /// A retired name must fail loudly rather than emit whatever now sits
    /// nearest to it.
    #[test]
    fn a_retired_name_does_not_parse() {
        for retired in [
            &["bugs"][..],
            &["resolve", "full"],
            &["resolve", "light"],
            &["resolve", "serial"],
        ] {
            parse(retired).expect_err("a retired name must be refused");
        }
    }
}
