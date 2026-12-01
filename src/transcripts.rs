// `orchestrate transcripts`: find the subagents a Claude Code session launched,
// and the hrafnar sessions each of them ran, so an agent auditing a session's
// work can reach the transcripts behind it without anyone recording handles or
// codex IDs by hand.
//
// The harness keeps a session's subagents under
// `<claude dir>/projects/<project slug>/<session>/subagents/`, one
// `agent-<handle>.jsonl` transcript and one `agent-<handle>.meta.json` beside
// it. The meta file carries the launch description, the model and, once the
// agent is done, `finished: true`. These layouts are the harness's internals,
// not a published format, so a meta file without the fields read here fails the
// command rather than being guessed at.
//
// hrafnar prints `--- <harness> ---` and then `session: <ID>` above every run's
// response. Those two lines inside a transcript's messages are how a spar
// partner is found; `hrafnar sessions <ID>` then gives its transcript path.
// The main session's own transcript, `<project slug>/<session>.jsonl`, is
// scanned too, so a session that ran hrafnar itself - one hrafnar launched, say,
// with no subagents of its own - lists those runs. Runs a subagent already
// accounts for are not repeated under the main session, whose transcript sees
// them again in the subagent's report.
//
// Parsing message text is a stopgap: a steered agent can print a forged header
// and session line, and this attributes it. Once hrafnar records the parent of
// each nested run, walking those records replaces the text scan.

use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// Bytes of context printed either side of a `--grep` hit.
const GREP_CONTEXT: usize = 160;

/// What one `orchestrate transcripts` invocation asks for.
#[derive(Debug, PartialEq, Eq)]
pub struct Query {
    /// The main session's ID.
    pub session: String,
    /// Item IDs; when present, only subagents whose description names one.
    pub items: Vec<String>,
    /// A plain substring to search the selected transcripts' messages for.
    pub grep: Option<String>,
}

/// `SESSION [ITEM...] [--grep PATTERN]`.
pub fn parse(args: &[&str]) -> Result<Query> {
    let mut session = None;
    let mut items = Vec::new();
    let mut grep = None;
    let mut it = args.iter();
    while let Some(&arg) = it.next() {
        match arg {
            "--grep" => {
                let Some(&pattern) = it.next() else {
                    bail!("transcripts: --grep needs a PATTERN");
                };
                if grep.replace(pattern.to_string()).is_some() {
                    bail!("transcripts: --grep given twice");
                }
            }
            s if s.starts_with('-') => bail!("transcripts: unknown option: {s}"),
            s if session.is_none() => session = Some(s.to_string()),
            s => items.push(s.to_string()),
        }
    }
    let Some(session) = session else {
        bail!("usage: orchestrate transcripts SESSION [ITEM...] [--grep PATTERN]");
    };
    Ok(Query {
        session,
        items,
        grep,
    })
}

/// One subagent, as its meta file and transcript describe it.
#[derive(Debug)]
struct Agent {
    handle: String,
    /// The main session's own transcript rather than a subagent's.
    is_main: bool,
    transcript: PathBuf,
    description: String,
    model: Option<String>,
    finished: bool,
    start: Option<String>,
    end: Option<String>,
    unreadable: usize,
    sessions: Vec<(String, String)>,
}

pub fn run(query: &Query) -> Result<()> {
    let agents = collect(&claude_dir()?.join("projects"), query)?;
    if query.grep.is_none() {
        for agent in &agents {
            print_agent(agent);
        }
    }
    Ok(())
}

/// The main session and its subagents under `projects`, scanned and sorted by
/// start; with a grep, hits are printed during the scan.
fn collect(projects: &Path, query: &Query) -> Result<Vec<Agent>> {
    let found = locate(projects, &query.session)?;
    let mut agents = Vec::new();
    if let Some(dir) = &found.subagents {
        agents = subagents(dir, query)?;
        for agent in &mut agents {
            scan(agent, query.grep.as_deref())?;
        }
    }
    // The main session carries no launch description, so an item filter never
    // selects it.
    if let (Some(transcript), true) = (&found.main, query.items.is_empty()) {
        let mut main = Agent {
            handle: "main".to_string(),
            is_main: true,
            transcript: transcript.clone(),
            description: format!("session {}", query.session),
            model: None,
            finished: false,
            start: None,
            end: None,
            unreadable: 0,
            sessions: Vec::new(),
        };
        scan(&mut main, query.grep.as_deref())?;
        main.sessions
            .retain(|s| !agents.iter().any(|a| a.sessions.contains(s)));
        if !main.sessions.is_empty() || query.grep.is_some() {
            agents.push(main);
        }
    }
    if agents.is_empty() {
        if query.items.is_empty() {
            bail!(
                "session {} has no subagents and ran no hrafnar session",
                query.session
            );
        }
        bail!("no subagent of session {} matches", query.session);
    }
    agents.sort_by(|a, b| a.start.cmp(&b.start));
    Ok(agents)
}

/// Every subagent in `dir` with a meta file, narrowed to `query.items`.
fn subagents(dir: &Path, query: &Query) -> Result<Vec<Agent>> {
    let mut agents = Vec::new();
    for (handle, transcript) in transcripts_in(dir)? {
        let Some((description, model, finished)) = read_meta(dir, &handle)? else {
            continue;
        };
        if !query.items.is_empty() && !names_an_item(&description, &query.items) {
            continue;
        }
        agents.push(Agent {
            handle,
            is_main: false,
            transcript,
            description,
            model,
            finished,
            start: None,
            end: None,
            unreadable: 0,
            sessions: Vec::new(),
        });
    }
    Ok(agents)
}

fn claude_dir() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("CLAUDE_CONFIG_DIR") {
        return Ok(dir.into());
    }
    let home = std::env::var_os("HOME").context("HOME is not set")?;
    Ok(PathBuf::from(home).join(".claude"))
}

/// Where a session's transcripts live: its own, and its subagents' directory.
/// At least one is present.
struct Located {
    main: Option<PathBuf>,
    subagents: Option<PathBuf>,
}

/// The session's transcripts, found under whichever project holds them, so the
/// caller need not know the harness's project slug.
fn locate(projects: &Path, session: &str) -> Result<Located> {
    if session.is_empty() || session.contains(['/', '\\']) || session.starts_with('.') {
        bail!("transcripts: `{session}` is not a session ID");
    }
    let mut found = Vec::new();
    let entries =
        fs::read_dir(projects).with_context(|| format!("reading {}", projects.display()))?;
    for entry in entries {
        let project = entry?.path();
        let main = project.join(format!("{session}.jsonl"));
        let subagents = project.join(session).join("subagents");
        let located = Located {
            main: main.is_file().then_some(main),
            subagents: subagents.is_dir().then_some(subagents),
        };
        if located.main.is_some() || located.subagents.is_some() {
            found.push((project, located));
        }
    }
    if found.len() > 1 {
        let projects: Vec<_> = found.iter().map(|(p, _)| p).collect();
        bail!("session {session} found under several projects: {projects:?}");
    }
    let Some((_, located)) = found.pop() else {
        bail!("no session {session} under {}", projects.display());
    };
    Ok(located)
}

/// Every `agent-<handle>.jsonl` in `dir`, by handle.
fn transcripts_in(dir: &Path) -> Result<Vec<(String, PathBuf)>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if let Some(handle) = name
            .strip_prefix("agent-")
            .and_then(|n| n.strip_suffix(".jsonl"))
        {
            out.push((handle.to_string(), path.clone()));
        }
    }
    Ok(out)
}

/// Description, model and finished state from the handle's meta file. A
/// transcript whose meta file has not been written yet is skipped: the harness
/// writes the transcript first, so a just-launched agent has none.
fn read_meta(dir: &Path, handle: &str) -> Result<Option<(String, Option<String>, bool)>> {
    let path = dir.join(format!("agent-{handle}.meta.json"));
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    let meta: Value =
        serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    let Some(description) = meta.get("description").and_then(Value::as_str) else {
        bail!("{} has no `description`", path.display());
    };
    let model = meta
        .get("model")
        .and_then(Value::as_str)
        .map(str::to_string);
    let finished = meta.get("finished").and_then(Value::as_bool) == Some(true);
    Ok(Some((description.to_string(), model, finished)))
}

/// Whether a launch description names one of `items`: a word of it equals an
/// item, or a `+`-joined merged item contains it, so `FMT-016` finds the
/// launch described as covering `FMT-016+FMT-017`.
fn names_an_item(description: &str, items: &[String]) -> bool {
    description.split_whitespace().any(|word| {
        items
            .iter()
            .any(|item| word == item || word.split('+').any(|part| part == item))
    })
}

/// Read the transcript once: its first and last timestamps, the hrafnar
/// sessions it ran, and, with `grep`, every message hit, printed as it is met.
fn scan(agent: &mut Agent, grep: Option<&str>) -> Result<()> {
    let text = fs::read_to_string(&agent.transcript)
        .with_context(|| format!("reading {}", agent.transcript.display()))?;
    if grep.is_some() {
        println!("{}  {}", agent.handle, agent.description);
    }
    for line in text.lines() {
        let Ok(record) = serde_json::from_str::<Value>(line) else {
            agent.unreadable += 1;
            continue;
        };
        if let Some(ts) = record.get("timestamp").and_then(Value::as_str) {
            if agent.start.is_none() {
                agent.start = Some(ts.to_string());
            }
            agent.end = Some(ts.to_string());
        }
        // Only `message`: the harness repeats a tool's output in
        // `toolUseResult`, which would double every hit.
        let Some(message) = record.get("message") else {
            continue;
        };
        let mut strings = Vec::new();
        strings_in(message, &mut strings);
        for s in &strings {
            hrafnar_sessions(s, &mut agent.sessions);
        }
        // A record without a timestamp is the harness's own copy - an injected
        // instruction file, or a repeat of a timestamped record - so grep
        // skips it rather than print every hit twice.
        if let (Some(pattern), Some(ts)) = (grep, record.get("timestamp").and_then(Value::as_str)) {
            let role = message
                .get("role")
                .and_then(Value::as_str)
                .unwrap_or("record");
            for s in &strings {
                for snippet in snippets(s, pattern) {
                    println!("  {ts} {role}: {snippet}");
                }
            }
        }
    }
    Ok(())
}

fn strings_in<'a>(value: &'a Value, out: &mut Vec<&'a str>) {
    match value {
        Value::String(s) => out.push(s),
        Value::Array(items) => items.iter().for_each(|v| strings_in(v, out)),
        Value::Object(map) => map.values().for_each(|v| strings_in(v, out)),
        _ => {}
    }
}

/// Every `--- <harness> ---` line followed by `session: <ID>` in `text`, added
/// to `out` once each. A line may carry the `N\t` prefix of a file read.
fn hrafnar_sessions(text: &str, out: &mut Vec<(String, String)>) {
    let lines: Vec<&str> = text.lines().map(strip_line_number).collect();
    for pair in lines.windows(2) {
        let Some(harness) = pair[0]
            .strip_prefix("--- ")
            .and_then(|l| l.strip_suffix(" ---"))
        else {
            continue;
        };
        let Some(id) = pair[1].strip_prefix("session: ").map(str::trim) else {
            continue;
        };
        let plausible = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        let entry = (harness.to_string(), id.to_string());
        if plausible && !out.contains(&entry) {
            out.push(entry);
        }
    }
}

fn strip_line_number(line: &str) -> &str {
    match line.split_once('\t') {
        Some((n, rest)) if !n.is_empty() && n.trim().chars().all(|c| c.is_ascii_digit()) => rest,
        _ => line,
    }
}

/// Each hit of `pattern` in `text` with context either side, on one line, hits
/// whose context overlaps reported once.
fn snippets(text: &str, pattern: &str) -> Vec<String> {
    let mut out = Vec::new();
    if pattern.is_empty() {
        return out;
    }
    let mut from = 0;
    while let Some(pos) = text[from..].find(pattern) {
        let hit = from + pos;
        let start = floor_boundary(text, hit.saturating_sub(GREP_CONTEXT));
        let end = ceil_boundary(text, hit + pattern.len() + GREP_CONTEXT);
        let lead = if start > 0 { "..." } else { "" };
        let tail = if end < text.len() { "..." } else { "" };
        out.push(format!(
            "{lead}{}{tail}",
            text[start..end].replace('\n', "\\n")
        ));
        from = end;
    }
    out
}

fn floor_boundary(text: &str, mut i: usize) -> usize {
    while !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn ceil_boundary(text: &str, i: usize) -> usize {
    let mut i = i.min(text.len());
    while !text.is_char_boundary(i) {
        i += 1;
    }
    i
}

fn print_agent(agent: &Agent) {
    println!("{}  {}", agent.handle, agent.description);
    // The main session has no meta file, so no state or model to report.
    if !agent.is_main {
        let state = if agent.finished {
            "finished"
        } else {
            "running, or not yet recorded as finished"
        };
        println!("  state: {state}");
        println!(
            "  model: {}",
            agent.model.as_deref().unwrap_or("not recorded")
        );
    }
    println!(
        "  time: {} .. {}",
        agent.start.as_deref().unwrap_or("?"),
        agent.end.as_deref().unwrap_or("?")
    );
    println!("  transcript: {}", agent.transcript.display());
    if agent.unreadable > 0 {
        println!("  unreadable lines: {}", agent.unreadable);
    }
    for (harness, id) in &agent.sessions {
        println!("  {harness} session: {id}  (hrafnar sessions {id})");
    }
    println!();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_session_items_and_grep() {
        let q = parse(&["abc", "BUG-1", "--grep", "L3", "BUG-2"]).expect("parses");
        assert_eq!(
            q,
            Query {
                session: "abc".into(),
                items: vec!["BUG-1".into(), "BUG-2".into()],
                grep: Some("L3".into()),
            }
        );
    }

    #[test]
    fn refuses_a_missing_session_and_a_dangling_grep() {
        parse(&[]).expect_err("no session");
        parse(&["abc", "--grep"]).expect_err("no pattern");
        parse(&["abc", "--bogus"]).expect_err("unknown option");
    }

    #[test]
    fn an_item_matches_a_word_or_a_merged_part() {
        let items = vec!["FMT-016".to_string()];
        assert!(names_an_item("Scout FMT-016+FMT-017 inventory", &items));
        assert!(names_an_item("Implement FMT-016 under spar", &items));
        assert!(!names_an_item("Implement FMT-0161 under spar", &items));
    }

    #[test]
    fn finds_each_hrafnar_session_once() {
        let mut out = Vec::new();
        let run = "harness: codex\n--- codex ---\nsession: 01a2-ff\nexit: 0\n";
        hrafnar_sessions(run, &mut out);
        hrafnar_sessions("6\t--- codex ---\n7\tsession: 01a2-ff\n", &mut out);
        hrafnar_sessions(
            "a `--- <harness> ---` header, then `session: <ID>`",
            &mut out,
        );
        hrafnar_sessions("--- claude ---\nsession: <ID>\n", &mut out);
        assert_eq!(out, vec![("codex".to_string(), "01a2-ff".to_string())]);
    }

    /// A fresh `projects` directory under the target dir, one per test.
    fn fixture(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/test-fixtures/transcripts")
            .join(name);
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clearing fixture");
        }
        fs::create_dir_all(dir.join("proj")).expect("creating fixture");
        dir
    }

    /// One JSONL record whose message text is `text`.
    fn record(ts: &str, text: &str) -> String {
        let r = serde_json::json!({
            "timestamp": ts,
            "message": {"role": "user", "content": [{"type": "text", "text": text}]},
        });
        format!("{r}\n")
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().expect("has parent")).expect("mkdir");
        fs::write(path, text).expect("write");
    }

    fn query(session: &str, items: &[&str]) -> Query {
        Query {
            session: session.into(),
            items: items.iter().map(ToString::to_string).collect(),
            grep: None,
        }
    }

    fn sessions(agent: &Agent) -> Vec<&str> {
        agent.sessions.iter().map(|(_, id)| id.as_str()).collect()
    }

    #[test]
    fn a_session_without_subagents_lists_its_own_hrafnar_runs() {
        let projects = fixture("main-only");
        write(
            &projects.join("proj/s1.jsonl"),
            &record("t1", "--- codex ---\nsession: nested-1\n"),
        );
        let agents = collect(&projects, &query("s1", &[])).expect("collects");
        assert_eq!(agents.len(), 1);
        assert!(agents[0].is_main);
        assert_eq!(sessions(&agents[0]), vec!["nested-1"]);
    }

    #[test]
    fn a_session_with_neither_fails_clearly() {
        let projects = fixture("neither");
        write(
            &projects.join("proj/s1.jsonl"),
            &record("t1", "nothing here"),
        );
        let err = collect(&projects, &query("s1", &[])).expect_err("nothing to list");
        assert!(err.to_string().contains("no subagents"), "{err}");
        let err = collect(&projects, &query("absent", &[])).expect_err("no session");
        assert!(err.to_string().contains("no session absent"), "{err}");
    }

    #[test]
    fn main_does_not_repeat_a_subagents_runs() {
        let projects = fixture("both");
        let sub = projects.join("proj/s1/subagents");
        write(
            &sub.join("agent-a1.jsonl"),
            &record("t2", "--- codex ---\nsession: by-agent\n"),
        );
        write(
            &sub.join("agent-a1.meta.json"),
            r#"{"description": "Fix BUG-1"}"#,
        );
        write(
            &projects.join("proj/s1.jsonl"),
            &format!(
                "{}{}",
                record("t1", "--- claude ---\nsession: by-main\n"),
                record("t3", "report:\n--- codex ---\nsession: by-agent\n"),
            ),
        );
        let agents = collect(&projects, &query("s1", &[])).expect("collects");
        assert_eq!(agents.len(), 2);
        assert!(agents[0].is_main, "sorted by start");
        assert_eq!(sessions(&agents[0]), vec!["by-main"]);
        assert_eq!(sessions(&agents[1]), vec!["by-agent"]);
        let agents = collect(&projects, &query("s1", &["BUG-1"])).expect("collects");
        assert_eq!(agents.len(), 1, "an item filter leaves main out");
        assert!(!agents[0].is_main);
    }

    #[test]
    fn a_meta_file_without_a_description_fails() {
        let projects = fixture("bad-meta");
        let sub = projects.join("proj/s1/subagents");
        write(&sub.join("agent-a1.jsonl"), &record("t1", "hi"));
        write(&sub.join("agent-a1.meta.json"), r#"{"model": "x"}"#);
        let err = collect(&projects, &query("s1", &[])).expect_err("no description");
        assert!(err.to_string().contains("description"), "{err}");
    }

    #[test]
    fn snippets_stay_on_char_boundaries_and_merge() {
        let text = format!("{}L3 and L3{}", "\u{e9}".repeat(200), "\n".repeat(3));
        let hits = snippets(&text, "L3");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert!(hits[0].starts_with("..."), "{hits:?}");
        assert!(hits[0].contains("\\n"), "{hits:?}");
    }
}
