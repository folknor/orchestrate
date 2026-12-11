// `orchestrate transcripts`: find the subagents Claude Code sessions launched,
// and the hrafnar runs they started, say what each concluded, search them, and
// read any one of them, so an agent auditing a session's work can reach the
// transcripts behind it without anyone recording handles or codex IDs by
// hand, and without Reading a JSONL of several megabytes.
//
// The harness keeps a session's subagents under
// `<claude dir>/projects/<project slug>/<session>/subagents/`, one
// `agent-<handle>.jsonl` transcript and one `agent-<handle>.meta.json` beside
// it. The meta file carries the launch description, the model and, once the
// agent is done, `finished: true`. These layouts are the harness's internals,
// not a published format, so a meta file without the fields read here fails the
// command rather than being guessed at. Which subagents exist, and what their
// meta files say, is read here; every transcript, of any harness, is read
// through `hrafnar transcript` (`transcripts/entries.rs`), so without hrafnar
// the listing still names the streams but reads none of them.
//
// Two sources say which hrafnar runs a session started, and they differ in
// what they prove.
//
// hrafnar's records (`transcripts/records.rs`). A `hrafnar` command inside a
// session hrafnar launched is relayed and stamped by the launching hrafnar, so
// the record of the child names its parent run; the session cannot invent or
// hide one. A Claude Code session hrafnar did not launch has no such record,
// but hrafnar lists every run launched under it (its `CLAUDE_CODE_SESSION_ID`,
// which its subagents share). When the launch passed `--launch-id`, the
// listing's `caller` can attribute a root to main or to a subagent.
//
// Transcript text. hrafnar prints `--- <harness> ---` and `session: <ID>` above
// every run's response. These pairs can point readers to records. A pair
// names a session and can be forged, so it supplies no launch attribution.
// Records may place a referenced session in the main session's tree or
// listing. Other known sessions are shown as unconfirmed history,
// or unknown to hrafnar.
//
// The main session's own transcript is scanned too. Text runs a subagent
// already accounts for are not repeated under it, since its transcript sees
// them again in the subagent's report.
//
// `--item` selects subagents whose launch description names the item (a word
// of it, or a part of a `+`-merged word), and hrafnar runs whose effective
// `item` label equals it exactly, as hrafnar and `orchestrate cost` match
// labels; the runs a selected run started are shown under it as context,
// since a child can carry another item.
//
// `--grep` reads the session's own streams and never walks hrafnar's records.
// `--grep --tree` also searches every session the records place below the
// root, each once, whole: a session's transcript can hold turns of other
// jobs, so each hit carries the run hrafnar verified appended it, and under
// `--item` how that run stands to each item's selection. What could not be
// read is listed as not searched, with the reason, so a search that found
// nothing says where it did not look.

mod entries;
mod records;

use crate::caller::Caller;
use anyhow::{Context, Result, bail};
use entries::{Entry, Kind, Transcript, cut, snippets};
use records::{
    Brief, Hrafnar, Read, Records, Run, Walk, all_ids, mark, opt_field, recorded_at, runs_in,
    selected, sessions_below, sessions_in, unrecorded,
};
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// Bytes of a first prompt or a run's brief shown in a summary.
const BRIEF_BYTES: usize = 300;
/// Bytes of a last text or a run's response shown in a summary.
const ANSWER_BYTES: usize = 500;
/// Bytes of a tool call's argument, and of reasoning, injected context or a
/// tool result, shown by `--show` without `--full`.
const CALL_BYTES: usize = 200;
const RESULT_BYTES: usize = 300;
/// Entries `--show` prints when not told how many.
const PAGE: usize = 50;

/// What one `orchestrate transcripts` invocation asks for.
#[derive(Debug, PartialEq, Eq)]
pub struct Query {
    /// The main sessions' IDs.
    pub sessions: Vec<String>,
    /// Item IDs; when present, only what is selected by one.
    pub items: Vec<String>,
    pub mode: Mode,
    pub json: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Mode {
    List,
    /// A plain substring; with `tree`, the sessions below too.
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
    /// `limit` entries from entry number `from`, counted from 0.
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
                from: from.unwrap_or(0),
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
            "--tail" => once(&mut f.tail, count(&value(arg)?, arg, 1)?, arg)?,
            "--from" => once(&mut f.from, count(&value(arg)?, arg, 0)?, arg)?,
            "--limit" => once(&mut f.limit, count(&value(arg)?, arg, 1)?, arg)?,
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

/// A whole number of at least `min`.
fn count(v: &str, name: &str, min: usize) -> Result<usize> {
    match v.parse::<usize>() {
        Ok(n) if n >= min => Ok(n),
        _ => bail!("transcripts: {name} takes a whole number from {min}, not `{v}`"),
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
            let page = read_page(&query.sessions[0], show, &mut hrafnar)?;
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

/// Read one stream through hrafnar; Err carries why it could not be.
fn read_stream(
    records: &mut dyn Records,
    session: &str,
    agent: Option<&str>,
) -> Result<std::result::Result<Transcript, String>> {
    Ok(match records.transcript(session, agent)? {
        Read::Page(v) => Ok(entries::decode(&v)?),
        Read::Refused(why) => Err(why),
        Read::Unavailable => Err("hrafnar, which reads every transcript, is not installed".into()),
    })
}

/// A summary excerpt, with the entry it came from so `--show` can page to it.
#[derive(Debug, Serialize)]
struct Excerpt {
    entry: usize,
    timestamp: Option<String>,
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
    /// Where hrafnar read it; None when it was not read.
    transcript: Option<PathBuf>,
    /// Why the transcript could not be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    unread: Option<String>,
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
    /// The main session's own record, when hrafnar launched it: the runs its
    /// invocations started.
    record: Option<Vec<Run>>,
    /// Listed roots whose caller identifies this stream.
    launched: Option<Vec<Run>>,
    /// Listed roots without a matching stream, reported at session level.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    other_launches: Vec<Run>,
    /// Runs hrafnar names but has no row for: branches a confirming edge
    /// could hide in.
    gaps: usize,
}

impl Agent {
    fn new(handle: String, description: String) -> Self {
        Agent {
            handle,
            is_main: false,
            transcript: None,
            unread: None,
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
            launched: None,
            other_launches: Vec::new(),
            gaps: 0,
        }
    }

    /// Read the transcript through hrafnar: times, excerpts and the hrafnar
    /// sessions its text names. One that cannot be read says why, and the
    /// rest of the report stands.
    fn read(&mut self, records: &mut dyn Records, session: &str) -> Result<()> {
        let agent = (!self.is_main).then_some(self.handle.as_str());
        let t = match read_stream(records, session, agent)? {
            Ok(t) => t,
            Err(why) => {
                self.unread = Some(why);
                return Ok(());
            }
        };
        self.transcript = Some(t.path.clone());
        self.start.clone_from(&t.start);
        self.last_activity.clone_from(&t.end);
        self.unreadable = t.unreadable;
        self.first_prompt = t
            .first_prompt(!self.is_main)
            .map(|e| Excerpt::of(e, BRIEF_BYTES));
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
        Ok(())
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
    /// A reference to these runs in the Claude Code session listing.
    Listed { runs: Vec<String> },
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
    /// One per `--item`: what the filter selected.
    items: Vec<ItemNote>,
}

/// What `--item ID` selected of a session.
#[derive(Debug, Serialize)]
struct ItemNote {
    item: String,
    /// Agent-tool subagents whose description names the item; they are
    /// listed with the session's agents.
    subagents: usize,
    /// The top-most runs whose effective item label is the item, each with
    /// the runs it started as context.
    runs: Vec<Run>,
    /// What the selection could not cover, if anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    unselected: Option<String>,
}

/// Every session's listing, oldest first by its earliest start; a session
/// with no start sorts last, in the order given.
fn list(projects: &Path, query: &Query, records: &mut dyn Records) -> Result<Vec<Report>> {
    let mut reports = Vec::new();
    for session in &query.sessions {
        let (agents, items) = collect(projects, session, &query.items, records)?;
        reports.push(Report {
            session: session.clone(),
            agents,
            items,
        });
    }
    reports.sort_by_cached_key(|r| {
        let start = r
            .agents
            .iter()
            .filter_map(Agent::earliest)
            .chain(
                r.items
                    .iter()
                    .flat_map(|i| &i.runs)
                    .filter_map(|r| r.outcome.as_ref()?.started_epoch.map(iso_utc)),
            )
            .min();
        (start.is_none(), start)
    });
    Ok(reports)
}

impl Agent {
    /// The earliest time known of it: its transcript's start, else its
    /// runs' earliest invocation start, else their earliest completion, all
    /// RFC 3339 in UTC.
    fn earliest(&self) -> Option<String> {
        let outcomes = || {
            self.record
                .iter()
                .chain(self.launched.iter())
                .flatten()
                .filter_map(|r| r.outcome.as_ref())
        };
        self.start
            .clone()
            .or_else(|| {
                outcomes()
                    .filter_map(|o| o.started_epoch)
                    .min()
                    .map(iso_utc)
            })
            .or_else(|| outcomes().filter_map(|o| o.completed.clone()).min())
    }
}

/// The runs below a root, by what proves them.
struct Below {
    /// The root's own record, when hrafnar launched it.
    root: Option<Value>,
    /// Its invocations' tree.
    record: Option<Vec<Run>>,
    /// The runs listed under it as a Claude Code session.
    launched: Option<Vec<Run>>,
}

impl Below {
    /// Whichever tree the root has.
    fn tree(&self) -> &[Run] {
        self.record
            .as_deref()
            .or(self.launched.as_deref())
            .unwrap_or(&[])
    }

    fn tree_mut(&mut self) -> Option<&mut Vec<Run>> {
        match (&mut self.record, &mut self.launched) {
            (Some(t), _) | (None, Some(t)) => Some(t),
            (None, None) => None,
        }
    }
}

/// What the records place below `session`: its own record's tree when
/// hrafnar launched it, else the runs listed under it as a Claude Code
/// session, each marked with the `items` its label names.
fn below(walk: &mut Walk, session: &str, items: &[String]) -> Result<Below> {
    let root = walk.session_record(session)?;
    let record = match &root {
        Some(v) => Some(walk.tree(session, v)?),
        None => None,
    };
    let launched = if root.is_none() {
        walk.launched(session)?
    } else {
        None
    };
    let mut b = Below {
        root,
        record,
        launched,
    };
    if !items.is_empty()
        && let Some(rows) = walk.listing()?.map(<[_]>::to_vec)
        && let Some(tree) = b.tree_mut()
    {
        mark(tree, &rows, items);
    }
    Ok(b)
}

/// What an item's selection could not cover.
fn unselected(walk: &mut Walk, session: &str, item: &str, native: bool) -> Result<Option<String>> {
    let Some(rows) = walk.listing()? else {
        return Ok(Some(
            "hrafnar could not be asked, so no run was selected by its item label".into(),
        ));
    };
    let unplaced = rows
        .iter()
        .filter(|r| r.run_id.is_none() && r.item.as_deref() == Some(item))
        .filter(|r| !native || r.claude_session.as_deref() == Some(session))
        .count();
    Ok((unplaced > 0).then(|| {
        if native {
            format!(
                "{unplaced} run(s) listed under this session with the label were recorded \
                 without a run ID, so they cannot be walked"
            )
        } else {
            format!(
                "{unplaced} run(s) on this host with the label were recorded without a run \
                 ID, so whether they are below this session cannot be told"
            )
        }
    }))
}

/// The main session and its subagents under `projects`, read, their runs
/// weighed against hrafnar's records, sorted by start; with one note per item.
fn collect(
    projects: &Path,
    session: &str,
    items: &[String],
    records: &mut dyn Records,
) -> Result<(Vec<Agent>, Vec<ItemNote>)> {
    check_session_id(session)?;
    let mut walk = Walk::new(records);
    let located = locate(projects, session)?;
    let mut agents = match located.as_ref().and_then(|l| l.subagents.as_ref()) {
        Some(dir) => subagents(dir, items)?,
        None => Vec::new(),
    };
    // An item filter that selects no subagent is a result, not an error: the
    // item's work may all have run through hrafnar. The session must still
    // exist.
    let here = located.is_some();
    for agent in &mut agents {
        agent.read(walk.records, session)?;
    }
    let b = below(&mut walk, session, items)?;
    if b.root.is_none() && !here {
        bail!("no session {session} under {}", projects.display());
    }
    let mut main = Agent::new("main".to_string(), format!("session {session}"));
    main.is_main = true;
    // The main session carries no launch description, so an item filter never
    // selects it, and its transcript is not read.
    let with_main = items.is_empty();
    let has_main = located.as_ref().is_some_and(|l| l.main.is_some()) || b.root.is_some();
    if with_main && has_main {
        main.read(walk.records, session)?;
    }
    let record = b.record.as_deref().unwrap_or(&[]);
    let launched = b.launched.as_deref().unwrap_or(&[]);
    // What a subagent names, and what the records already show, the main
    // transcript does not repeat.
    main.mentions.retain(|m| {
        !agents.iter().any(|a| a.names(&m.harness, &m.session))
            && recorded_at(record, &m.harness, &m.session).is_empty()
            && runs_in(launched, &m.harness, &m.session).is_empty()
    });
    let gaps = unrecorded(b.tree());
    for agent in agents.iter_mut().chain(std::iter::once(&mut main)) {
        agent.gaps = gaps;
        weigh(agent, record, launched, &mut walk)?;
    }
    let mut notes = Vec::new();
    for item in items {
        let one = [item.clone()];
        notes.push(ItemNote {
            item: item.clone(),
            subagents: agents
                .iter()
                .filter(|a| names_an_item(&a.description, &one))
                .count(),
            runs: selected(b.tree(), item),
            unselected: unselected(&mut walk, session, item, b.root.is_none())?,
        });
    }
    main.record = b.record;
    // Filtered runs are displayed in the item reports, which carry the caller.
    if with_main && let Some(launched) = b.launched {
        main.launched = Some(Vec::new());
        for run in launched {
            let target = match &run.caller {
                Some(Caller::Main { session: owner, .. }) if owner == session => Some(&mut main),
                Some(Caller::Agent {
                    session: owner,
                    agent_id,
                    ..
                }) if owner == session => agents.iter_mut().find(|agent| &agent.handle == agent_id),
                _ => None,
            };
            if let Some(agent) = target {
                agent.launched.get_or_insert_with(Vec::new).push(run);
            } else {
                main.other_launches.push(run);
            }
        }
    }
    // The session itself is shown whenever there is something to say of it:
    // a transcript to summarize, or runs below it, even with nothing nested.
    if with_main && (has_main || main.launched.is_some()) {
        agents.push(main);
    }
    agents.sort_by(|a, b| a.start.cmp(&b.start));
    Ok((agents, notes))
}

/// Each mention's evidence, against the root's recorded `record` or the runs
/// `launched` under it.
fn weigh(agent: &mut Agent, record: &[Run], launched: &[Run], walk: &mut Walk) -> Result<()> {
    for m in &mut agent.mentions {
        let edges = recorded_at(record, &m.harness, &m.session);
        let runs = runs_in(launched, &m.harness, &m.session);
        m.evidence = if !edges.is_empty() {
            Evidence::Recorded { edges }
        } else if !runs.is_empty() {
            Evidence::Listed { runs }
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
    for (handle, _) in transcripts_in(dir)? {
        let Some((description, model, finished)) = read_meta(dir, &handle)? else {
            continue;
        };
        if !items.is_empty() && !names_an_item(&description, items) {
            continue;
        }
        let mut agent = Agent::new(handle, description);
        agent.model = model;
        agent.finished = Some(finished);
        agents.push(agent);
    }
    Ok(agents)
}

/// How a hit's run stands to one item's selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Relation {
    /// A run the item selected.
    Match,
    /// A run below one the item selected, not itself selected.
    Context,
    /// A run outside the item's selected runs: another job's turn in a
    /// session the item's runs also used.
    Other,
    /// hrafnar cannot say which run appended it.
    Unattributed,
}

/// One `--grep` hit.
#[derive(Debug, Serialize)]
struct Hit {
    /// `main`, a subagent's handle, or `hrafnar <harness> <session>`.
    source: String,
    transcript: PathBuf,
    entry: usize,
    timestamp: Option<String>,
    kind: Kind,
    /// The run hrafnar verified appended the entry.
    run_id: Option<String>,
    /// Per item, for a hit in a session searched for its runs.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    items: Vec<(String, Relation)>,
    snippet: String,
}

/// Where a `--grep` looked, or could not.
#[derive(Debug, Serialize)]
struct Coverage {
    source: String,
    searched: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
    /// Records of a searched transcript hrafnar could not decode, so not
    /// searched.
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

/// Per item, the runs it selected, the runs below them, and the sessions
/// those ran in, for the relations of a hit.
struct Scope {
    item: String,
    matched: Vec<String>,
    context: Vec<String>,
    sessions: Vec<String>,
}

struct Scopes(Vec<Scope>);

impl Scopes {
    /// A hit's relation to each item whose runs brought `session` into the
    /// search, and to no other.
    fn relations(&self, session: &str, run_id: Option<&str>) -> Vec<(String, Relation)> {
        self.0
            .iter()
            .filter(|s| s.sessions.iter().any(|x| x == session))
            .map(|s| {
                let (item, matched, context) = (&s.item, &s.matched, &s.context);
                let rel = match run_id {
                    None => Relation::Unattributed,
                    Some(r) if matched.iter().any(|m| m == r) => Relation::Match,
                    Some(r) if context.iter().any(|c| c == r) => Relation::Context,
                    Some(_) => Relation::Other,
                };
                (item.clone(), rel)
            })
            .collect()
    }
}

impl GrepReport {
    /// Search one stream; one that cannot be read is listed as not searched,
    /// so the rest of the report stands.
    fn search(
        &mut self,
        records: &mut dyn Records,
        stream: (&str, Option<&str>),
        source: &str,
        pattern: &str,
        scopes: Option<&Scopes>,
    ) -> Result<()> {
        let t = match read_stream(records, stream.0, stream.1)? {
            Ok(t) => t,
            Err(why) => {
                self.skipped(source.to_string(), why);
                return Ok(());
            }
        };
        for e in &t.entries {
            let texts = e.searchable();
            for snippet in texts.iter().flat_map(|t| snippets(t, pattern)) {
                self.hits.push(Hit {
                    source: source.to_string(),
                    transcript: t.path.clone(),
                    entry: e.n,
                    timestamp: e.timestamp.clone(),
                    kind: e.kind,
                    run_id: e.run_id.clone(),
                    items: scopes
                        .map_or_else(Vec::new, |s| s.relations(stream.0, e.run_id.as_deref())),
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
        Ok(())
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

/// Search a session's own streams, and with `tree` every session the
/// records place below it.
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
        report.search(
            records,
            (session, Some(&agent.handle)),
            &agent.handle,
            pattern,
            None,
        )?;
    }
    for item in &query.items {
        let one = [item.clone()];
        if !agents.iter().any(|a| names_an_item(&a.description, &one)) {
            report.skipped(
                format!("subagents described by {item}"),
                "no Agent-tool subagent's launch description names it".to_string(),
            );
        }
        if !tree {
            report.skipped(
                format!("hrafnar runs labelled item={item}"),
                "searched with --tree only".to_string(),
            );
        }
    }
    // The main session carries no launch description, so an item filter
    // never selects it.
    let main = located.as_ref().is_some_and(|l| l.main.is_some());
    if main && query.items.is_empty() {
        report.search(records, (session, None), "main", pattern, None)?;
    }
    if tree {
        let here = Here {
            any: located.is_some(),
            main,
        };
        grep_tree(&mut report, session, here, query, pattern, records)?;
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

/// The `--tree` part of a grep: every session the records place below the
/// root, or below each item's selected runs, each searched once or listed
/// with why not.
fn grep_tree(
    report: &mut GrepReport,
    session: &str,
    here: Here,
    query: &Query,
    pattern: &str,
    records: &mut dyn Records,
) -> Result<()> {
    let mut walk = Walk::new(records);
    let b = below(&mut walk, session, &query.items)?;
    if b.root.is_none() && !here.any {
        bail!("no session {session} here or in hrafnar's records");
    }
    if b.root.is_none() && b.launched.is_none() {
        report.skipped(
            format!("hrafnar runs of {session}"),
            "hrafnar could not be asked, so runs this session started were not enumerated"
                .to_string(),
        );
        return Ok(());
    }
    // A recorded root whose own transcript is not here is searched where
    // hrafnar finds it, unless an item filter leaves the main session out.
    if b.root.is_some() && !here.main && query.items.is_empty() {
        let source = format!("hrafnar {} {session}", harness_of(b.root.as_ref())?);
        report.search(walk.records, (session, None), &source, pattern, None)?;
    }
    let gaps = unrecorded(b.tree());
    if gaps > 0 {
        report.skipped(
            format!("hrafnar runs of {session}"),
            format!("{gaps} run(s) of the record could not be expanded"),
        );
    }
    let (sessions, scopes) = if query.items.is_empty() {
        let sessions = if b.record.is_some() {
            sessions_below(b.tree())
        } else {
            sessions_in(b.tree())
        };
        (sessions, None)
    } else {
        let mut sessions = Vec::new();
        let mut scopes = Vec::new();
        for item in &query.items {
            let picked = selected(b.tree(), item);
            if let Some(why) = unselected(&mut walk, session, item, b.root.is_none())? {
                report.skipped(format!("hrafnar runs labelled item={item}"), why);
            }
            let mine = sessions_in(&picked);
            for s in &mine {
                if !sessions.contains(s) {
                    sessions.push(s.clone());
                }
            }
            let matched = matched_ids(&picked, item);
            let context = all_ids(&picked)
                .into_iter()
                .filter(|r| !matched.contains(r))
                .collect();
            scopes.push(Scope {
                item: item.clone(),
                matched,
                context,
                sessions: mine,
            });
        }
        (sessions, Some(Scopes(scopes)))
    };
    // A descendant that resumed a root hrafnar launched is the root, already
    // searched.
    let root_searched = b.root.is_some() && query.items.is_empty();
    for child in sessions
        .into_iter()
        .filter(|c| !(root_searched && c == session))
    {
        let harness = harness_in(b.tree(), &child).unwrap_or_else(|| "?".to_string());
        let source = format!("hrafnar {harness} {child}");
        report.search(
            walk.records,
            (&child, None),
            &source,
            pattern,
            scopes.as_ref(),
        )?;
    }
    Ok(())
}

/// Every run of `runs` and below marked with `item`.
fn matched_ids(runs: &[Run], item: &str) -> Vec<String> {
    let mut out = Vec::new();
    for r in runs {
        if r.items.iter().any(|i| i == item) {
            out.push(r.run_id.clone());
        }
        out.extend(matched_ids(&r.children, item));
    }
    out
}

/// The harness of the first run of `runs` that ran in `session`.
fn harness_in(runs: &[Run], session: &str) -> Option<String> {
    runs.iter().find_map(|r| {
        if r.session.as_deref() == Some(session) {
            Some(r.harness.clone())
        } else {
            harness_in(&r.children, session)
        }
    })
}

fn harness_of(record: Option<&Value>) -> Result<String> {
    Ok(match record {
        Some(v) => opt_field(v, "harness")?.unwrap_or_else(|| "?".to_string()),
        None => "?".to_string(),
    })
}

/// A page of one transcript.
#[derive(Debug, Serialize)]
struct ShowPage {
    transcript: PathBuf,
    total: usize,
    entries: Vec<Entry>,
}

/// A page of the session's own stream, or a subagent's, read through hrafnar
/// in one read, so a tail and its total come from the same view.
fn read_page(session: &str, show: &Show, records: &mut dyn Records) -> Result<ShowPage> {
    check_session_id(session)?;
    let agent = match show.agent.as_deref() {
        Some(handle) => {
            let handle = handle.strip_prefix("agent-").unwrap_or(handle);
            check_session_id(handle)?;
            Some(handle)
        }
        None => None,
    };
    let t = match read_stream(records, session, agent)? {
        Ok(t) => t,
        Err(why) => bail!("{why}"),
    };
    let total = t.entries.len();
    let range = match show.page {
        Page::From { from, limit } => {
            let start = from.min(total);
            start..start.saturating_add(limit).min(total)
        }
        Page::Tail(n) => total.saturating_sub(n)..total,
    };
    let mut entries = t.entries[range].to_vec();
    if !show.full {
        for e in &mut entries {
            e.text = match e.kind {
                Kind::User | Kind::Unconfirmed | Kind::Assistant => continue,
                Kind::ToolCall => one_line(&call_argument(&e.text), CALL_BYTES),
                Kind::Context | Kind::Reasoning | Kind::ToolResult => {
                    cut(&e.text, Some(RESULT_BYTES))
                }
            };
        }
    }
    Ok(ShowPage {
        transcript: t.path,
        total,
        entries,
    })
}

/// A tool call's main argument: the field that says what it does, else its
/// whole input.
fn call_argument(input: &str) -> String {
    const KEYS: [&str; 10] = [
        "command",
        "cmd",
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
/// launch described as covering `FMT-016+FMT-017`. A hrafnar run's item
/// label is matched exactly instead, as hrafnar matches it.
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
        println!("item {}:", note.item);
        if note.subagents == 0 {
            println!("  no Agent-tool subagent's launch description names it");
        }
        if note.runs.is_empty() {
            println!(
                "  no hrafnar run below this session carries the label item={}",
                note.item
            );
        } else {
            println!(
                "  hrafnar runs labelled item={} (runs below each are context):",
                note.item
            );
            print_runs(&note.runs, 4, Some(&report.session));
        }
        if let Some(why) = &note.unselected {
            println!("  not covered: {why}");
        }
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
    if let Some(why) = &agent.unread {
        println!("  transcript not read: {why}");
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
        println!("  records hrafnar could not decode: {}", agent.unreadable);
    }
    if let Some(record) = &agent.record {
        println!("  recorded by hrafnar:");
        print_invocations(record, 4);
    }
    if let Some(launched) = &agent.launched
        && (!launched.is_empty() || agent.other_launches.is_empty())
    {
        println!("  hrafnar runs launched by this stream:");
        if launched.is_empty() {
            println!("    (none)");
        }
        print_runs(launched, 4, Some(session));
    }
    if !agent.other_launches.is_empty() {
        println!("  hrafnar runs without a matching stream:");
        print_runs(&agent.other_launches, 4, Some(session));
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
            e.timestamp.as_deref().unwrap_or("?"),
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
        Evidence::Listed { runs } => {
            for run in runs {
                println!("    reference to run {run} listed under this Claude Code session");
            }
        }
        Evidence::Unconfirmed { history } => {
            println!("    named here only in text; no record confirms it");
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
    if gaps > 0
        && !matches!(
            m.evidence,
            Evidence::Recorded { .. } | Evidence::Listed { .. }
        )
    {
        println!(
            "    no matching run in the records available: {gaps} run(s) below the \
             session could not be expanded and may hold one"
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
        print_runs(&inv.children, indent + 2, None);
    }
    if !nested {
        println!("{pad}(no nested runs)");
    }
}

fn print_runs(runs: &[Run], indent: usize, queried: Option<&str>) {
    for r in runs {
        let pad = " ".repeat(indent);
        let session = match &r.session {
            Some(s) => format!("session: {s}"),
            None => "no session".to_string(),
        };
        let mut notes = Vec::new();
        notes.push(r.kind.clone().unwrap_or_else(|| "kind unknown".into()));
        if r.audit {
            notes.push("audit log only".into());
        }
        if r.cycle {
            notes.push("cycle, open above".into());
        }
        if r.unrecorded {
            notes.push("not recorded".into());
        }
        if let (Some(caller), Some(session)) = (&r.caller, queried) {
            notes.push(caller.heading(session));
        }
        if let Some(parent) = &r.orphan_of {
            notes.push(format!("started by run {parent}, not walked here"));
        }
        if !r.items.is_empty() {
            notes.push(format!("item={}", r.items.join(",")));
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
        print_runs(&r.children, indent + 2, queried);
    }
}

fn print_brief(label: &str, b: &Brief, pad: &str) {
    let whole = if b.truncated {
        format!(" ({} chars in all)", b.chars)
    } else {
        String::new()
    };
    println!("{pad}  {label}{whole}: {}", one_line(&b.text, BRIEF_BYTES));
}

fn print_outcome(o: &records::Outcome, pad: &str) {
    let started = o.started_epoch.map_or_else(|| "?".to_string(), iso_utc);
    let exit = o
        .exit_code
        .map_or_else(|| "not recorded".to_string(), |c| c.to_string());
    println!(
        "{pad}  started {started}, completed {}, exit {exit}",
        o.completed.as_deref().unwrap_or("?")
    );
    if let Some(b) = &o.brief {
        print_brief("brief", b, pad);
    }
    if let Some(b) = &o.session_brief {
        print_brief("its session opened with", b, pad);
    }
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
        let run = hit
            .run_id
            .as_deref()
            .map_or_else(String::new, |r| format!("  run {r}"));
        let items: Vec<String> = hit
            .items
            .iter()
            .map(|(item, rel)| {
                let rel = match rel {
                    Relation::Match => "match",
                    Relation::Context => "context",
                    Relation::Other => "other run",
                    Relation::Unattributed => "unattributed",
                };
                format!("{item}: {rel}")
            })
            .collect();
        let items = if items.is_empty() {
            String::new()
        } else {
            format!("  [{}]", items.join("; "))
        };
        println!(
            "{}  entry {}  {} {}{run}{items}: {}",
            hit.source,
            hit.entry,
            hit.timestamp.as_deref().unwrap_or("?"),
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
                "  searched: {} ({} record(s) hrafnar could not decode, not searched)",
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
    println!("entries {first}-{last} of {} (numbered from 0)", page.total);
    for e in &page.entries {
        let what = match (e.kind, &e.tool) {
            (Kind::ToolCall, Some(tool)) => format!("call {tool}"),
            (kind, _) => kind.label().to_string(),
        };
        let phase = e
            .phase
            .as_deref()
            .map_or_else(String::new, |p| format!(" ({p})"));
        println!(
            "[{}] {} {what}{phase}:",
            e.n,
            e.timestamp.as_deref().unwrap_or("?")
        );
        for line in e.text.lines() {
            println!("    {line}");
        }
    }
    if last + 1 < page.total {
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
