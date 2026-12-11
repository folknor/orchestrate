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
// run's `timestamp` is when it completed. When it started is not on the run:
// the launch that made it (`hrafnar sessions --launch`) carries
// `started_epoch`, shared by every attempt the launch made, so it is shown as
// the launch's start. The prompt a run was given is recorded by hrafnar but
// not published (hrafnar#54).

use anyhow::{Context, Result, bail};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::process::Command;

/// A question for hrafnar's records.
#[derive(Debug, Clone, Copy)]
pub enum Ask<'a> {
    Session(&'a str),
    Run(&'a str),
    Launch(&'a str),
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
pub struct Hrafnar {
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
        let (flag, absent, key, id) = match ask {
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
            Ask::Launch(id) => (
                Some(format!("--launch={id}")),
                format!("Error: no launch {id} recorded on this host"),
                "launch",
                id,
            ),
        };
        let mut args = vec!["sessions".to_string(), "--json".to_string()];
        match flag {
            Some(flag) => args.push(flag),
            None => args.extend(["--".to_string(), id.to_string()]),
        }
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

/// What a run's own record says it concluded.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Outcome {
    /// When the run completed.
    pub completed: Option<String>,
    /// When the launch that made it started, as Unix seconds; shared by
    /// every attempt of that launch.
    pub launch_started_epoch: Option<i64>,
    /// The harness process's exit status.
    pub exit_code: Option<i64>,
    /// False when `response` is an interim note, not a final answer.
    pub captured: Option<bool>,
    pub error: Option<String>,
    pub response: Option<String>,
}

/// One recorded invocation and the runs it started.
#[derive(Debug, PartialEq, Serialize)]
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
    pub children: Vec<Run>,
}

/// The walk through hrafnar's records. Each run and launch is asked for once;
/// a run with several parents is shown under each, and only a run already
/// open on the path from the root is cut short, as a cycle.
pub struct Walk<'a> {
    pub records: &'a mut dyn Records,
    runs: HashMap<String, Option<Value>>,
    launches: HashMap<String, Option<i64>>,
}

impl<'a> Walk<'a> {
    pub fn new(records: &'a mut dyn Records) -> Self {
        Walk {
            records,
            runs: HashMap::new(),
            launches: HashMap::new(),
        }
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
        let launch_started_epoch = match opt_field(run, "launch")? {
            Some(launch) => self.launch_start(&launch)?,
            None => None,
        };
        Ok(Outcome {
            completed: opt_field(run, "timestamp")?,
            launch_started_epoch,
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

    fn launch_start(&mut self, id: &str) -> Result<Option<i64>> {
        if let Some(v) = self.launches.get(id) {
            return Ok(*v);
        }
        let start = match self.records.ask(Ask::Launch(id))? {
            Found::Record(v) => v.get("started_epoch").and_then(Value::as_i64),
            Found::Absent | Found::Unavailable => None,
        };
        self.launches.insert(id.to_string(), start);
        Ok(start)
    }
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
