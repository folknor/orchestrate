// orchestrate: emit a workflow document, resolved for the project it is invoked
// inside. Every document shares one pipeline. The `resolve` modes are resolution
// loops, which differ by what they consume and where they put their scrutiny:
// `resolve spec` writes the spec first because none exists, `resolve full`
// starts from a findings document that already is the spec and reviews every
// round cold, `resolve light` works the same documents in waves of parallel
// fixers without the cold review or the close pass, and `resolve serial` works
// them one item at a time, each implementer running under `spar` so the review
// happens before the code rather than after it. `hunt` is the reconnaissance
// phase that produces the findings documents. `spar` stands alone: a brief
// handed to a high-capability agent working with full autonomy under one gate,
// mandatory adversarial review by codex.
//
// Project-specific tokens are hardcoded, and the project name is autodetected
// from the nearest `brokkr.toml`. What `review` can launch is left out on
// purpose: the documents send the agent to `review config` instead.
//
// Output is the resolved raw markdown, plain ascii, always. The `flush`
// subcommand is a wall-clock sleep, used as a keepalive by the masters that
// carry long waits: the orchestrator rolls a background `flush 3300` through
// them so a multi-hour gap does not let the conversation fall out of the prompt
// cache. Its original purpose was different - a 60s pause working around a
// Claude harness bug that mis-parented an Agent launched into a just-finished
// Agent's teardown window - and that bug no longer reproduces (retested
// 2026-08-22, six zero-delay hand-offs, all clean), which is why the default is
// 60 while the masters pass an explicit 3300.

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

/// The authoring master for the one-item-at-a-time findings loop, whose
/// implementer works under the spar procedure.
pub const RESOLVE_SERIAL: &str = include_str!("../resolve-serial.master.md");

/// The authoring master for the reconnaissance phase that feeds the bug-hunt
/// loop. Emitted in one of the modes in `template::HUNT_MODES`.
pub const HUNT: &str = include_str!("../hunt.master.md");

/// The authoring master for the design spar that settles a fix shape before code.
pub const SPAR: &str = include_str!("../spar.master.md");

/// Default flush duration, matching the value the workflow document specifies.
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
        extra: &'static [(&'static str, &'static str)],
    },
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse(&args)? {
        Command::Help => print_help(),
        Command::Flush(secs) => std::thread::sleep(Duration::from_secs(secs)),
        Command::Emit { doc, extra } => {
            let cwd = std::env::current_dir()?;
            print!("{}", resolve(doc, &cwd, extra)?);
        }
    }
    Ok(())
}

fn parse<S: AsRef<str>>(args: &[S]) -> Result<Command> {
    let args: Vec<&str> = args.iter().map(AsRef::as_ref).collect();
    match args.first().copied() {
        Some("flush") => parse_flush(&args[1..]),
        Some("resolve") => parse_resolve(&args[1..]),
        Some("hunt") => parse_hunt(&args[1..]),
        Some("spar") => emit(SPAR, &[], &args[1..]),
        None | Some("-h" | "--help") => Ok(Command::Help),
        Some(other) => bail!("unknown command: {other} (try --help)"),
    }
}

/// One of the resolution loops. The mode is required: each document is a
/// whole procedure, and silently defaulting to one of them would hand the
/// caller the wrong several-thousand-word workflow to run a session under.
fn parse_resolve(args: &[&str]) -> Result<Command> {
    let doc = match args.first().copied() {
        Some("spec") => RESOLVE_SPEC,
        Some("full") => RESOLVE_FULL,
        Some("light") => RESOLVE_LIGHT,
        Some("serial") => RESOLVE_SERIAL,
        Some(other) => {
            bail!("unknown resolve mode: {other} (expected spec, full, light or serial)")
        }
        None => bail!("resolve: which loop? (spec, full, light or serial)"),
    };
    emit(doc, &[], &args[1..])
}

/// Emit `doc` resolved for the working directory's project. Takes no options.
fn emit(
    doc: &'static str,
    extra: &'static [(&'static str, &'static str)],
    rest: &[&str],
) -> Result<Command> {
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
    let Some((_, mode)) = template::HUNT_MODES.iter().find(|(n, _)| *n == name) else {
        bail!("unknown hunt mode: {name} (expected {})", hunt_mode_names());
    };
    emit(HUNT, mode, &args[1..])
}

/// The hunt mode names, as `defect, design or hygiene` prose.
fn hunt_mode_names() -> String {
    let names: Vec<&str> = template::HUNT_MODES.iter().map(|(n, _)| *n).collect();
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
fn resolve(doc: &str, start: &Path, extra: &[(&str, &str)]) -> Result<String> {
    let project = config::project_name(start)?;
    template::resolve(doc, &project, extra)
}

fn print_help() {
    println!(
        "orchestrate - emit a workflow document, resolved for this project.\n\n\
         USAGE:\n    \
         orchestrate resolve MODE  Emit a resolution loop, which lands the work.\n\
         \x20                         MODE is `spec` (an item, spec written first),\n\
         \x20                         `full` (findings, cold review every round plus a\n\
         \x20                         close pass), `light` (findings, in waves) or\n\
         \x20                         `serial` (findings, one at a time under spar).\n    \
         orchestrate hunt MODE     Emit the reconnaissance loop that feeds `resolve`.\n\
         \x20                         MODE is {}.\n    \
         orchestrate spar          Emit the design spar that settles a fix shape.\n    \
         orchestrate flush [SECS]  Sleep SECS (default 60).\n\n\
         OPTIONS:\n    \
         -h, --help   Print this help.\n\n\
         Emit reads the project name from the nearest brokkr.toml, walking up from the\n\
         working directory. The documents send the agent to `review config` for the\n\
         providers and profiles available to `review`.",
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
        for expected in ["flush 3300", "hunt design", "resolve full", "spar"] {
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
        for (name, _) in template::HUNT_MODES {
            parse(&["hunt", name]).expect("a listed mode parses");
        }
    }

    #[test]
    fn a_retired_verb_does_not_parse() {
        parse(&["bugs"]).expect_err("`bugs` was renamed to `resolve full`");
    }
}
