// `orchestrate transcripts`: find the subagents Claude Code sessions launched,
// and the hrafnar runs each of them started, say what each concluded, search
// them, and read any one of them, so an agent auditing a session's work can
// reach the transcripts behind it without anyone recording handles or codex
// IDs by hand, and without Reading a JSONL of several megabytes.
//
// The harness keeps a session's subagents under
// `<claude dir>/projects/<project slug>/<session>/subagents/`, one
// `agent-<handle>.jsonl` transcript and one `agent-<handle>.meta.json` beside
// it. The meta file carries the launch description, the model and, once the
// agent is done, `finished: true`. These layouts are the harness's internals,
// not a published format, so a meta file without the fields read here fails the
// command rather than being guessed at. Transcripts are decoded in
// `transcripts/claude.rs`.
//
// Two sources say which hrafnar runs a session started, and they differ in
// what they prove.
//
// hrafnar's records (`transcripts/records.rs`). A `hrafnar` command inside a
// session hrafnar launched is relayed and stamped by the launching hrafnar, so
// the record of the child names its parent run; the session cannot invent or
// hide one. Only sessions hrafnar launched have records, so a Claude Code
// orchestrator and its Agent-tool subagents never do. hrafnar does keep which
// Claude Code session launched a run, but publishes that list only as text
// (hrafnar#55), so from a native Claude root the records are not reached.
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
//
// `--grep` reads local transcripts only and never asks hrafnar. `--grep
// --tree` also searches every session the root's record confirms, each once,
// whole: a session's transcript can hold turns of other jobs, so a hit there
// is evidence about the session, not about any one run. Only Claude Code
// transcripts are decoded here; a session on another harness is listed as not
// searched, with the reason, as is what could not be discovered, so a search
// that found nothing says where it did not look.

mod claude;
mod records;

use anyhow::{Context, Result, bail};
use claude::{Entry, Kind, Transcript, cut, snippets};
use records::{Hrafnar, Records, Run, Walk, opt_field, recorded_at, sessions_below, unrecorded};
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// Bytes of a first prompt shown in a summary.
const BRIEF_BYTES: usize = 300;
/// Bytes of a last text or a run's response shown in a summary.
const ANSWER_BYTES: usize = 500;
/// Bytes of a tool call's argument, and of a thinking block or tool result,
/// shown by `--show` without `--full`.
const CALL_BYTES: usize = 200;
const RESULT_BYTES: usize = 300;
/// Entries `--show` prints when not told how many.
const PAGE: usize = 50;

/// What one `orchestrate transcripts` invocation asks for.
#[derive(Debug, PartialEq, Eq)]
pub struct Query {
    /// The main sessions' IDs.
    pub sessions: Vec<String>,
    /// Item IDs; when present, only subagents whose description names one.
    pub items: Vec<String>,
    pub mode: Mode,
    pub json: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Mode {
    List,
    /// A plain substring; with `tree`, hrafnar's confirmed sessions too.
    Grep {
        pattern: String,
        tree: bool,
    },
    Show(Show),
}

/// `--show`: one transcript, a page of its entries.
#[derive(Debug, PartialEq, Eq)]
pub struct Show {
    /// A subagent of the session, by handle.
    pub agent: Option<String>,
    pub page: Page,
    /// Print entries whole.
    pub full: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Page {
    /// `limit` entries from the 1-based entry `from`.
    From {
        from: usize,
        limit: usize,
    },
    Tail(usize),
}

pub const USAGE: &str = "usage: orchestrate transcripts SESSION... [--item ID]... [--grep PATTERN [--tree]] [--json]
       orchestrate transcripts SESSION --show [--agent HANDLE] [--tail N | [--from N] [--limit N]] [--full] [--json]";

/// Flags given, before they are checked against each other.
#[derive(Default)]
struct Flags {
    sessions: Vec<String>,
    items: Vec<String>,
    grep: Option<String>,
    tree: bool,
    json: bool,
    show: bool,
    agent: Option<String>,
    tail: Option<usize>,
    from: Option<usize>,
    limit: Option<usize>,
    full: bool,
}

pub fn parse(args: &[&str]) -> Result<Query> {
    let f = flags(args)?;
    if f.sessions.is_empty() {
        bail!("{USAGE}");
    }
    let show_only =
        f.agent.is_some() || f.tail.is_some() || f.from.is_some() || f.limit.is_some() || f.full;
    if show_only && !f.show {
        bail!("transcripts: --agent, --tail, --from, --limit and --full need --show");
    }
    if f.tree && f.grep.is_none() {
        bail!("transcripts: --tree needs --grep");
    }
    if f.tree && !f.items.is_empty() {
        bail!(
            "transcripts: --tree takes no --item: hrafnar's record cannot say which subagent \
             started a run"
        );
    }
    let mode = if f.show {
        if f.sessions.len() > 1 || !f.items.is_empty() || f.grep.is_some() {
            bail!("transcripts: --show reads one SESSION and takes no --item or --grep");
        }
        let page = match (f.tail, f.from) {
            (Some(_), Some(_)) => bail!("transcripts: --tail and --from are exclusive"),
            (Some(_), None) if f.limit.is_some() => {
                bail!("transcripts: --limit goes with --from, not --tail")
            }
            (Some(n), None) => Page::Tail(n),
            (None, from) => Page::From {
                from: from.unwrap_or(1),
                limit: f.limit.unwrap_or(PAGE),
            },
        };
        Mode::Show(Show {
            agent: f.agent,
            page,
            full: f.full,
        })
    } else if let Some(pattern) = f.grep {
        Mode::Grep {
            pattern,
            tree: f.tree,
        }
    } else {
        Mode::List
    };
    Ok(Query {
        sessions: f.sessions,
        items: f.items,
        mode,
        json: f.json,
    })
}

fn flags(args: &[&str]) -> Result<Flags> {
    let mut f = Flags::default();
    let mut it = args.iter();
    while let Some(&arg) = it.next() {
        // A flag's value is taken as given, even one that reads as a flag:
        // `--grep --help` searches for `--help`.
        let mut value = |name: &str| -> Result<String> {
            match it.next() {
                Some(&v) => Ok(v.to_string()),
                None => bail!("transcripts: {name} needs a value"),
            }
        };
        match arg {
            "--item" => f.items.push(value(arg)?),
            "--grep" => once(&mut f.grep, value(arg)?, arg)?,
            "--agent" => once(&mut f.agent, value(arg)?, arg)?,
            "--tail" => once(&mut f.tail, count(&value(arg)?, arg)?, arg)?,
            "--from" => once(&mut f.from, count(&value(arg)?, arg)?, arg)?,
            "--limit" => once(&mut f.limit, count(&value(arg)?, arg)?, arg)?,
            "--tree" => f.tree = true,
            "--json" => f.json = true,
            "--show" => f.show = true,
            "--full" => f.full = true,
            s if s.starts_with('-') => bail!("transcripts: unknown option: {s}"),
            s => f.sessions.push(s.to_string()),
        }
    }
    Ok(f)
}

fn once<T>(slot: &mut Option<T>, v: T, name: &str) -> Result<()> {
    if slot.replace(v).is_some() {
        bail!("transcripts: {name} given twice");
    }
    Ok(())
}

/// A count of at least 1.
fn count(v: &str, name: &str) -> Result<usize> {
    match v.parse::<usize>() {
        Ok(n) if n > 0 => Ok(n),
        _ => bail!("transcripts: {name} takes a whole number from 1, not `{v}`"),
    }
}

pub fn run(query: &Query) -> Result<()> {
    let projects = claude_dir()?.join("projects");
    let mut hrafnar = Hrafnar::default();
    match &query.mode {
        Mode::List => {
            let reports = list(&projects, query, &mut hrafnar)?;
            if query.json {
                print_json(&serde_json::json!({ "sessions": reports }))?;
            } else {
                for report in &reports {
                    print_report(report, reports.len() > 1);
                }
            }
        }
        Mode::Grep { pattern, tree } => {
            let mut reports = Vec::new();
            for session in &query.sessions {
                reports.push(grep(
                    &projects,
                    session,
                    query,
                    pattern,
                    *tree,
                    &mut hrafnar,
                )?);
            }
            if query.json {
                print_json(&serde_json::json!({ "sessions": reports }))?;
            } else {
                reports.iter().for_each(print_grep);
            }
        }
        Mode::Show(show) => {
            let page = read_page(&projects, &query.sessions[0], show, &mut hrafnar)?;
            if query.json {
                print_json(&page)?;
            } else {
                print_page(&page, &query.sessions[0], show);
            }
        }
    }
    Ok(())
}

pub(crate) fn print_json(v: &impl Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(v)?);
    Ok(())
}

/// A summary excerpt, with the entry it came from so `--show` can page to it.
#[derive(Debug, Serialize)]
struct Excerpt {
    entry: usize,
    timestamp: String,
    text: String,
}

impl Excerpt {
    fn of(e: &Entry, max: usize) -> Self {
        Excerpt {
            entry: e.n,
            timestamp: e.timestamp.clone(),
            text: cut(&e.text, Some(max)),
        }
    }
}

/// One subagent, or the main session, as its meta file and transcript
/// describe it.
#[derive(Debug, Serialize)]
struct Agent {
    handle: String,
    /// The main session's own transcript rather than a subagent's.
    is_main: bool,
    /// None for a session hrafnar launched elsewhere, with no Claude files.
    transcript: Option<PathBuf>,
    description: String,
    /// None for the main session, which has no meta file.
    model: Option<String>,
    finished: Option<bool>,
    start: Option<String>,
    /// The last activity seen, an end only once the agent finished.
    last_activity: Option<String>,
    unreadable: usize,
    first_prompt: Option<Excerpt>,
    last_text: Option<Excerpt>,
    /// hrafnar sessions named in the transcript's text, with what the
    /// records say of each.
    mentions: Vec<Mention>,
    /// The main session's own record: the runs its invocations started.
    record: Option<Vec<Run>>,
    /// Runs of the main session's record hrafnar names but has no row for:
    /// branches a confirming edge could hide in.
    gaps: usize,
}

impl Agent {
    fn new(handle: String, transcript: Option<PathBuf>, description: String) -> Self {
        Agent {
            handle,
            is_main: false,
            transcript,
            description,
            model: None,
            finished: None,
            start: None,
            last_activity: None,
            unreadable: 0,
            first_prompt: None,
            last_text: None,
            mentions: Vec::new(),
            record: None,
            gaps: 0,
        }
    }

    /// Read the transcript: times, excerpts and the hrafnar sessions its
    /// text names.
    fn read(&mut self) -> Result<Transcript> {
        let Some(path) = &self.transcript else {
            return Ok(Transcript::default());
        };
        let t = claude::read(path)?;
        self.start.clone_from(&t.start);
        self.last_activity.clone_from(&t.end);
        self.unreadable = t.unreadable;
        self.first_prompt = t.first_prompt().map(|e| Excerpt::of(e, BRIEF_BYTES));
        self.last_text = t.last_text().map(|e| Excerpt::of(e, ANSWER_BYTES));
        self.mentions = t
            .hrafnar_sessions()
            .into_iter()
            .map(|(harness, session)| Mention {
                harness,
                session,
                evidence: Evidence::Unavailable,
            })
            .collect();
        Ok(t)
    }

    fn names(&self, harness: &str, id: &str) -> bool {
        self.mentions
            .iter()
            .any(|m| m.harness == harness && m.session == id)
    }
}

#[derive(Debug, Serialize)]
struct Mention {
    harness: String,
    session: String,
    evidence: Evidence,
}

/// What hrafnar's records say of a session named in transcript text.
#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum Evidence {
    /// A child of the main session's recorded tree, by these runs, each with
    /// the run that started it.
    Recorded { edges: Vec<(String, String)> },
    /// hrafnar has the session, but no recorded edge confirms the mention:
    /// its whole history, since the text cannot say which run it meant.
    Unconfirmed { history: Vec<Run> },
    /// hrafnar has no record of the session.
    NoRecord,
    /// hrafnar could not be asked.
    Unavailable,
}

/// One session's listing.
#[derive(Debug, Serialize)]
struct Report {
    session: String,
    agents: Vec<Agent>,
    /// One per `--item`: what the filter selected, and what it cannot.
    items: Vec<ItemNote>,
}

/// What `--item ID` selected of a session, and where the rest of the item's
/// work is listed.
///
/// The filter reads Agent-tool launch descriptions only. A hrafnar run carries
/// its item as a label (`--label item=ID`), but hrafnar publishes the runs
/// selected by label and launching Claude Code session only as a text list of
/// sessions (hrafnar#55), and a session can hold several items' runs, so
/// selecting by label here would mean re-deriving hrafnar's label inheritance
/// from per-launch records and still missing every run no transcript names.
/// Until hrafnar lists the matching invocations as JSON, the note names its
/// text query instead of guessing.
#[derive(Debug, Serialize)]
struct ItemNote {
    item: String,
    /// Agent-tool subagents whose description names the item.
    subagents: usize,
    /// Why hrafnar runs are not selected, and the query that lists them.
    unselected: String,
}

impl ItemNote {
    fn new(session: &str, item: &str, agents: &[Agent]) -> Self {
        let one = [item.to_string()];
        ItemNote {
            item: item.to_string(),
            subagents: agents
                .iter()
                .filter(|a| !a.is_main && names_an_item(&a.description, &one))
                .count(),
            unselected: unselected(session, item),
        }
    }
}

/// The disclosure every item-filtered listing and search carries.
fn unselected(session: &str, item: &str) -> String {
    format!(
        "--item selects Agent-tool subagents by launch description, not hrafnar runs by \
         their item label; hrafnar lists the sessions holding a run labelled with it, as \
         text only (hrafnar#55): hrafnar sessions --all --claude-session {session} --label \
         item={item} (a merged item is labelled whole, as item=A+B, and matched exactly)"
    )
}

/// Every session's listing, oldest first by its earliest start; a session
/// with no start sorts last, in the order given.
fn list(projects: &Path, query: &Query, records: &mut dyn Records) -> Result<Vec<Report>> {
    let mut reports = Vec::new();
    for session in &query.sessions {
        let agents = collect(projects, session, &query.items, records)?;
        let items = query
            .items
            .iter()
            .map(|item| ItemNote::new(session, item, &agents))
            .collect();
        reports.push(Report {
            session: session.clone(),
            agents,
            items,
        });
    }
    reports.sort_by_cached_key(|r| {
        let start = r.agents.iter().filter_map(Agent::earliest).min();
        (start.is_none(), start)
    });
    Ok(reports)
}

impl Agent {
    /// The earliest time known of it: its transcript's start, else its
    /// record's earliest launch start, else its earliest completion, all
    /// RFC 3339 in UTC.
    fn earliest(&self) -> Option<String> {
        let outcomes = || {
            self.record
                .iter()
                .flatten()
                .filter_map(|r| r.outcome.as_ref())
        };
        self.start
            .clone()
            .or_else(|| {
                outcomes()
                    .filter_map(|o| o.launch_started_epoch)
                    .min()
                    .map(iso_utc)
            })
            .or_else(|| outcomes().filter_map(|o| o.completed.clone()).min())
    }
}

/// The main session and its subagents under `projects`, read, their runs
/// weighed against hrafnar's records, sorted by start.
fn collect(
    projects: &Path,
    session: &str,
    items: &[String],
    records: &mut dyn Records,
) -> Result<Vec<Agent>> {
    check_session_id(session)?;
    let mut walk = Walk::new(records);
    let located = locate(projects, session)?;
    let mut agents = match located.as_ref().and_then(|l| l.subagents.as_ref()) {
        Some(dir) => subagents(dir, items)?,
        None => Vec::new(),
    };
    // An item filter that selects no subagent is a result, not an error: the
    // item's work may all have run through hrafnar, which the filter cannot
    // select (see `ItemNote`). The session must still exist.
    let here = located.is_some();
    for agent in &mut agents {
        agent.read()?;
    }
    let root = walk.session_record(session)?;
    let record = match &root {
        Some(v) => Some(walk.tree(session, v)?),
        None => None,
    };
    // A session hrafnar launched has its transcript where hrafnar says, and
    // one on another harness has none read here: its record is the answer.
    let local = located.and_then(|l| l.main);
    let main_path = match (local, &root) {
        (Some(path), _) => Some(path),
        (None, Some(v)) => {
            let harness = opt_field(v, "harness")?.unwrap_or_default();
            recorded_transcript(v, &harness).ok()
        }
        (None, None) if here => None,
        (None, None) => bail!("no session {session} under {}", projects.display()),
    };
    let mut main = Agent::new("main".to_string(), main_path, format!("session {session}"));
    main.is_main = true;
    // The main session carries no launch description, so an item filter never
    // selects it, and its transcript is not read.
    let with_main = items.is_empty();
    if with_main {
        main.read()?;
    }
    let tree = record.as_deref().unwrap_or(&[]);
    // What a subagent names, and what the record already shows, the main
    // transcript does not repeat.
    main.mentions.retain(|m| {
        !agents.iter().any(|a| a.names(&m.harness, &m.session))
            && recorded_at(tree, &m.harness, &m.session).is_empty()
    });
    let gaps = unrecorded(tree);
    for agent in agents.iter_mut().chain(std::iter::once(&mut main)) {
        agent.gaps = gaps;
        weigh(agent, tree, &mut walk)?;
    }
    main.record = record;
    // The session itself is shown whenever there is something to say of it:
    // a transcript to summarize, or a record, even with nothing nested.
    if with_main && (main.record.is_some() || main.transcript.is_some()) {
        agents.push(main);
    }
    agents.sort_by(|a, b| a.start.cmp(&b.start));
    Ok(agents)
}

/// Each mention's evidence, against the root's recorded `tree`.
fn weigh(agent: &mut Agent, tree: &[Run], walk: &mut Walk) -> Result<()> {
    for m in &mut agent.mentions {
        let edges = recorded_at(tree, &m.harness, &m.session);
        m.evidence = if !edges.is_empty() {
            Evidence::Recorded { edges }
        } else {
            match walk.session(&m.session)? {
                Some(history) => Evidence::Unconfirmed { history },
                None if walk.records.available() => Evidence::NoRecord,
                None => Evidence::Unavailable,
            }
        };
    }
    Ok(())
}

/// Every subagent in `dir` with a meta file, narrowed to `items`.
fn subagents(dir: &Path, items: &[String]) -> Result<Vec<Agent>> {
    let mut agents = Vec::new();
    for (handle, transcript) in transcripts_in(dir)? {
        let Some((description, model, finished)) = read_meta(dir, &handle)? else {
            continue;
        };
        if !items.is_empty() && !names_an_item(&description, items) {
            continue;
        }
        let mut agent = Agent::new(handle, Some(transcript), description);
        agent.model = model;
        agent.finished = Some(finished);
        agents.push(agent);
    }
    Ok(agents)
}

/// One `--grep` hit.
#[derive(Debug, Serialize)]
struct Hit {
    /// `main`, a subagent's handle, or `hrafnar <harness> <session>`.
    source: String,
    transcript: PathBuf,
    entry: usize,
    timestamp: String,
    kind: Kind,
    snippet: String,
}

/// Where a `--grep` looked, or could not.
#[derive(Debug, Serialize)]
struct Coverage {
    source: String,
    searched: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
    /// Lines of a searched transcript that were not JSON, so not searched.
    #[serde(skip_serializing_if = "is_zero")]
    unreadable: usize,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(n: &usize) -> bool {
    *n == 0
}

#[derive(Debug, Serialize)]
struct GrepReport {
    session: String,
    hits: Vec<Hit>,
    coverage: Vec<Coverage>,
}

impl GrepReport {
    /// Search one transcript; one that cannot be read is listed as not
    /// searched, so the rest of the report still stands.
    fn search(&mut self, source: &str, path: &Path, pattern: &str) {
        let t = match claude::read(path) {
            Ok(t) => t,
            Err(e) => return self.skipped(source.to_string(), format!("{e:#}")),
        };
        for e in &t.entries {
            let texts = e.searchable();
            for snippet in texts.iter().flat_map(|t| snippets(t, pattern)) {
                self.hits.push(Hit {
                    source: source.to_string(),
                    transcript: path.to_path_buf(),
                    entry: e.n,
                    timestamp: e.timestamp.clone(),
                    kind: e.kind,
                    snippet,
                });
            }
        }
        self.coverage.push(Coverage {
            source: source.to_string(),
            searched: true,
            reason: None,
            unreadable: t.unreadable,
        });
    }

    fn skipped(&mut self, source: String, reason: String) {
        self.coverage.push(Coverage {
            source,
            searched: false,
            reason: Some(reason),
            unreadable: 0,
        });
    }
}

/// Search a session's local transcripts, and with `tree` every session its
/// record confirms.
fn grep(
    projects: &Path,
    session: &str,
    query: &Query,
    pattern: &str,
    tree: bool,
    records: &mut dyn Records,
) -> Result<GrepReport> {
    check_session_id(session)?;
    let mut report = GrepReport {
        session: session.to_string(),
        hits: Vec::new(),
        coverage: Vec::new(),
    };
    let located = locate(projects, session)?;
    let agents = match located.as_ref().and_then(|l| l.subagents.as_ref()) {
        Some(dir) => subagents(dir, &query.items)?,
        None => Vec::new(),
    };
    for agent in &agents {
        if let Some(path) = &agent.transcript {
            report.search(&agent.handle, path, pattern);
        }
    }
    // An item no subagent's description names is said so, apart from a
    // search that found no hit; hrafnar runs are never selected by item.
    for item in &query.items {
        let note = ItemNote::new(session, item, &agents);
        if note.subagents == 0 {
            report.skipped(
                format!("subagents described by {item}"),
                "no Agent-tool subagent's launch description names it".to_string(),
            );
        }
        report.skipped(
            format!("hrafnar runs labelled item={item}"),
            note.unselected,
        );
    }
    // The main session carries no launch description, so an item filter
    // never selects it.
    let main = located.as_ref().and_then(|l| l.main.as_ref());
    if let Some(path) = main.filter(|_| query.items.is_empty()) {
        report.search("main", path, pattern);
    }
    if tree {
        let here = Here {
            any: located.is_some(),
            main: main.is_some(),
        };
        grep_tree(&mut report, session, here, pattern, records)?;
    } else if located.is_none() {
        bail!("no session {session} under {}", projects.display());
    }
    Ok(report)
}

/// What of the root is under the Claude projects folder.
#[derive(Clone, Copy)]
struct Here {
    /// Its transcript or its subagents.
    any: bool,
    /// Its own transcript.
    main: bool,
}

/// The `--tree` part of a grep: the root's record, and every session it
/// confirms, each searched once or listed with why not.
fn grep_tree(
    report: &mut GrepReport,
    session: &str,
    here: Here,
    pattern: &str,
    records: &mut dyn Records,
) -> Result<()> {
    let mut walk = Walk::new(records);
    let Some(root) = walk.session_record(session)? else {
        if !here.any {
            bail!("no session {session} here or in hrafnar's records");
        }
        if !here.main {
            let why = if walk.records.available() {
                "hrafnar has no record locating one"
            } else {
                "hrafnar could not be asked for one"
            };
            report.skipped(
                "main".to_string(),
                format!("no transcript of the session itself is here, and {why}"),
            );
        }
        let reason = if walk.records.available() {
            "hrafnar has no record of this Claude Code session, and lists the runs launched \
             from one only as text (hrafnar#55), so runs it started were not enumerated"
        } else {
            "hrafnar could not be asked, so runs this session started were not enumerated"
        };
        report.skipped(format!("hrafnar runs of {session}"), reason.to_string());
        return Ok(());
    };
    // A root whose own transcript is not here is searched where its record
    // says.
    if !here.main {
        search_recorded(report, session, &root, pattern)?;
    }
    let tree = walk.tree(session, &root)?;
    let gaps = unrecorded(&tree);
    if gaps > 0 {
        report.skipped(
            format!("hrafnar runs of {session}"),
            format!("{gaps} run(s) of the record could not be expanded"),
        );
    }
    // A descendant that resumed the root's own session is the root, already
    // searched.
    for child in sessions_below(&tree).into_iter().filter(|c| c != session) {
        match walk.session_record(&child)? {
            Some(v) => search_recorded(report, &child, &v, pattern)?,
            None => report.skipped(
                format!("hrafnar session {child}"),
                "named by a recorded run, but hrafnar has no session record".to_string(),
            ),
        }
    }
    Ok(())
}

/// Search a hrafnar session through its record's transcript, when it is a
/// Claude Code transcript hrafnar found.
fn search_recorded(report: &mut GrepReport, id: &str, record: &Value, pattern: &str) -> Result<()> {
    let harness = opt_field(record, "harness")?.unwrap_or_default();
    let source = format!("hrafnar {harness} {id}");
    match recorded_transcript(record, &harness) {
        Ok(path) => report.search(&source, &path, pattern),
        Err(reason) => report.skipped(source, reason),
    }
    Ok(())
}

/// A hrafnar session's transcript, if it is one decoded here; else why not.
fn recorded_transcript(record: &Value, harness: &str) -> std::result::Result<PathBuf, String> {
    let t = record.get("transcript").filter(|t| !t.is_null());
    let status = t.and_then(|t| t.get("status")).and_then(Value::as_str);
    let path = t.and_then(|t| t.get("path")).and_then(Value::as_str);
    match (status, path) {
        (Some("found"), Some(path)) if harness == "claude" => Ok(PathBuf::from(path)),
        (Some("found"), Some(path)) => Err(format!(
            "{harness} transcript {path}: only Claude Code transcripts are decoded here; \
             the format is the harness's own (hrafnar#56)"
        )),
        (Some(status), _) => Err(format!("hrafnar reports its transcript as {status}")),
        (None, _) => Err("hrafnar does not locate this harness's transcript".to_string()),
    }
}

/// A page of one transcript.
#[derive(Debug, Serialize)]
struct ShowPage {
    transcript: PathBuf,
    total: usize,
    entries: Vec<Entry>,
}

fn read_page(
    projects: &Path,
    session: &str,
    show: &Show,
    records: &mut dyn Records,
) -> Result<ShowPage> {
    let path = show_path(projects, session, show.agent.as_deref(), records)?;
    let t = claude::read(&path)?;
    let total = t.entries.len();
    let range = match show.page {
        Page::From { from, limit } => {
            let start = (from - 1).min(total);
            start..start.saturating_add(limit).min(total)
        }
        Page::Tail(n) => total.saturating_sub(n)..total,
    };
    let mut entries = t.entries[range].to_vec();
    if !show.full {
        for e in &mut entries {
            e.text = match e.kind {
                Kind::User | Kind::Assistant => continue,
                Kind::ToolCall => one_line(&call_argument(&e.text), CALL_BYTES),
                Kind::Thinking | Kind::ToolResult => cut(&e.text, Some(RESULT_BYTES)),
            };
        }
    }
    Ok(ShowPage {
        transcript: path,
        total,
        entries,
    })
}

/// The transcript `--show` reads: a subagent's, the session's own, or one
/// hrafnar's record locates.
fn show_path(
    projects: &Path,
    session: &str,
    agent: Option<&str>,
    records: &mut dyn Records,
) -> Result<PathBuf> {
    check_session_id(session)?;
    let located = locate(projects, session)?;
    if let Some(handle) = agent {
        let handle = handle.strip_prefix("agent-").unwrap_or(handle);
        check_session_id(handle)?;
        let Some(dir) = located.and_then(|l| l.subagents) else {
            bail!("session {session} has no subagents here");
        };
        let path = dir.join(format!("agent-{handle}.jsonl"));
        if !exists(&path, false)? {
            bail!("session {session} has no subagent {handle}");
        }
        return Ok(path);
    }
    if let Some(path) = located.and_then(|l| l.main) {
        return Ok(path);
    }
    let mut walk = Walk::new(records);
    let Some(record) = walk.session_record(session)? else {
        bail!(
            "no session {session} under {} or in hrafnar's records",
            projects.display()
        );
    };
    let harness = opt_field(&record, "harness")?.unwrap_or_default();
    recorded_transcript(&record, &harness)
        .map_err(|reason| anyhow::anyhow!("hrafnar {harness} session {session}: {reason}"))
}

/// A tool call's main argument: the field that says what it does, else its
/// whole input.
fn call_argument(input: &str) -> String {
    const KEYS: [&str; 9] = [
        "command",
        "file_path",
        "pattern",
        "path",
        "url",
        "query",
        "skill",
        "description",
        "prompt",
    ];
    let Ok(v) = serde_json::from_str::<Value>(input) else {
        return input.to_string();
    };
    KEYS.iter()
        .find_map(|k| v.get(k).and_then(Value::as_str))
        .map_or_else(|| input.to_string(), str::to_string)
}

fn one_line(text: &str, max: usize) -> String {
    cut(&text.replace('\n', "\\n"), Some(max))
}

pub(crate) fn claude_dir() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("CLAUDE_CONFIG_DIR") {
        return Ok(dir.into());
    }
    let home = std::env::var_os("HOME").context("HOME is not set")?;
    Ok(PathBuf::from(home).join(".claude"))
}

/// Where a session's transcripts live: its own, and its subagents' directory.
pub(crate) struct Located {
    pub(crate) main: Option<PathBuf>,
    pub(crate) subagents: Option<PathBuf>,
}

/// The session's transcripts, found under whichever project holds them, so the
/// caller need not know the harness's project slug. None when no project holds
/// any; a session under several, or a folder that cannot be read, is an error.
pub(crate) fn locate(projects: &Path, session: &str) -> Result<Option<Located>> {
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
pub(crate) fn check_session_id(session: &str) -> Result<()> {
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
pub(crate) fn transcripts_in(dir: &Path) -> Result<Vec<(String, PathBuf)>> {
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
    out.sort();
    Ok(out)
}

/// Description, model and finished state from the handle's meta file. A
/// transcript whose meta file has not been written yet is skipped: the harness
/// writes the transcript first, so a just-launched agent has none.
pub(crate) fn read_meta(
    dir: &Path,
    handle: &str,
) -> Result<Option<(String, Option<String>, bool)>> {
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
pub(crate) fn names_an_item(description: &str, items: &[String]) -> bool {
    description.split_whitespace().any(|word| {
        items
            .iter()
            .any(|item| word == item || word.split('+').any(|part| part == item))
    })
}

fn print_report(report: &Report, header: bool) {
    if header {
        println!("== session {}", report.session);
    }
    for agent in &report.agents {
        print_agent(agent, &report.session);
    }
    for note in &report.items {
        if note.subagents == 0 {
            println!(
                "no Agent-tool subagent's launch description names {}",
                note.item
            );
        }
        println!("item {}: {}", note.item, note.unselected);
    }
    if !report.items.is_empty() {
        println!();
    }
}

fn print_agent(agent: &Agent, session: &str) {
    println!("{}  {}", agent.handle, agent.description);
    if let Some(finished) = agent.finished {
        let state = if finished {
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
    if let Some(path) = &agent.transcript {
        println!(
            "  time: {} .. {} (last activity)",
            agent.start.as_deref().unwrap_or("?"),
            agent.last_activity.as_deref().unwrap_or("?")
        );
        println!("  transcript: {}", path.display());
        print_excerpt("first prompt", agent.first_prompt.as_ref());
        print_excerpt("last assistant text", agent.last_text.as_ref());
        let agent_flag = if agent.is_main {
            String::new()
        } else {
            format!(" --agent {}", agent.handle)
        };
        println!("  more: orchestrate transcripts {session} --show{agent_flag} --tail 20");
    }
    if agent.unreadable > 0 {
        println!("  unreadable lines: {}", agent.unreadable);
    }
    if let Some(record) = &agent.record {
        println!("  recorded by hrafnar:");
        print_invocations(record, 4);
    }
    for m in &agent.mentions {
        print_mention(m, agent.gaps);
    }
    println!();
}

fn print_excerpt(label: &str, excerpt: Option<&Excerpt>) {
    if let Some(e) = excerpt {
        println!(
            "  {label} (entry {}, {}): {}",
            e.entry,
            e.timestamp,
            e.text.replace('\n', "\\n")
        );
    }
}

fn print_mention(m: &Mention, gaps: usize) {
    let id = &m.session;
    println!("  {} session: {id}  (hrafnar sessions {id})", m.harness);
    match &m.evidence {
        Evidence::Recorded { edges } => {
            for (run, parent) in edges {
                println!(
                    "    named here; recorded in the main session's tree as run {run}, \
                     started by run {parent}"
                );
            }
        }
        Evidence::Unconfirmed { history } => {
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
    if gaps > 0 && !matches!(m.evidence, Evidence::Recorded { .. }) {
        println!(
            "    no matching edge in the records available: {gaps} run(s) of the main \
             session's record could not be expanded and may hold one"
        );
    }
}

/// A session's invocations, each with its outcome and the runs it started;
/// an invocation with neither is left out.
fn print_invocations(invocations: &[Run], indent: usize) {
    let pad = " ".repeat(indent);
    let mut nested = false;
    for inv in invocations
        .iter()
        .filter(|i| !i.children.is_empty() || i.outcome.is_some())
    {
        nested |= !inv.children.is_empty();
        println!(
            "{pad}invocation {}  {}{}",
            inv.run_id,
            inv.kind.as_deref().unwrap_or("kind unknown"),
            if inv.audit { "  audit log only" } else { "" }
        );
        if let Some(o) = &inv.outcome {
            print_outcome(o, &pad);
        }
        print_runs(&inv.children, indent + 2);
    }
    if !nested {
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
        if let Some(o) = &r.outcome {
            print_outcome(o, &pad);
        }
        print_runs(&r.children, indent + 2);
    }
}

fn print_outcome(o: &records::Outcome, pad: &str) {
    let launched = o
        .launch_started_epoch
        .map_or_else(|| "?".to_string(), iso_utc);
    let exit = o
        .exit_code
        .map_or_else(|| "not recorded".to_string(), |c| c.to_string());
    println!(
        "{pad}  launch started {launched}, completed {}, exit {exit}",
        o.completed.as_deref().unwrap_or("?")
    );
    if let Some(error) = &o.error {
        println!("{pad}  error: {}", one_line(error, ANSWER_BYTES));
    }
    if let Some(response) = &o.response {
        let label = if o.captured == Some(false) {
            "interim note, no final answer"
        } else {
            "response"
        };
        println!("{pad}  {label}: {}", one_line(response, ANSWER_BYTES));
    }
}

/// Unix seconds as `YYYY-MM-DDTHH:MM:SSZ`.
fn iso_utc(epoch: i64) -> String {
    let days = epoch.div_euclid(86_400);
    let secs = epoch.rem_euclid(86_400);
    // Howard Hinnant's days-to-civil.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

fn print_grep(report: &GrepReport) {
    println!("== session {}", report.session);
    for hit in &report.hits {
        println!(
            "{}  entry {}  {} {}: {}",
            hit.source,
            hit.entry,
            hit.timestamp,
            hit.kind.label(),
            hit.snippet
        );
    }
    if report.hits.is_empty() {
        println!("(no hits)");
    }
    for c in &report.coverage {
        match &c.reason {
            None if c.unreadable > 0 => println!(
                "  searched: {} ({} unreadable line(s) not searched)",
                c.source, c.unreadable
            ),
            None => println!("  searched: {}", c.source),
            Some(reason) => println!("  not searched: {}: {reason}", c.source),
        }
    }
    println!();
}

fn print_page(page: &ShowPage, session: &str, show: &Show) {
    println!("transcript: {}", page.transcript.display());
    let (first, last) = match (page.entries.first(), page.entries.last()) {
        (Some(a), Some(b)) => (a.n, b.n),
        _ => {
            println!("(no entries in this range; {} in all)", page.total);
            return;
        }
    };
    println!("entries {first}-{last} of {}", page.total);
    for e in &page.entries {
        let what = match (e.kind, &e.tool) {
            (Kind::ToolCall, Some(tool)) => format!("call {tool}"),
            (kind, _) => kind.label().to_string(),
        };
        let meta = if e.meta { " (harness)" } else { "" };
        println!("[{}] {} {what}{meta}:", e.n, e.timestamp);
        for line in e.text.lines() {
            println!("    {line}");
        }
    }
    if last < page.total {
        let agent = show
            .agent
            .as_deref()
            .map_or_else(String::new, |h| format!(" --agent {h}"));
        println!(
            "more: orchestrate transcripts {session} --show{agent} --from {}",
            last + 1
        );
    }
}

#[cfg(test)]
mod tests;
