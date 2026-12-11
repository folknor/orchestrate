// hrafnar's records, read through `hrafnar sessions --json`, its published
// interface, never its files (`hrafnar man tree`).
//
// The walk is by run, not by session: a session reached by a later message
// from another job has turns that belong to that job, so expanding it by
// session would import them. Each run is asked for once; one with several
// parents is shown under each, and only a run already open on the path above
// is cut short. An invocation hrafnar recorded in its audit log only is an
// attempt that may never have run in the session it names, so it confirms
// nothing.
//
// What a run concluded comes from its own run record, not the session's: a
// session's `response` is its latest row's, which may be another run's. A
// run's `timestamp` is when it completed, and `started_epoch` is when the
// invocation began, when recorded. The brief a run
// was given is its record's `operator_prompt`, a preview hrafnar cuts.
//
// The listing (`hrafnar sessions --json --all`) is every logged invocation on
// the host, each with the Claude Code session it was launched under and its
// effective labels, inheritance applied by hrafnar. It is asked for once per
// session reported, so that session's native runs and every item's runs come
// from one snapshot. A recorded root's tree is still walked by separate
// reads, so a run that completes between them can be in one and not the
// other. The listing carries caller attribution for launches that passed
// `--launch-id`.

use crate::caller::Caller;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::process::Command;

/// A question for hrafnar's records.
#[derive(Debug, Clone, Copy)]
pub enum Ask<'a> {
    Session(&'a str),
    Run(&'a str),
    /// Every logged invocation on the host.
    Listing,
}

/// hrafnar's reading of a transcript stream.
#[derive(Debug)]
pub enum Read {
    /// The whole stream's `--json` page.
    Page(Value),
    /// hrafnar refused or failed, with what it said.
    Refused(String),
    Unavailable,
}

/// hrafnar's answer.
#[derive(Debug)]
pub enum Found {
    Record(Value),
    Absent,
    Unavailable,
}

/// Claude streams discovered by `hrafnar transcript SESSION --agents --json`.
#[derive(Debug, Deserialize)]
pub(super) struct Inventory {
    pub path: String,
    pub errors: Vec<String>,
    pub agents: Vec<AgentRow>,
}

#[derive(Debug, Deserialize)]
pub(super) struct AgentRow {
    pub agent_id: String,
    pub meta: String,
    pub description: Option<String>,
    pub model: Option<String>,
    pub finished: Option<bool>,
}

impl Inventory {
    /// hrafnar reports failures to read the main stream separately from
    /// failures to enumerate subagents.
    pub fn main_error(&self) -> Option<&str> {
        let prefix = format!("{} could not be read: ", self.path);
        self.errors
            .iter()
            .find_map(|error| error.strip_prefix(&prefix))
    }
}

/// The records, behind a trait so tests answer without a hrafnar.
pub trait Records {
    fn ask(&mut self, ask: Ask) -> Result<Found>;
    fn agents(&mut self, session: &str) -> Result<Option<Inventory>>;
    /// Whether the records can be asked at all.
    fn available(&self) -> bool;
    /// `hrafnar transcript SESSION [--agent AGENT] --json`, whole.
    fn transcript(&mut self, session: &str, agent: Option<&str>) -> Result<Read>;
}

/// The installed `hrafnar`.
#[derive(Default)]
pub struct Hrafnar {
    missing: bool,
}

impl Hrafnar {
    /// Run hrafnar; None when it is not installed.
    fn output(&mut self, args: &[String]) -> Result<Option<std::process::Output>> {
        if self.missing {
            return Ok(None);
        }
        match Command::new("hrafnar").args(args).output() {
            Ok(out) => Ok(Some(out)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.missing = true;
                eprintln!(
                    "transcripts: hrafnar not found; no transcript can be read and runs come \
                     from transcript text only"
                );
                Ok(None)
            }
            Err(e) => Err(e).context("running hrafnar"),
        }
    }
}

impl Records for Hrafnar {
    fn available(&self) -> bool {
        !self.missing
    }

    fn agents(&mut self, session: &str) -> Result<Option<Inventory>> {
        let args = ["transcript", "--agents", "--json", "--", session].map(str::to_string);
        let Some(out) = self.output(&args)? else {
            bail!("hrafnar is required to discover transcripts");
        };
        let stderr = String::from_utf8_lossy(&out.stderr);
        if !out.status.success() {
            let no_record = format!("Error: no record of session {session} on this host");
            let no_streams = format!(
                "Error: session {session} has neither a transcript nor a subagent directory under the claude config directories it used"
            );
            let said = stderr.lines().next().unwrap_or("").trim();
            if said == no_record
                || said.starts_with(&format!(
                    "Error: no recorded session {session}, and no claude transcript or subagent directory for it under "
                ))
                || said == no_streams
                || said.starts_with("Error: --agents applies to a claude session;")
                || said.starts_with("Error: hrafnar does not read ")
                || said == format!("Error: the transcript of session {session} is absent")
            {
                return Ok(None);
            }
            bail!("hrafnar transcript --agents: {}", stderr.trim());
        }
        for line in stderr.lines() {
            eprintln!("{line}");
        }
        serde_json::from_slice(&out.stdout)
            .map(Some)
            .with_context(|| format!("parsing hrafnar's subagent inventory of {session}"))
    }

    fn transcript(&mut self, session: &str, agent: Option<&str>) -> Result<Read> {
        let mut args = vec!["transcript".to_string(), "--json".to_string()];
        if let Some(agent) = agent {
            args.push(format!("--agent={agent}"));
        }
        args.extend(["--".to_string(), session.to_string()]);
        let Some(out) = self.output(&args)? else {
            return Ok(Read::Unavailable);
        };
        let stderr = String::from_utf8_lossy(&out.stderr);
        if !out.status.success() {
            let said = stderr.lines().next().unwrap_or("").trim();
            let said = said.strip_prefix("Error: ").unwrap_or(said);
            return Ok(Read::Refused(format!("hrafnar transcript: {said}")));
        }
        for line in stderr.lines() {
            eprintln!("{line}");
        }
        let v = serde_json::from_slice(&out.stdout)
            .with_context(|| format!("parsing hrafnar's transcript of {session}"))?;
        Ok(Read::Page(v))
    }

    fn ask(&mut self, ask: Ask) -> Result<Found> {
        if let Ask::Listing = ask {
            let args = ["sessions", "--json", "--all"].map(str::to_string);
            let Some(out) = self.output(&args)? else {
                return Ok(Found::Unavailable);
            };
            let stderr = String::from_utf8_lossy(&out.stderr);
            if !out.status.success() {
                bail!("hrafnar sessions --json --all: {}", stderr.trim());
            }
            for line in stderr.lines() {
                eprintln!("{line}");
            }
            let v: Value =
                serde_json::from_slice(&out.stdout).context("parsing hrafnar's listing")?;
            return Ok(Found::Record(v));
        }
        let (flag, absent, key, id) = match ask {
            Ask::Listing => unreachable!("answered above"),
            Ask::Session(id) => (
                None,
                format!("Error: no record of session {id} on this host"),
                "session_id",
                id,
            ),
            Ask::Run(id) => (
                Some(format!("--run={id}")),
                format!("Error: no recorded run {id}"),
                "run_id",
                id,
            ),
        };
        let mut args = vec!["sessions".to_string(), "--json".to_string()];
        match flag {
            Some(flag) => args.push(flag),
            None => args.extend(["--".to_string(), id.to_string()]),
        }
        let Some(out) = self.output(&args)? else {
            return Ok(Found::Unavailable);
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

/// What a run's own record says it concluded.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Outcome {
    /// The brief it was launched with, or a message's text.
    pub brief: Option<Brief>,
    /// For a message or a recovery, the brief its session was opened with.
    pub session_brief: Option<Brief>,
    /// When the run completed.
    pub completed: Option<String>,
    /// When this invocation began, as Unix seconds.
    pub started_epoch: Option<i64>,
    /// The harness process's exit status.
    pub exit_code: Option<i64>,
    /// False when `response` is an interim note, not a final answer.
    pub captured: Option<bool>,
    pub error: Option<String>,
    pub response: Option<String>,
}

/// hrafnar's preview of a prompt: its first characters, and how long the
/// whole one is.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Brief {
    pub text: String,
    pub chars: u64,
    pub truncated: bool,
}

/// One recorded invocation and the runs it started.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Run {
    pub run_id: String,
    /// The session the run ran in, or asked to; None when it has none.
    pub session: Option<String>,
    pub harness: String,
    pub kind: Option<String>,
    /// Recorded in hrafnar's audit log only: an attempt, not a turn.
    pub audit: bool,
    /// Recorded in the session log, `source = "session_log"`: a turn that
    /// ran. Only such a run confirms a mention; an unknown source does not.
    pub logged: bool,
    /// The run is already open on the path above it.
    pub cycle: bool,
    /// The parent names the run but no row for it was written.
    pub unrecorded: bool,
    /// From the run's own record; None for a cycle or a run without one.
    pub outcome: Option<Outcome>,
    /// A listed run shown at the top though it has a recorded parent: that
    /// parent's run ID. The parent is not listed (still running, audit-only
    /// or never recorded), or is listed but could not be expanded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orphan_of: Option<String>,
    /// The `--item`s whose effective label this run carries.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<String>,
    /// Caller from the listing, present on the roots of the native walk.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caller: Option<Caller>,
    pub children: Vec<Run>,
}

/// One row of hrafnar's invocation listing.
#[derive(Debug, Clone)]
pub struct Row {
    /// None on rows recorded before run IDs were.
    pub run_id: Option<String>,
    pub session: Option<String>,
    pub harness: String,
    pub kind: Option<String>,
    pub parent_run: Option<String>,
    /// The effective `item` label.
    pub item: Option<String>,
    pub claude_session: Option<String>,
    pub caller: Caller,
}

fn rows(v: &Value) -> Result<Vec<Row>> {
    let Some(list) = v.get("invocations").and_then(Value::as_array) else {
        bail!("hrafnar's listing has no `invocations`");
    };
    let mut out = Vec::new();
    for row in list {
        let Some(labels) = row.get("labels").and_then(Value::as_object) else {
            bail!("hrafnar listed an invocation without a `labels` map: {row}");
        };
        let item = match labels.get("item") {
            None => None,
            Some(Value::String(s)) => Some(s.clone()),
            Some(other) => bail!("hrafnar's item label is {other}, not a string"),
        };
        out.push(Row {
            run_id: opt_field(row, "run_id")?,
            session: opt_field(row, "session")?,
            harness: str_field(row, "harness", "listed invocation")?,
            kind: opt_field(row, "kind")?,
            parent_run: opt_field(row, "parent_run")?,
            item,
            claude_session: opt_field(row, "claude_code_session")?,
            caller: Caller::parse(row)?,
        });
    }
    Ok(out)
}

/// The walk through hrafnar's records. Each run is asked for once;
/// a run with several parents is shown under each, and only a run already
/// open on the path from the root is cut short, as a cycle.
pub struct Walk<'a> {
    pub records: &'a mut dyn Records,
    runs: HashMap<String, Option<Value>>,
    /// The listing, asked for at most once; None inside when hrafnar
    /// cannot be asked.
    listing: Option<Option<Vec<Row>>>,
    opened: HashMap<String, Option<Brief>>,
}

impl<'a> Walk<'a> {
    pub fn new(records: &'a mut dyn Records) -> Self {
        Walk {
            records,
            runs: HashMap::new(),
            listing: None,
            opened: HashMap::new(),
        }
    }

    /// Every logged invocation on the host, from one listing; None when
    /// hrafnar cannot be asked.
    pub fn listing(&mut self) -> Result<Option<&[Row]>> {
        if self.listing.is_none() {
            let rows = match self.records.ask(Ask::Listing)? {
                Found::Record(v) => Some(rows(&v)?),
                Found::Absent | Found::Unavailable => None,
            };
            self.listing = Some(rows);
        }
        Ok(self.listing.as_ref().and_then(Option::as_deref))
    }

    /// The runs launched under the Claude Code session `id`, walked: each
    /// listed run whose parent is not itself listed under the session, with
    /// the runs it started. One whose recorded parent is missing from the
    /// listing is kept, marked with that parent; one reached under another
    /// is shown there only. None when hrafnar cannot be asked.
    pub fn launched(&mut self, id: &str) -> Result<Option<Vec<Run>>> {
        let Some(rows) = self.listing()? else {
            return Ok(None);
        };
        let mine: Vec<Row> = rows
            .iter()
            .filter(|r| r.claude_session.as_deref() == Some(id))
            .cloned()
            .collect();
        let listed: Vec<&str> = mine.iter().filter_map(|r| r.run_id.as_deref()).collect();
        let mut seeds = Vec::new();
        for row in &mine {
            let Some(run_id) = &row.run_id else { continue };
            if row
                .parent_run
                .as_deref()
                .is_some_and(|p| listed.contains(&p))
            {
                continue;
            }
            if seeds.iter().any(|s: &Run| &s.run_id == run_id) {
                continue;
            }
            seeds.push(self.seed(row, run_id)?);
        }
        // A listed run whose listed parent could not be expanded is reached
        // by no walk: it is shown on its own, with that parent.
        let mut covered = all_ids(&seeds);
        for row in &mine {
            let Some(run_id) = &row.run_id else { continue };
            if covered.contains(run_id) {
                continue;
            }
            let seed = self.seed(row, run_id)?;
            covered.extend(all_ids(std::slice::from_ref(&seed)));
            seeds.push(seed);
        }
        // A seed an audit-only bridge hid from the listing, or one seeded
        // before the run above it, is reached under another seed: it is
        // shown there.
        Ok(Some(drop_contained(seeds)))
    }

    /// A listed run as the top of a walk, with its parent kept when it has
    /// one, since that parent is not shown above it.
    fn seed(&mut self, row: &Row, run_id: &str) -> Result<Run> {
        let mut run = Run {
            run_id: run_id.to_string(),
            session: row.session.clone(),
            harness: row.harness.clone(),
            kind: row.kind.clone(),
            audit: false,
            logged: true,
            cycle: false,
            unrecorded: false,
            outcome: None,
            orphan_of: row.parent_run.clone(),
            caller: Some(row.caller.clone()),
            items: Vec::new(),
            children: Vec::new(),
        };
        match self.run(run_id)? {
            Some(v) => {
                run.outcome = Some(self.outcome(&v)?);
                run.children = self.children(&v, &mut vec![run_id.to_string()])?;
            }
            None => run.unrecorded = true,
        }
        Ok(run)
    }

    /// A session's record as asked, None when hrafnar has none or cannot be
    /// asked.
    pub fn session_record(&mut self, id: &str) -> Result<Option<Value>> {
        Ok(match self.records.ask(Ask::Session(id))? {
            Found::Record(v) => Some(v),
            Found::Absent | Found::Unavailable => None,
        })
    }

    /// A session's record as a tree: one node per invocation of the session,
    /// each holding the runs it started. None when hrafnar has no record or
    /// cannot be asked.
    pub fn session(&mut self, id: &str) -> Result<Option<Vec<Run>>> {
        match self.session_record(id)? {
            Some(v) => self.tree(id, &v).map(Some),
            None => Ok(None),
        }
    }

    /// The tree of a session record already asked for.
    pub fn tree(&mut self, id: &str, v: &Value) -> Result<Vec<Run>> {
        let harness = str_field(v, "harness", "session record")?;
        let Some(invocations) = v.get("invocations").and_then(Value::as_array) else {
            bail!("hrafnar's record of session {id} has no `invocations`");
        };
        let mut out = Vec::new();
        for inv in invocations {
            let run_id = str_field(inv, "run_id", "invocation")?;
            let mut path = vec![run_id.clone()];
            let children = self.children(inv, &mut path)?;
            let source = opt_field(inv, "source")?;
            // The invocation's own outcome is on its run record, not the
            // session's, whose response is only its latest row's.
            let outcome = match self.run(&run_id)? {
                Some(r) => Some(self.outcome(&r)?),
                None => None,
            };
            out.push(Run {
                run_id,
                session: Some(id.to_string()),
                harness: harness.clone(),
                kind: opt_field(inv, "kind")?,
                audit: source.as_deref() == Some("audit"),
                logged: source.as_deref() == Some("session_log"),
                cycle: false,
                unrecorded: false,
                orphan_of: None,
                caller: None,
                items: Vec::new(),
                outcome,
                children,
            });
        }
        Ok(out)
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
                orphan_of: None,
                caller: None,
                items: Vec::new(),
                outcome: None,
                children: Vec::new(),
                run_id,
                session,
            };
            if !run.cycle {
                match self.run(&run.run_id)? {
                    Some(v) => {
                        run.outcome = Some(self.outcome(&v)?);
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
        if let Some(v) = self.runs.get(id) {
            return Ok(v.clone());
        }
        let v = match self.records.ask(Ask::Run(id))? {
            Found::Record(v) => Some(v),
            Found::Absent | Found::Unavailable => None,
        };
        self.runs.insert(id.to_string(), v.clone());
        Ok(v)
    }

    fn outcome(&mut self, run: &Value) -> Result<Outcome> {
        let digest = run.get("digest").filter(|d| !d.is_null());
        // A message or a recovery carries its own text, not the brief its
        // session was opened with, which the session record keeps.
        let session_brief = match (
            opt_field(run, "kind")?.as_deref(),
            opt_field(run, "session")?,
        ) {
            (Some("run"), _) | (_, None) => None,
            (_, Some(s)) => self.opened(&s)?,
        };
        Ok(Outcome {
            brief: brief(run.get("operator_prompt"))?,
            session_brief,
            completed: opt_field(run, "timestamp")?,
            started_epoch: run.get("started_epoch").and_then(Value::as_i64),
            exit_code: digest
                .and_then(|d| d.get("exit_code"))
                .and_then(Value::as_i64),
            captured: digest
                .and_then(|d| d.get("captured"))
                .and_then(Value::as_bool),
            error: error_text(run.get("error")),
            response: opt_field(run, "response")?,
        })
    }

    /// The brief that opened session `id`; None when hrafnar has none, or
    /// cannot tell which run opened it.
    fn opened(&mut self, id: &str) -> Result<Option<Brief>> {
        if let Some(b) = self.opened.get(id) {
            return Ok(b.clone());
        }
        let b = match self.records.ask(Ask::Session(id))? {
            Found::Record(v) => brief(v.get("opened"))?,
            Found::Absent | Found::Unavailable => None,
        };
        self.opened.insert(id.to_string(), b.clone());
        Ok(b)
    }
}

fn ids_below(runs: &[Run], out: &mut Vec<String>) {
    for r in runs {
        out.push(r.run_id.clone());
        ids_below(&r.children, out);
    }
}

/// hrafnar's prompt preview, null when it did not keep one.
fn brief(v: Option<&Value>) -> Result<Option<Brief>> {
    let Some(v) = v.filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let (Some(text), Some(chars), Some(truncated)) = (
        v.get("text").and_then(Value::as_str),
        v.get("chars").and_then(Value::as_u64),
        v.get("truncated").and_then(Value::as_bool),
    ) else {
        bail!("hrafnar's prompt preview is not text, chars and truncated: {v}");
    };
    Ok(Some(Brief {
        text: text.to_string(),
        chars,
        truncated,
    }))
}

/// Mark each run of `tree` with the `items` its effective item label
/// equals, by run ID against the listing's `rows`.
pub fn mark(tree: &mut [Run], rows: &[Row], items: &[String]) {
    for r in tree {
        r.items = rows
            .iter()
            .filter(|row| row.run_id.as_deref() == Some(r.run_id.as_str()))
            .filter_map(|row| row.item.as_ref())
            .filter(|i| items.contains(i))
            .cloned()
            .collect();
        r.items.dedup();
        mark(&mut r.children, rows, items);
    }
}

/// The top-most runs of `tree` marked with `item`, each with everything
/// below it: what `--item` selected, its descendants as context. A run
/// already inside an earlier selected subtree (a message back into the
/// root's session is both an invocation of it and a descendant) is not
/// selected again.
pub fn selected(tree: &[Run], item: &str) -> Vec<Run> {
    fn walk(tree: &[Run], item: &str, out: &mut Vec<Run>) {
        for r in tree {
            if r.items.iter().any(|i| i == item) {
                if !out.iter().any(|o| o.run_id == r.run_id) {
                    out.push(r.clone());
                }
            } else {
                walk(&r.children, item, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(tree, item, &mut out);
    drop_contained(out)
}

/// `tops` without any run found below another of them, whatever order
/// they came in: hrafnar orders invocations by completion, so a
/// descendant can come before its ancestor. Two that each reach the other
/// through a cycle are both kept.
fn drop_contained(tops: Vec<Run>) -> Vec<Run> {
    let below: Vec<Vec<String>> = tops.iter().map(|t| all_ids(&t.children)).collect();
    let keep: Vec<bool> = (0..tops.len())
        .map(|i| {
            !(0..tops.len()).any(|j| {
                j != i && below[j].contains(&tops[i].run_id) && !below[i].contains(&tops[j].run_id)
            })
        })
        .collect();
    tops.into_iter()
        .zip(keep)
        .filter_map(|(t, k)| k.then_some(t))
        .collect()
}

/// hrafnar's `error`, a string or a structured value, as text.
fn error_text(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        other => Some(other.to_string()),
    }
}

pub fn str_field(v: &Value, key: &str, what: &str) -> Result<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .with_context(|| format!("hrafnar's {what} has no `{key}`"))
}

/// A field hrafnar publishes as a string or null.
pub fn opt_field(v: &Value, key: &str) -> Result<Option<String>> {
    match v.get(key) {
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(Value::Null) | None => Ok(None),
        Some(other) => bail!("hrafnar's `{key}` is {other}, not a string"),
    }
}

/// How many runs of `tree` hrafnar names but could not expand.
pub fn unrecorded(tree: &[Run]) -> usize {
    tree.iter()
        .map(|r| usize::from(r.unrecorded) + unrecorded(&r.children))
        .sum()
}

/// Every run below the root's invocations that ran in session `id` on
/// `harness` and is in the session log, as (run, the run that started it). An
/// audit-only attempt names a session it only asked for, and a run of unknown
/// source proves no more, so neither confirms anything.
pub fn recorded_at(tree: &[Run], harness: &str, id: &str) -> Vec<(String, String)> {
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

/// Every logged run of `runs` and below that ran in session `id` on
/// `harness`: for a forest of launched runs, whose top level counts too.
pub fn runs_in(runs: &[Run], harness: &str, id: &str) -> Vec<String> {
    let mut out = Vec::new();
    for r in runs {
        if r.session.as_deref() == Some(id) && r.harness == harness && r.logged {
            out.push(r.run_id.clone());
        }
        out.extend(runs_in(&r.children, harness, id));
    }
    out
}

/// Every distinct session the logged runs of `runs` and below ran in, the
/// top level included.
pub fn sessions_in(runs: &[Run]) -> Vec<String> {
    let mut out = Vec::new();
    for r in runs {
        if r.logged
            && let Some(s) = &r.session
            && !out.contains(s)
        {
            out.push(s.clone());
        }
        for s in sessions_in(&r.children) {
            if !out.contains(&s) {
                out.push(s);
            }
        }
    }
    out
}

/// Every run ID of `runs` and below.
pub fn all_ids(runs: &[Run]) -> Vec<String> {
    let mut out = Vec::new();
    ids_below(runs, &mut out);
    out
}

/// Every distinct session the tree's logged runs ran in, in walk order.
pub fn sessions_below(tree: &[Run]) -> Vec<String> {
    fn walk(runs: &[Run], out: &mut Vec<String>) {
        for r in runs {
            if r.logged
                && let Some(s) = &r.session
                && !out.contains(s)
            {
                out.push(s.clone());
            }
            walk(&r.children, out);
        }
    }
    let mut out = Vec::new();
    for inv in tree {
        walk(&inv.children, &mut out);
    }
    out
}
