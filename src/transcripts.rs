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
// Two sources say which hrafnar runs a session started, and they differ in
// what they prove.
//
// hrafnar's records (`hrafnar man tree`). A `hrafnar` command inside a session
// hrafnar launched is relayed and stamped by the launching hrafnar, so the
// record of the child names its parent run; the session cannot invent or hide
// one. Only sessions hrafnar launched have records, so a Claude Code
// orchestrator and its Agent-tool subagents never do. The record is read through
// `hrafnar sessions --json`, its published interface, never its files. The walk
// is by run, not by session: a session reached by a later message from another
// job has turns that belong to that job, so expanding it by session would
// import them. Each run is asked for once; one with several parents is shown
// under each, and only a run already open on the path above is cut short.
// An invocation hrafnar recorded in its audit log only is an attempt that may
// never have run in the session it names, so it confirms nothing.
//
// Transcript text. hrafnar prints `--- <harness> ---` and `session: <ID>` above
// every run's response, and those two lines in a transcript's messages are the
// only link from a session hrafnar never launched to the runs it started. A
// steered agent can print a forged pair, so each one is shown with its
// evidence: confirmed by an edge in the main session's record (and then shown
// as a reference to where the record puts it, since the record cannot say which
// subagent made the call), known to hrafnar but unconfirmed (its whole history
// shown, labelled as such, because the text names a session and not a run), or
// unknown to hrafnar.
//
// The main session's own transcript, `<project slug>/<session>.jsonl`, is
// scanned too. Text runs a subagent already accounts for are not repeated
// under it, since its transcript sees them again in the subagent's report.

use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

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
    /// hrafnar sessions named in the transcript's text, as (harness, ID).
    sessions: Vec<(String, String)>,
    /// What the records say of each of `sessions`, parallel to it.
    evidence: Vec<Evidence>,
    /// The main session's own record: the runs its invocations started.
    record: Option<Vec<Run>>,
    /// Runs of the main session's record hrafnar names but has no row for:
    /// branches a confirming edge could hide in.
    gaps: usize,
}

/// What hrafnar's records say of a session named in transcript text.
#[derive(Debug, PartialEq)]
enum Evidence {
    /// A child of the main session's recorded tree, by these runs, each with
    /// the run that started it.
    Recorded(Vec<(String, String)>),
    /// hrafnar has the session, but no recorded edge confirms the mention:
    /// its whole history, since the text cannot say which run it meant.
    Unconfirmed(Vec<Run>),
    /// hrafnar has no record of the session.
    NoRecord,
    /// hrafnar could not be asked.
    Unavailable,
}

/// One recorded invocation and the runs it started.
#[derive(Debug, PartialEq)]
struct Run {
    run_id: String,
    /// The session the run ran in, or asked to; None when it has none.
    session: Option<String>,
    harness: String,
    kind: Option<String>,
    /// Recorded in hrafnar's audit log only: an attempt, not a turn.
    audit: bool,
    /// Recorded in the session log, `source = "session_log"`: a turn that
    /// ran. Only such a run confirms a mention; an unknown source does not.
    logged: bool,
    /// The run is already open on the path above it.
    cycle: bool,
    /// The parent names the run but no row for it was written.
    unrecorded: bool,
    children: Vec<Run>,
}

/// A question for hrafnar's records.
#[derive(Debug, Clone, Copy)]
pub enum Ask<'a> {
    Session(&'a str),
    Run(&'a str),
}

/// hrafnar's answer.
#[derive(Debug)]
pub enum Found {
    Record(Value),
    Absent,
    Unavailable,
}

/// The records, behind a trait so tests answer without a hrafnar.
pub trait Records {
    fn ask(&mut self, ask: Ask) -> Result<Found>;
    /// Whether the records can be asked at all.
    fn available(&self) -> bool;
}

/// The installed `hrafnar`.
#[derive(Default)]
struct Hrafnar {
    missing: bool,
}

impl Records for Hrafnar {
    fn available(&self) -> bool {
        !self.missing
    }

    fn ask(&mut self, ask: Ask) -> Result<Found> {
        if self.missing {
            return Ok(Found::Unavailable);
        }
        let (args, absent, key, id) = match ask {
            Ask::Session(id) => (
                vec![
                    "sessions".to_string(),
                    "--json".to_string(),
                    "--".to_string(),
                    id.to_string(),
                ],
                format!("Error: no record of session {id} on this host"),
                "session_id",
                id,
            ),
            Ask::Run(id) => (
                vec![
                    "sessions".to_string(),
                    "--json".to_string(),
                    format!("--run={id}"),
                ],
                format!("Error: no recorded run {id}"),
                "run_id",
                id,
            ),
        };
        let out = match Command::new("hrafnar").args(&args).output() {
            Ok(out) => out,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.missing = true;
                eprintln!("transcripts: hrafnar not found; runs come from transcript text only");
                return Ok(Found::Unavailable);
            }
            Err(e) => return Err(e).context("running hrafnar"),
        };
        let stderr = String::from_utf8_lossy(&out.stderr);
        if out.status.success() {
            // hrafnar warns of records it skipped and still answers; the
            // answer may be partial, so the warning stays visible.
            for line in stderr.lines() {
                eprintln!("{line}");
            }
            let v: Value = serde_json::from_slice(&out.stdout)
                .with_context(|| format!("parsing hrafnar's record of {id}"))?;
            // A bare ID that names only a run answers with the run.
            if v.get(key).and_then(Value::as_str) != Some(id) {
                bail!("hrafnar answered {id} with a record whose `{key}` is not {id}");
            }
            return Ok(Found::Record(v));
        }
        let lines: Vec<&str> = stderr.lines().collect();
        if out.status.code() == Some(1)
            && let Some(at) = lines.iter().position(|l| *l == absent)
        {
            // Warnings hrafnar printed before the diagnostic stay visible.
            for line in &lines[..at] {
                eprintln!("{line}");
            }
            return Ok(Found::Absent);
        }
        bail!("hrafnar sessions {id}: {}", stderr.trim());
    }
}

pub fn run(query: &Query) -> Result<()> {
    let agents = collect(
        &claude_dir()?.join("projects"),
        query,
        &mut Hrafnar::default(),
    )?;
    if query.grep.is_none() {
        for agent in &agents {
            print_agent(agent);
        }
    }
    Ok(())
}

/// The main session and its subagents under `projects`, scanned, their runs
/// weighed against hrafnar's records, sorted by start; with a grep, hits are
/// printed during the scan.
fn collect(projects: &Path, query: &Query, records: &mut dyn Records) -> Result<Vec<Agent>> {
    check_session_id(&query.session)?;
    // A grep reads local transcripts only; it never needs, or waits on, the
    // records.
    let mut walk = Walk {
        records,
        cache: HashMap::new(),
    };
    let located = locate(projects, &query.session)?;
    let mut agents = Vec::new();
    if let Some(dir) = located.as_ref().and_then(|l| l.subagents.as_ref()) {
        agents = subagents(dir, query)?;
    }
    // An item filter that selects nothing fails before hrafnar is asked.
    if !query.items.is_empty() && agents.is_empty() {
        bail!("no subagent of session {} matches", query.session);
    }
    for agent in &mut agents {
        scan(agent, query.grep.as_deref())?;
    }
    let record = match query.grep {
        Some(_) => None,
        None => walk.session(&query.session)?,
    };
    // A session hrafnar launched on another harness has no Claude transcripts;
    // its record alone is the answer.
    let found = match (located, &record) {
        (Some(found), _) => found,
        (None, Some(_)) => Located {
            main: None,
            subagents: None,
        },
        (None, None) => bail!("no session {} under {}", query.session, projects.display()),
    };
    let mut main = Agent {
        handle: "main".to_string(),
        is_main: true,
        transcript: found.main.clone().unwrap_or_default(),
        description: format!("session {}", query.session),
        model: None,
        finished: false,
        start: None,
        end: None,
        unreadable: 0,
        sessions: Vec::new(),
        evidence: Vec::new(),
        record: None,
        gaps: 0,
    };
    // The main session carries no launch description, so an item filter never
    // selects it, and its transcript is not read.
    let with_main = query.items.is_empty();
    if with_main && found.main.is_some() {
        scan(&mut main, query.grep.as_deref())?;
    }
    main.sessions
        .retain(|s| !agents.iter().any(|a| a.sessions.contains(s)));
    let tree = record.as_deref().unwrap_or(&[]);
    // The record already shows what the main transcript mentions of it.
    main.sessions
        .retain(|(harness, id)| recorded_at(tree, harness, id).is_empty());
    let gaps = unrecorded(tree);
    if query.grep.is_none() {
        for agent in agents.iter_mut().chain(std::iter::once(&mut main)) {
            agent.gaps = gaps;
            for (harness, id) in &agent.sessions {
                let at = recorded_at(tree, harness, id);
                let evidence = if !at.is_empty() {
                    Evidence::Recorded(at)
                } else {
                    match walk.session(id)? {
                        Some(history) => Evidence::Unconfirmed(history),
                        None if walk.records.available() => Evidence::NoRecord,
                        None => Evidence::Unavailable,
                    }
                };
                agent.evidence.push(evidence);
            }
        }
    }
    main.record = record;
    // A root hrafnar knows is shown even with nothing nested, so the answer
    // says so rather than that the session is unknown.
    let shown = main.record.is_some()
        || !main.sessions.is_empty()
        || (query.grep.is_some() && found.main.is_some());
    if with_main && shown {
        agents.push(main);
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
            evidence: Vec::new(),
            record: None,
            gaps: 0,
        });
    }
    Ok(agents)
}

/// The walk through hrafnar's records. Each run is asked for once; a run with
/// several parents is shown under each, and only a run already open on the
/// path from the root is cut short, as a cycle.
struct Walk<'a> {
    records: &'a mut dyn Records,
    cache: HashMap<String, Option<Value>>,
}

impl Walk<'_> {
    /// A session's record as a tree: one node per invocation of the session,
    /// each holding the runs it started. None when hrafnar has no record or
    /// cannot be asked.
    fn session(&mut self, id: &str) -> Result<Option<Vec<Run>>> {
        let v = match self.records.ask(Ask::Session(id))? {
            Found::Record(v) => v,
            Found::Absent | Found::Unavailable => return Ok(None),
        };
        let harness = str_field(&v, "harness", "session record")?;
        let Some(invocations) = v.get("invocations").and_then(Value::as_array) else {
            bail!("hrafnar's record of session {id} has no `invocations`");
        };
        let mut out = Vec::new();
        for inv in invocations {
            let run_id = str_field(inv, "run_id", "invocation")?;
            let mut path = vec![run_id.clone()];
            let children = self.children(inv, &mut path)?;
            let source = opt_field(inv, "source")?;
            out.push(Run {
                run_id,
                session: Some(id.to_string()),
                harness: harness.clone(),
                kind: opt_field(inv, "kind")?,
                audit: source.as_deref() == Some("audit"),
                logged: source.as_deref() == Some("session_log"),
                cycle: false,
                unrecorded: false,
                children,
            });
        }
        Ok(Some(out))
    }

    /// The `children` of an invocation or a run record, expanded. `path` holds
    /// the runs open from the root down to this one.
    fn children(&mut self, record: &Value, path: &mut Vec<String>) -> Result<Vec<Run>> {
        let Some(list) = record.get("children").and_then(Value::as_array) else {
            bail!("hrafnar's record has no `children`");
        };
        let mut out = Vec::new();
        for child in list {
            let run_id = str_field(child, "run_id", "child record")?;
            let session = match child.get("session") {
                Some(Value::String(s)) => Some(s.clone()),
                Some(Value::Null) => None,
                _ => bail!("hrafnar's child record {run_id} has no `session`"),
            };
            let source = opt_field(child, "source")?;
            let mut run = Run {
                harness: str_field(child, "harness", "child record")?,
                kind: opt_field(child, "kind")?,
                audit: source.as_deref() == Some("audit"),
                logged: source.as_deref() == Some("session_log"),
                cycle: path.contains(&run_id),
                unrecorded: false,
                children: Vec::new(),
                run_id,
                session,
            };
            if !run.cycle {
                match self.run(&run.run_id)? {
                    Some(v) => {
                        path.push(run.run_id.clone());
                        run.children = self.children(&v, path)?;
                        path.pop();
                    }
                    None => run.unrecorded = true,
                }
            }
            out.push(run);
        }
        Ok(out)
    }

    fn run(&mut self, id: &str) -> Result<Option<Value>> {
        if let Some(v) = self.cache.get(id) {
            return Ok(v.clone());
        }
        let v = match self.records.ask(Ask::Run(id))? {
            Found::Record(v) => Some(v),
            Found::Absent | Found::Unavailable => None,
        };
        self.cache.insert(id.to_string(), v.clone());
        Ok(v)
    }
}

fn str_field(v: &Value, key: &str, what: &str) -> Result<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .with_context(|| format!("hrafnar's {what} has no `{key}`"))
}

/// A field hrafnar publishes as a string or null.
fn opt_field(v: &Value, key: &str) -> Result<Option<String>> {
    match v.get(key) {
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(Value::Null) | None => Ok(None),
        Some(other) => bail!("hrafnar's `{key}` is {other}, not a string"),
    }
}

/// How many runs of `tree` hrafnar names but could not expand.
fn unrecorded(tree: &[Run]) -> usize {
    tree.iter()
        .map(|r| usize::from(r.unrecorded) + unrecorded(&r.children))
        .sum()
}

/// Every run below the root's invocations that ran in session `id` on
/// `harness` and is in the session log, as (run, the run that started it). An
/// audit-only attempt names a session it only asked for, and a run of unknown
/// source proves no more, so neither confirms anything.
fn recorded_at(tree: &[Run], harness: &str, id: &str) -> Vec<(String, String)> {
    fn walk(runs: &[Run], parent: &str, harness: &str, id: &str, out: &mut Vec<(String, String)>) {
        for r in runs {
            if r.session.as_deref() == Some(id) && r.harness == harness && r.logged {
                out.push((r.run_id.clone(), parent.to_string()));
            }
            walk(&r.children, &r.run_id, harness, id, out);
        }
    }
    let mut out = Vec::new();
    for inv in tree {
        walk(&inv.children, &inv.run_id, harness, id, &mut out);
    }
    out
}

fn claude_dir() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("CLAUDE_CONFIG_DIR") {
        return Ok(dir.into());
    }
    let home = std::env::var_os("HOME").context("HOME is not set")?;
    Ok(PathBuf::from(home).join(".claude"))
}

/// Where a session's transcripts live: its own, and its subagents' directory.
struct Located {
    main: Option<PathBuf>,
    subagents: Option<PathBuf>,
}

/// The session's transcripts, found under whichever project holds them, so the
/// caller need not know the harness's project slug. None when no project holds
/// any; a session under several, or a folder that cannot be read, is an error.
fn locate(projects: &Path, session: &str) -> Result<Option<Located>> {
    check_session_id(session)?;
    let mut found = Vec::new();
    let entries = match fs::read_dir(projects) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("reading {}", projects.display())),
    };
    for entry in entries {
        let project = entry?.path();
        let main = project.join(format!("{session}.jsonl"));
        let subagents = project.join(session).join("subagents");
        let located = Located {
            main: exists(&main, false)?.then_some(main),
            subagents: exists(&subagents, true)?.then_some(subagents),
        };
        if located.main.is_some() || located.subagents.is_some() {
            found.push((project, located));
        }
    }
    if found.len() > 1 {
        let projects: Vec<_> = found.iter().map(|(p, _)| p).collect();
        bail!("session {session} found under several projects: {projects:?}");
    }
    Ok(found.pop().map(|(_, located)| located))
}

/// Whether `path` is a directory (or with `dir` false, a file); only its
/// absence is false, so a path that cannot be inspected is an error.
fn exists(path: &Path, dir: bool) -> Result<bool> {
    match fs::metadata(path) {
        Ok(m) => Ok(if dir { m.is_dir() } else { m.is_file() }),
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(false)
        }
        Err(e) => Err(e).with_context(|| format!("inspecting {}", path.display())),
    }
}

/// A session ID names a file and goes to hrafnar as an argument, so it may not
/// reach outside the projects folder or read as an option.
fn check_session_id(session: &str) -> Result<()> {
    if session.is_empty()
        || session.contains(['/', '\\'])
        || session.starts_with('.')
        || session.starts_with('-')
    {
        bail!("transcripts: `{session}` is not a session ID");
    }
    Ok(())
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
        let plausible = id.starts_with(|c: char| c.is_ascii_alphanumeric())
            && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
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
    if !agent.transcript.as_os_str().is_empty() {
        println!("  transcript: {}", agent.transcript.display());
    }
    if agent.unreadable > 0 {
        println!("  unreadable lines: {}", agent.unreadable);
    }
    if let Some(record) = &agent.record {
        println!("  recorded by hrafnar:");
        print_invocations(record, 4);
    }
    for ((harness, id), evidence) in agent.sessions.iter().zip(&agent.evidence) {
        println!("  {harness} session: {id}  (hrafnar sessions {id})");
        match evidence {
            Evidence::Recorded(at) => {
                for (run, parent) in at {
                    println!(
                        "    named here; recorded in the main session's tree as run {run}, \
                         started by run {parent}"
                    );
                }
            }
            Evidence::Unconfirmed(history) => {
                println!("    named here only in text; no recorded edge confirms it");
                println!("    its session history, invocation unknown:");
                print_invocations(history, 6);
            }
            Evidence::NoRecord => {
                println!("    named here only in text; hrafnar has no record of it");
            }
            Evidence::Unavailable => {
                println!("    named here only in text; hrafnar could not be asked");
            }
        }
        if agent.gaps > 0 && !matches!(evidence, Evidence::Recorded(_)) {
            println!(
                "    no matching edge in the records available: {} run(s) of the main \
                 session's record could not be expanded and may hold one",
                agent.gaps
            );
        }
    }
    println!();
}

/// A session's invocations, each with the runs it started; an invocation that
/// started none is left out.
fn print_invocations(invocations: &[Run], indent: usize) {
    let pad = " ".repeat(indent);
    let mut any = false;
    for inv in invocations.iter().filter(|i| !i.children.is_empty()) {
        any = true;
        println!(
            "{pad}invocation {}  {}{}",
            inv.run_id,
            inv.kind.as_deref().unwrap_or("kind unknown"),
            if inv.audit { "  audit log only" } else { "" }
        );
        print_runs(&inv.children, indent + 2);
    }
    if !any {
        println!("{pad}(no nested runs)");
    }
}

fn print_runs(runs: &[Run], indent: usize) {
    for r in runs {
        let pad = " ".repeat(indent);
        let session = match &r.session {
            Some(s) => format!("session: {s}"),
            None => "no session".to_string(),
        };
        let mut notes = Vec::new();
        notes.push(r.kind.as_deref().unwrap_or("kind unknown"));
        if r.audit {
            notes.push("audit log only");
        }
        if r.cycle {
            notes.push("cycle, open above");
        }
        if r.unrecorded {
            notes.push("not recorded");
        }
        println!(
            "{pad}{} {session}  run {}  {}  (hrafnar sessions --run={})",
            r.harness,
            r.run_id,
            notes.join(", "),
            r.run_id
        );
        print_runs(&r.children, indent + 2);
    }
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

    /// Records held in memory: session and run objects by ID.
    #[derive(Default)]
    struct Fake {
        sessions: Vec<(String, Value)>,
        runs: Vec<(String, Value)>,
    }

    impl Records for Fake {
        fn available(&self) -> bool {
            true
        }

        fn ask(&mut self, ask: Ask) -> Result<Found> {
            let (list, id) = match ask {
                Ask::Session(id) => (&self.sessions, id),
                Ask::Run(id) => (&self.runs, id),
            };
            Ok(list
                .iter()
                .find(|(k, _)| k == id)
                .map_or(Found::Absent, |(_, v)| Found::Record(v.clone())))
        }
    }

    fn child(run: &str, session: Option<&str>) -> Value {
        serde_json::json!({
            "run_id": run, "session": session, "harness": "codex",
            "kind": "run", "source": "session_log",
        })
    }

    impl Fake {
        fn session(mut self, id: &str, children: Vec<Value>) -> Self {
            let v = serde_json::json!({
                "session_id": id,
                "harness": "claude",
                "invocations": [{
                    "run_id": format!("{id}-inv"), "kind": "run",
                    "source": "session_log", "children": Value::Array(children),
                }],
            });
            self.sessions.push((id.to_string(), v));
            self
        }

        fn run(mut self, id: &str, children: Vec<Value>) -> Self {
            let v = serde_json::json!({"run_id": id, "children": Value::Array(children)});
            self.runs.push((id.to_string(), v));
            self
        }
    }

    fn none() -> Fake {
        Fake::default()
    }

    /// A recorded root shows its tree run by run, nested runs included; a
    /// subagent naming a recorded session gets a reference to where the
    /// record puts it, and the main transcript does not repeat it.
    #[test]
    fn a_recorded_root_walks_its_runs() {
        let projects = fixture("recorded");
        let sub = projects.join("proj/s1/subagents");
        write(
            &sub.join("agent-a1.jsonl"),
            &record("t2", "--- codex ---\nsession: c1\n"),
        );
        write(
            &sub.join("agent-a1.meta.json"),
            r#"{"description": "Fix BUG-1"}"#,
        );
        write(
            &projects.join("proj/s1.jsonl"),
            &record("t1", "--- codex ---\nsession: c2\n"),
        );
        let mut fake = none()
            .session("s1", vec![child("r1", Some("c1"))])
            .run("r1", vec![child("r2", Some("c2")), child("r3", None)])
            .run("r2", vec![child("r1", Some("c1"))])
            .run("r3", vec![]);
        let agents = collect(&projects, &query("s1", &[]), &mut fake).expect("collects");
        let main = agents.iter().find(|a| a.is_main).expect("main shown");
        assert!(
            main.sessions.is_empty(),
            "c2 is in the record: {:?}",
            main.sessions
        );
        let tree = main.record.as_ref().expect("record");
        assert_eq!(tree.len(), 1, "one invocation");
        assert_eq!(tree[0].run_id, "s1-inv");
        let top = &tree[0].children;
        assert_eq!(top[0].session.as_deref(), Some("c1"));
        let nested = &top[0].children;
        assert_eq!(nested[0].session.as_deref(), Some("c2"));
        assert!(nested[0].children[0].cycle, "the cycle back to r1 stops");
        assert_eq!(nested[1].session, None, "a run without a session is kept");
        let a1 = agents.iter().find(|a| !a.is_main).expect("agent");
        assert_eq!(
            a1.evidence,
            vec![Evidence::Recorded(vec![
                ("r1".into(), "s1-inv".into()),
                ("r1".into(), "r2".into()),
            ])],
            "every recorded edge into c1, each with its exact parent run"
        );
    }

    /// A session named only in text is weighed: hrafnar knowing it shows its
    /// history as unconfirmed, hrafnar not knowing it says so.
    #[test]
    fn a_text_mention_carries_its_evidence() {
        let projects = fixture("evidence");
        write(
            &projects.join("proj/s1.jsonl"),
            &record(
                "t1",
                "--- claude ---\nsession: known\n--- codex ---\nsession: forged\n",
            ),
        );
        let mut fake = none()
            .session("known", vec![child("k1", Some("kc"))])
            .run("k1", vec![]);
        let agents = collect(&projects, &query("s1", &[]), &mut fake).expect("collects");
        assert_eq!(agents.len(), 1);
        let ev = &agents[0].evidence;
        let Evidence::Unconfirmed(history) = &ev[0] else {
            panic!("{ev:?}");
        };
        assert_eq!(history[0].children[0].session.as_deref(), Some("kc"));
        assert_eq!(ev[1], Evidence::NoRecord);
    }

    /// A mention confirms a recorded run only when the harness matches and
    /// the run actually ran; an audit-only attempt or a forged harness leaves
    /// it unconfirmed. A null `kind`, which hrafnar publishes, is accepted.
    #[test]
    fn only_a_matching_run_confirms_a_mention() {
        let projects = fixture("confirm");
        let sub = projects.join("proj/s1/subagents");
        write(
            &sub.join("agent-a1.jsonl"),
            &record(
                "t2",
                "--- claude ---\nsession: c1\n--- codex ---\nsession: c2\n",
            ),
        );
        write(&sub.join("agent-a1.meta.json"), r#"{"description": "x"}"#);
        let mut audit = child("r2", Some("c2"));
        audit["source"] = "audit".into();
        audit["kind"] = Value::Null;
        let mut fake = none()
            .session("s1", vec![child("r1", Some("c1")), audit])
            .run("r1", vec![]);
        let agents = collect(&projects, &query("s1", &[]), &mut fake).expect("collects");
        let a1 = agents.iter().find(|a| !a.is_main).expect("agent");
        assert_eq!(
            a1.evidence,
            vec![Evidence::NoRecord, Evidence::NoRecord],
            "c1 is codex, not claude; c2 was only attempted"
        );
        assert_eq!(
            a1.gaps, 1,
            "the attempt has no run row, so the verdict is qualified"
        );
        let main = agents.iter().find(|a| a.is_main).expect("main");
        let audit = &main.record.as_ref().expect("record")[0].children[1];
        assert!(audit.audit && audit.unrecorded && audit.kind.is_none());
    }

    /// A grep reads local transcripts only, and with an item filter not the
    /// main transcript.
    #[test]
    fn grep_never_asks_hrafnar() {
        struct Refuse;
        impl Records for Refuse {
            fn available(&self) -> bool {
                true
            }
            fn ask(&mut self, _: Ask) -> Result<Found> {
                bail!("asked")
            }
        }
        let projects = fixture("grep");
        write(
            &projects.join("proj/s1.jsonl"),
            &record("t1", "--- codex ---\nsession: c1\n"),
        );
        let mut q = query("s1", &[]);
        q.grep = Some("codex".into());
        collect(&projects, &q, &mut Refuse).expect("no lookup");
    }

    /// A session hrafnar launched on another harness has no Claude files; its
    /// record is enough.
    #[test]
    fn a_recorded_root_needs_no_claude_files() {
        let projects = fixture("record-only");
        let mut fake = none()
            .session("cx", vec![child("r1", Some("c1"))])
            .run("r1", vec![]);
        let agents = collect(&projects, &query("cx", &[]), &mut fake).expect("collects");
        assert_eq!(agents.len(), 1);
        assert!(agents[0].record.as_ref().is_some_and(|r| r.len() == 1));
        collect(&projects, &query("-x", &[]), &mut none()).expect_err("reads as an option");
        // No Claude projects folder at all is absence, not an error.
        let gone = projects.join("no-such-dir");
        let mut fake = none().session("cx", vec![]);
        let agents = collect(&gone, &query("cx", &[]), &mut fake).expect("record alone");
        assert_eq!(
            agents.len(),
            1,
            "a known root with nothing nested is still shown"
        );
    }

    #[test]
    fn a_session_without_subagents_lists_its_own_hrafnar_runs() {
        let projects = fixture("main-only");
        write(
            &projects.join("proj/s1.jsonl"),
            &record("t1", "--- codex ---\nsession: nested-1\n"),
        );
        let agents = collect(&projects, &query("s1", &[]), &mut none()).expect("collects");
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
        let err = collect(&projects, &query("s1", &[]), &mut none()).expect_err("nothing to list");
        assert!(err.to_string().contains("no subagents"), "{err}");
        let err = collect(&projects, &query("absent", &[]), &mut none()).expect_err("no session");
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
        let agents = collect(&projects, &query("s1", &[]), &mut none()).expect("collects");
        assert_eq!(agents.len(), 2);
        assert!(agents[0].is_main, "sorted by start");
        assert_eq!(sessions(&agents[0]), vec!["by-main"]);
        assert_eq!(sessions(&agents[1]), vec!["by-agent"]);
        let agents = collect(&projects, &query("s1", &["BUG-1"]), &mut none()).expect("collects");
        assert_eq!(agents.len(), 1, "an item filter leaves main out");
        assert!(!agents[0].is_main);
    }

    #[test]
    fn a_meta_file_without_a_description_fails() {
        let projects = fixture("bad-meta");
        let sub = projects.join("proj/s1/subagents");
        write(&sub.join("agent-a1.jsonl"), &record("t1", "hi"));
        write(&sub.join("agent-a1.meta.json"), r#"{"model": "x"}"#);
        let err = collect(&projects, &query("s1", &[]), &mut none()).expect_err("no description");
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
