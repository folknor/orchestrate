// `orchestrate cost`: what a Claude Code session and the hrafnar runs it
// started spent, from two sources whose arithmetic follows different
// identities.
//
// Native: the session's own transcript and its Agent-tool subagents' (found
// as `orchestrate transcripts` finds them). Claude Code writes one API
// response as several `assistant` records, one per content block, each
// carrying the same `message.id` and the same `message.usage`, so a response
// is a distinct `message.id` and its usage is counted once. A response whose
// id appears in more than one stream of the session (a resumed or forked
// history copies earlier rows) is charged to no stream: it is counted once on
// the session's shared line. Rows without an id, and ids whose rows disagree
// on usage, are counted but their tokens are left out, since nothing says
// which row is right. The format is the harness's internal one, not a
// published contract.
//
// hrafnar: `hrafnar sessions --json --all --claude-session SESSION` lists
// every invocation recorded under the Claude Code session that started its
// tree, subagents' launches included, with its effective labels and the run
// that started it. Each listed claude or codex invocation is then read alone
// (`sessions --run ID --json`) for its own ledger, which is per invocation
// even where a codex digest is the session's running total. The listing
// fixes membership, labels and parent links; the item and role groups are
// sums of the per-run figures, so they cannot disagree with them. A row that
// cannot be matched to exactly one run record is counted, its tokens unknown.
// `--all` because the session, not the project, is the scope; no `--since`,
// because a session has no window. A run with no hrafnar parent was launched
// by the session or one of its Agent-tool subagents, which share
// `CLAUDE_CODE_SESSION_ID`; the row's `caller` says which when hrafnar
// recorded it (only for a launch that passed `--launch-id`, from a session
// whose Bash hook ran: `hrafnar man tree`). Such roots are grouped under
// their caller; a root with no caller stays "the session or a subagent of
// it". Transcript text naming a run is never used to guess: a mention proves
// a run exists, not who launched it.
//
// Spend is tokens. orchestrate prices no tokens, for any provider: it has no
// rate table and keeps none. The only dollars shown are those a provider
// stated, through hrafnar's ledger: claude states a cost, codex states none
// (hrafnar's `cost_usd` 0 with `cost_unknown` true means unstated, not free).
// A stated figure is absent, not zero, where nothing was stated, and its
// "or more" comes only from gaps on the side that states it.
//
// The two sources read different files: the native transcripts are the
// session's and its subagents', and every hrafnar run is a session of its
// own. Their sum assumes no response appears in both, which nothing here can
// test, and says so. Sessions are reported one by one with no grand
// total, since one given session may sit inside another's hrafnar tree.

use crate::transcripts::{
    Located, check_session_id, claude_dir, locate, names_an_item, print_json, read_meta,
    transcripts_in,
};
use anyhow::{Context, Result, bail};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const USAGE: &str = "usage: orchestrate cost SESSION... [--item ID]... [--json]";

#[derive(Debug, PartialEq, Eq)]
pub struct Query {
    pub sessions: Vec<String>,
    pub items: Vec<String>,
    pub json: bool,
}

pub fn parse(args: &[&str]) -> Result<Query> {
    let mut q = Query {
        sessions: Vec::new(),
        items: Vec::new(),
        json: false,
    };
    let mut it = args.iter();
    while let Some(&arg) = it.next() {
        match arg {
            "--item" => match it.next() {
                Some(&v) => q.items.push(v.to_string()),
                None => bail!("cost: --item needs a value"),
            },
            "--json" => q.json = true,
            s if s.starts_with('-') => bail!("cost: unknown option: {s}"),
            s if !q.sessions.iter().any(|x| x == s) => q.sessions.push(s.to_string()),
            _ => {}
        }
    }
    if q.sessions.is_empty() {
        bail!("{USAGE}");
    }
    Ok(q)
}

/// Tokens by category. `input` is uncached input only.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Tokens {
    pub input: u64,
    pub cache_read: u64,
    pub cache_write_5m: u64,
    pub cache_write_1h: u64,
    /// Cache writes the record did not split by lifetime.
    pub cache_write_unclassified: u64,
    pub output: u64,
}

impl Tokens {
    fn add(&mut self, o: &Tokens) {
        self.input += o.input;
        self.cache_read += o.cache_read;
        self.cache_write_5m += o.cache_write_5m;
        self.cache_write_1h += o.cache_write_1h;
        self.cache_write_unclassified += o.cache_write_unclassified;
        self.output += o.output;
    }

    fn total(&self) -> u64 {
        self.input
            + self.cache_read
            + self.cache_write_5m
            + self.cache_write_1h
            + self.cache_write_unclassified
            + self.output
    }

    /// A transcript's `message.usage`.
    fn of_usage(u: &Value) -> Tokens {
        let n = |v: Option<&Value>| v.and_then(Value::as_u64).unwrap_or(0);
        let written = n(u.get("cache_creation_input_tokens"));
        let split = u.get("cache_creation");
        let w5 = n(split.and_then(|s| s.get("ephemeral_5m_input_tokens")));
        let w1 = n(split.and_then(|s| s.get("ephemeral_1h_input_tokens")));
        Tokens {
            input: n(u.get("input_tokens")),
            cache_read: n(u.get("cache_read_input_tokens")),
            cache_write_5m: w5,
            cache_write_1h: w1,
            cache_write_unclassified: written.saturating_sub(w5 + w1),
            output: n(u.get("output_tokens")),
        }
    }
}

/// A sum of stated costs: None until something is stated.
fn add_stated(sum: &mut Option<f64>, o: Option<f64>) {
    if let Some(v) = o {
        *sum = Some(sum.unwrap_or(0.0) + v);
    }
}

/// Tokens and responses of one model.
#[derive(Debug, Default, Clone, Serialize)]
pub struct ModelSpend {
    pub responses: usize,
    pub tokens: Tokens,
}

type Models = BTreeMap<String, ModelSpend>;

fn charge(models: &mut Models, model: &str, t: &Tokens) {
    let s = models.entry(model.to_string()).or_default();
    s.responses += 1;
    s.tokens.add(t);
}

/// Every model's tokens, summed.
fn summed(models: &Models) -> Tokens {
    let mut t = Tokens::default();
    for s in models.values() {
        t.add(&s.tokens);
    }
    t
}

/// One response as a stream records it: its first row's position and time.
#[derive(Debug)]
struct Response {
    id: Option<String>,
    model: String,
    tokens: Tokens,
    timestamp: Option<String>,
}

/// A stream's responses in file order, each id once; the ids whose rows
/// disagree on usage within the file.
fn responses(text: &str) -> (Vec<Response>, Vec<String>) {
    let mut out: Vec<Response> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut conflicts = Vec::new();
    for line in text.lines() {
        let Ok(r) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if r.get("type").and_then(Value::as_str) != Some("assistant") {
            continue;
        }
        let Some(m) = r.get("message") else { continue };
        let Some(usage) = m.get("usage") else {
            continue;
        };
        let model = m.get("model").and_then(Value::as_str).unwrap_or("unknown");
        // The harness's own stand-in rows, not a model's response.
        if model == "<synthetic>" {
            continue;
        }
        let tokens = Tokens::of_usage(usage);
        let id = m.get("id").and_then(Value::as_str).map(str::to_string);
        if let Some(id) = &id
            && let Some(&i) = at.get(id)
        {
            if out[i].tokens != tokens && !conflicts.contains(id) {
                conflicts.push(id.clone());
            }
            continue;
        }
        if let Some(id) = &id {
            at.insert(id.clone(), out.len());
        }
        out.push(Response {
            id,
            model: model.to_string(),
            tokens,
            timestamp: r
                .get("timestamp")
                .and_then(Value::as_str)
                .map(str::to_string),
        });
    }
    (out, conflicts)
}

/// Gaps between consecutive responses of one stream.
#[derive(Debug, Default, Clone, Serialize)]
pub struct Gaps {
    /// Consecutive pairs whose gap could be measured.
    pub pairs: usize,
    pub over_5m: usize,
    pub over_1h: usize,
    /// The tokens of the responses that followed a gap over 5 minutes: what
    /// they read from cache and wrote to it, as observed.
    pub after_5m: Tokens,
}

impl Gaps {
    /// The pair from the previous measurable response at `last` to this one
    /// at `now`; unmeasurable when either time is missing or it runs
    /// backwards.
    fn step(&mut self, last: Option<f64>, now: Option<f64>, tokens: &Tokens) {
        let (Some(a), Some(b)) = (last, now) else {
            return;
        };
        if b < a {
            return;
        }
        self.pairs += 1;
        if b - a > 300.0 {
            self.over_5m += 1;
            self.after_5m.add(tokens);
        }
        if b - a > 3600.0 {
            self.over_1h += 1;
        }
    }
}

#[derive(Debug, Default, Serialize)]
pub struct Stream {
    pub handle: String,
    pub description: String,
    pub transcript: PathBuf,
    /// Responses only this stream recorded, by model.
    pub models: Models,
    /// Those responses' tokens, every model summed.
    pub tokens: Tokens,
    /// Responses this stream shares with another stream of the session.
    pub shared: usize,
    pub unidentified_rows: usize,
    pub conflicting: usize,
    pub gaps: Gaps,
}

/// Responses recorded in more than one stream, counted once.
#[derive(Debug, Default, Serialize)]
pub struct Shared {
    pub models: Models,
    pub tokens: Tokens,
}

#[derive(Debug, Default, Serialize)]
pub struct Hrafnar {
    /// False when hrafnar could not be asked.
    pub available: bool,
    /// The selected invocations, in the listing's order (oldest first).
    pub runs: Vec<Run>,
    /// Sums of the selected runs by their effective item label.
    pub by_item: Vec<Group>,
    /// Sums of the selected runs by their effective role label.
    pub by_role: Vec<Group>,
    pub spend: Spend,
}

/// One invocation as the listing recorded it, with what its own ledger says.
#[derive(Debug, Default, Clone, Serialize)]
pub struct Run {
    pub run_id: Option<String>,
    pub session: Option<String>,
    pub harness: String,
    pub kind: String,
    pub timestamp: Option<String>,
    /// The hrafnar run that started this one. None for a run started from
    /// the Claude Code session or one of its Agent-tool subagents; `caller`
    /// says which, when recorded.
    pub parent_run: Option<String>,
    /// The Claude Code agent whose Bash call ran this launch, as hrafnar
    /// recorded it. Kept on every run; only a run with no `parent_run` is
    /// placed by it, since a nested run's caller is an agent inside the
    /// hrafnar-started session that ran it.
    pub caller: Caller,
    /// The parent is in the listing, though maybe not in the selection.
    pub parent_listed: bool,
    /// The parent's id is listed more than once, so it names no single run.
    pub parent_ambiguous: bool,
    /// Effective labels, inherited ones included, as hrafnar resolved them.
    pub item: Option<String>,
    pub role: Option<String>,
    pub ledger: Ledger,
    /// The invocation's own spend, never its children's.
    pub spend: Spend,
}

/// A listing row's `caller` (`hrafnar man tree`, "Who sent a launch").
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Caller {
    /// Absent or null: hrafnar does not know.
    #[default]
    Unknown,
    /// The session's main conversation.
    Main {
        session: String,
        agent_type: Option<String>,
    },
    /// An Agent-tool subagent; `agent_id` is its stream's handle.
    Agent {
        session: String,
        agent_id: String,
        agent_type: Option<String>,
        /// The stream's description, when the queried session has it.
        description: Option<String>,
    },
    /// More than one Bash call named the launch's id.
    Ambiguous { session: String },
}

impl Caller {
    /// Strict: an unknown kind or a missing required field fails, like any
    /// other malformed hrafnar JSON.
    fn parse(row: &Value) -> Result<Caller> {
        let c = match row.get("caller") {
            None | Some(Value::Null) => return Ok(Caller::Unknown),
            Some(c) => c,
        };
        let need = |k: &str| {
            text(c, k).with_context(|| format!("hrafnar listed a caller without `{k}`: {row}"))
        };
        let optional = |k: &str| match c.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.clone())),
            Some(_) => bail!("hrafnar listed a caller whose `{k}` is not a string: {row}"),
        };
        Ok(match need("kind")?.as_str() {
            "main" => Caller::Main {
                session: need("session")?,
                agent_type: optional("agent_type")?,
            },
            "agent" => Caller::Agent {
                session: need("session")?,
                agent_id: need("agent_id")?,
                agent_type: optional("agent_type")?,
                description: None,
            },
            "ambiguous" => Caller::Ambiguous {
                session: need("session")?,
            },
            k => bail!("hrafnar listed a caller of unknown kind {k:?}: {row}"),
        })
    }

    fn session(&self) -> Option<&str> {
        match self {
            Caller::Unknown => None,
            Caller::Main { session, .. }
            | Caller::Agent { session, .. }
            | Caller::Ambiguous { session } => Some(session),
        }
    }

    /// The group heading for a root run of `queried`.
    fn heading(&self, queried: &str) -> String {
        let elsewhere = match self.session() {
            Some(s) if s != queried => format!(" in another Claude Code session, {s}"),
            _ => String::new(),
        };
        match self {
            Caller::Unknown => {
                "from the session or a subagent of it (launcher not recorded)".to_string()
            }
            Caller::Main { .. } => format!("from the session's main conversation{elsewhere}"),
            Caller::Agent {
                agent_id,
                description,
                ..
            } => match description {
                Some(d) => format!("from subagent {agent_id} ({d}){elsewhere}"),
                None => format!("from subagent {agent_id}{elsewhere}"),
            },
            Caller::Ambiguous { .. } => {
                format!("from the session, launch id named by several Bash calls{elsewhere}")
            }
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ledger {
    /// Read; `complete` false makes its figures a lower bound.
    Read { complete: bool },
    /// The run was read and recorded no ledger (older rows).
    #[default]
    Missing,
    /// The listed row could not be matched to one run record.
    Unjoinable { reason: String },
    /// A harness hrafnar records no per-invocation spend for.
    Unsupported,
}

/// Invocations and what their ledgers add up to.
#[derive(Debug, Default, Clone, Serialize)]
pub struct Spend {
    pub invocations: u64,
    pub without_ledger: u64,
    pub partial: u64,
    pub unjoinable: u64,
    pub unsupported: u64,
    /// By `harness:model`, so a model name two harnesses use is not pooled.
    pub models: BTreeMap<String, HrafnarModel>,
    /// Every model's tokens, summed.
    pub tokens: Tokens,
    /// The dollars claude stated; None when no claude run stated any.
    pub stated_usd: Option<f64>,
    /// The stated figure is a lower bound: a claude run's ledger is
    /// missing, partial or unjoined, or some claude model's cost was not
    /// stated. Gaps on other harnesses do not touch it.
    pub stated_incomplete: bool,
}

impl Spend {
    fn add(&mut self, o: &Spend) {
        self.invocations += o.invocations;
        self.without_ledger += o.without_ledger;
        self.partial += o.partial;
        self.unjoinable += o.unjoinable;
        self.unsupported += o.unsupported;
        for (k, m) in &o.models {
            let e = self
                .models
                .entry(k.clone())
                .or_insert_with(|| HrafnarModel {
                    harness: m.harness.clone(),
                    ..HrafnarModel::default()
                });
            e.tokens.add(&m.tokens);
            e.reasoning_output += m.reasoning_output;
            add_stated(&mut e.stated_usd, m.stated_usd);
            e.cost_unknown |= m.cost_unknown;
            e.split_invalid |= m.split_invalid;
        }
        self.tokens.add(&o.tokens);
        add_stated(&mut self.stated_usd, o.stated_usd);
        self.stated_incomplete |= o.stated_incomplete;
    }

    /// Anything that makes the token figures a lower bound.
    fn incomplete(&self) -> bool {
        self.without_ledger + self.partial + self.unjoinable + self.unsupported > 0
    }
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct Group {
    /// The label's value; None for invocations without the label.
    pub value: Option<String>,
    pub spend: Spend,
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct HrafnarModel {
    pub harness: String,
    pub tokens: Tokens,
    /// The reported reasoning portion of output, already included in `tokens.output`.
    #[serde(skip_serializing_if = "is_zero")]
    pub reasoning_output: u64,
    /// The cost the harness stated, summed where it stated one; None when
    /// none did. A zero with `cost_unknown` is hrafnar's placeholder for
    /// unstated, so it is None, not a stated zero.
    pub stated_usd: Option<f64>,
    /// Some invocation stated no cost, or only part of it (codex never
    /// states one).
    pub cost_unknown: bool,
    /// Some ledger's 5m and 1h writes exceeded its cache writes; its writes
    /// are counted unsplit.
    pub split_invalid: bool,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

impl HrafnarModel {
    fn tokens_line(&self) -> String {
        let mut line = tokens_line(&self.tokens);
        if self.reasoning_output > 0 {
            line.push_str(&format!(
                " ({} of output for reasoning)",
                self.reasoning_output
            ));
        }
        line
    }
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub session: String,
    /// The streams selected: the session's own (without --item) and the
    /// subagents whose description names an item.
    pub streams: Vec<Stream>,
    /// Shared responses whose every stream is selected, in `native`.
    pub shared: Shared,
    /// Shared responses also recorded in a stream not selected: not in
    /// `native`, since a copy cannot establish which item they belong to.
    pub shared_outside: Shared,
    /// Selected streams that name more than one of the items.
    pub naming_several: Vec<String>,
    pub main_excluded: bool,
    /// The selected streams' tokens plus `shared`.
    pub native: Tokens,
    pub hrafnar: Hrafnar,
    /// `native` plus every hrafnar model's tokens, claude and codex alike,
    /// assuming no response is in both: a count of recorded usage, not a
    /// price.
    pub total: Tokens,
}

/// hrafnar's records, behind a trait so tests answer without a hrafnar.
pub trait Usage {
    /// `hrafnar sessions --json --all --claude-session SESSION`: every
    /// invocation recorded under the session. None when hrafnar cannot be
    /// asked.
    fn listing(&mut self, session: &str) -> Result<Option<Value>>;
    /// `hrafnar sessions --run ID --json`: one invocation with its ledger.
    /// None when hrafnar has no recorded run of that id.
    fn run(&mut self, run_id: &str) -> Result<Option<Value>>;
}

#[derive(Default)]
pub struct HrafnarUsage {
    missing: bool,
}

/// hrafnar's answer to `sessions --run` for an id it does not know.
const NO_RUN: &str = "no recorded run";

impl HrafnarUsage {
    /// stdout as JSON; Err(stderr) on a failed exit.
    fn ask(&mut self, args: &[String]) -> Result<Option<std::result::Result<Value, String>>> {
        if self.missing {
            return Ok(None);
        }
        let out = match Command::new("hrafnar").args(args).output() {
            Ok(out) => out,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.missing = true;
                eprintln!("cost: hrafnar not found; its runs are not counted");
                return Ok(None);
            }
            Err(e) => return Err(e).context("running hrafnar"),
        };
        let stderr = String::from_utf8_lossy(&out.stderr);
        if !out.status.success() {
            return Ok(Some(Err(stderr.trim().to_string())));
        }
        for line in stderr.lines() {
            eprintln!("{line}");
        }
        let v = serde_json::from_slice(&out.stdout)
            .with_context(|| format!("parsing hrafnar {}", args.join(" ")))?;
        Ok(Some(Ok(v)))
    }
}

impl Usage for HrafnarUsage {
    fn listing(&mut self, session: &str) -> Result<Option<Value>> {
        let args = [
            "sessions".to_string(),
            "--json".to_string(),
            "--all".to_string(),
            format!("--claude-session={session}"),
        ];
        match self.ask(&args)? {
            None => Ok(None),
            Some(Ok(v)) => Ok(Some(v)),
            Some(Err(e)) => bail!("hrafnar sessions --json: {e}"),
        }
    }

    fn run(&mut self, run_id: &str) -> Result<Option<Value>> {
        let args = [
            "sessions".to_string(),
            format!("--run={run_id}"),
            "--json".to_string(),
        ];
        match self.ask(&args)? {
            None => bail!("hrafnar stopped answering"),
            Some(Ok(v)) => Ok(Some(v)),
            Some(Err(e)) if e.contains(&format!("{NO_RUN} {run_id}")) => Ok(None),
            Some(Err(e)) => bail!("hrafnar sessions --run {run_id}: {e}"),
        }
    }
}

pub fn run(query: &Query) -> Result<()> {
    let projects = claude_dir()?.join("projects");
    let mut usage = HrafnarUsage::default();
    let mut reports = Vec::new();
    for session in &query.sessions {
        reports.push(report(&projects, session, &query.items, &mut usage)?);
    }
    if query.json {
        print_json(&serde_json::json!({ "sessions": reports }))?;
    } else {
        for r in &reports {
            print_report(r);
        }
    }
    Ok(())
}

/// A stream of the session: handle, description, transcript, selected.
type Listed = (String, String, PathBuf, bool);

/// Every stream of the session, selected or not, so that a response shared
/// with an unselected stream is known as shared.
fn listed(located: &Located, session: &str, items: &[String]) -> Result<Vec<Listed>> {
    let mut all = Vec::new();
    if let Some(path) = &located.main {
        all.push((
            "main".to_string(),
            format!("session {session}"),
            path.clone(),
            items.is_empty(),
        ));
    }
    if let Some(dir) = &located.subagents {
        for (handle, path) in transcripts_in(dir)? {
            let Some((description, _, _)) = read_meta(dir, &handle)? else {
                continue;
            };
            let selected = items.is_empty() || names_an_item(&description, items);
            all.push((handle, description, path, selected));
        }
    }
    Ok(all)
}

/// Each id: the streams recording it, its first usage, and whether its rows
/// disagree anywhere.
type Seen<'a> = HashMap<&'a str, (Vec<usize>, Tokens, bool)>;

fn ids(read: &[(Vec<Response>, Vec<String>)]) -> Seen<'_> {
    let mut seen: Seen = HashMap::new();
    for (s, (rs, conflicts)) in read.iter().enumerate() {
        for r in rs {
            let Some(id) = r.id.as_deref() else { continue };
            let e = seen.entry(id).or_insert((Vec::new(), r.tokens, false));
            e.0.push(s);
            e.2 |= e.1 != r.tokens || conflicts.iter().any(|c| c == id);
        }
    }
    seen
}

/// One session's report.
pub fn report(
    projects: &Path,
    session: &str,
    items: &[String],
    usage: &mut dyn Usage,
) -> Result<Report> {
    check_session_id(session)?;
    let Some(located) = locate(projects, session)? else {
        bail!("no session {session} under {}", projects.display());
    };
    let all = listed(&located, session, items)?;
    let mut read = Vec::new();
    for (_, _, path, _) in &all {
        let text =
            fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        read.push(responses(&text));
    }
    let seen = ids(&read);
    let mut out = Report {
        session: session.to_string(),
        streams: Vec::new(),
        shared: Shared::default(),
        shared_outside: Shared::default(),
        naming_several: Vec::new(),
        main_excluded: !items.is_empty() && located.main.is_some(),
        native: Tokens::default(),
        hrafnar: Hrafnar::default(),
        total: Tokens::default(),
    };
    let mut shared_done: Vec<&str> = Vec::new();
    for (s, (rs, _)) in read.iter().enumerate() {
        let (handle, description, path, selected) = &all[s];
        if !*selected {
            continue;
        }
        let mut stream = Stream {
            handle: handle.clone(),
            description: description.clone(),
            transcript: path.clone(),
            ..Stream::default()
        };
        if items
            .iter()
            .filter(|i| names_an_item(description, std::slice::from_ref(*i)))
            .count()
            > 1
        {
            out.naming_several.push(handle.clone());
        }
        // The previous measurable response's time, or None after a break.
        let mut last: Option<f64> = None;
        for r in rs {
            let Some(id) = r.id.as_deref() else {
                stream.unidentified_rows += 1;
                last = None;
                continue;
            };
            let (streams, _, conflict) = &seen[id];
            if *conflict {
                stream.conflicting += 1;
                last = None;
                continue;
            }
            if streams.len() > 1 {
                stream.shared += 1;
                last = None;
                if !shared_done.contains(&id) {
                    shared_done.push(id);
                    let inside = streams.iter().all(|&i| all[i].3);
                    let into = if inside {
                        &mut out.shared
                    } else {
                        &mut out.shared_outside
                    };
                    charge(&mut into.models, &r.model, &r.tokens);
                }
                continue;
            }
            charge(&mut stream.models, &r.model, &r.tokens);
            let t = r.timestamp.as_deref().and_then(epoch_secs);
            stream.gaps.step(last, t, &r.tokens);
            last = t;
        }
        stream.tokens = summed(&stream.models);
        out.native.add(&stream.tokens);
        out.streams.push(stream);
    }
    out.shared.tokens = summed(&out.shared.models);
    out.shared_outside.tokens = summed(&out.shared_outside.models);
    out.native.add(&out.shared.tokens);
    // Every stream, selected or not: a run's label can select it while its
    // launcher's description does not select that stream.
    let descriptions: HashMap<&str, &str> = all
        .iter()
        .map(|(h, d, _, _)| (h.as_str(), d.as_str()))
        .collect();
    out.hrafnar = hrafnar(session, items, &descriptions, usage)?;
    out.total = out.native;
    out.total.add(&out.hrafnar.spend.tokens);
    Ok(out)
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_string)
}

/// hrafnar's figure: the invocations listed under the session, selected by
/// their effective item label, each joined to its own run record for its
/// ledger. Membership, labels and parent links are the listing's, read
/// once; a run read only supplies the ledger.
fn hrafnar(
    session: &str,
    items: &[String],
    descriptions: &HashMap<&str, &str>,
    usage: &mut dyn Usage,
) -> Result<Hrafnar> {
    let mut h = Hrafnar::default();
    let Some(v) = usage.listing(session)? else {
        return Ok(h);
    };
    h.available = true;
    let Some(list) = v.get("invocations").and_then(Value::as_array) else {
        bail!("hrafnar's listing has no `invocations`");
    };
    let mut times: HashMap<String, usize> = HashMap::new();
    for row in list {
        if let Some(id) = text(row, "run_id") {
            *times.entry(id).or_default() += 1;
        }
    }
    for row in list {
        let Some(labels) = row
            .get("labels")
            .and_then(Value::as_object)
            .filter(|l| l.values().all(Value::is_string))
            .map(|_| &row["labels"])
        else {
            bail!("hrafnar listed an invocation without a `labels` map of strings: {row}");
        };
        let label = |k: &str| text(labels, k);
        let item = label("item");
        if !items.is_empty() && !item.as_ref().is_some_and(|i| items.contains(i)) {
            continue;
        }
        let Some(harness) = text(row, "harness") else {
            bail!("hrafnar listed an invocation without a harness: {row}");
        };
        let mut caller = Caller::parse(row)?;
        if let Caller::Agent {
            session: s,
            agent_id,
            description,
            ..
        } = &mut caller
            && s == session
        {
            *description = descriptions.get(agent_id.as_str()).map(ToString::to_string);
        }
        let mut run = Run {
            caller,
            run_id: text(row, "run_id"),
            session: text(row, "session"),
            harness,
            kind: text(row, "kind").unwrap_or_default(),
            timestamp: text(row, "timestamp"),
            parent_listed: text(row, "parent_run").is_some_and(|p| times.contains_key(&p)),
            parent_ambiguous: text(row, "parent_run")
                .is_some_and(|p| times.get(&p).copied().unwrap_or(0) > 1),
            parent_run: text(row, "parent_run"),
            item,
            role: label("role"),
            ..Run::default()
        };
        join(&mut run, row, &times, usage)?;
        h.spend.add(&run.spend);
        h.runs.push(run);
    }
    h.by_item = group_by(&h.runs, |r| r.item.clone());
    h.by_role = group_by(&h.runs, |r| r.role.clone());
    Ok(h)
}

fn group_by(runs: &[Run], key: impl Fn(&Run) -> Option<String>) -> Vec<Group> {
    let mut groups: BTreeMap<Option<String>, Spend> = BTreeMap::new();
    for r in runs {
        groups.entry(key(r)).or_default().add(&r.spend);
    }
    groups
        .into_iter()
        .map(|(value, spend)| Group { value, spend })
        .collect()
}

/// The fields a run record shares with its listing row, which must agree
/// for the ledger to be this row's: hrafnar's run index keeps the first row
/// of an id, so an id alone could lend one ledger to two rows.
const IDENTITY: [&str; 8] = [
    "run_id",
    "session",
    "harness",
    "kind",
    "timestamp",
    "project",
    "launch",
    "parent_run",
];

/// Fill `run`'s ledger and own spend from its run record.
fn join(
    run: &mut Run,
    row: &Value,
    times: &HashMap<String, usize>,
    usage: &mut dyn Usage,
) -> Result<()> {
    run.spend.invocations = 1;
    // Only claude states a cost, so only a claude run's gaps leave what it
    // stated short.
    let claude = run.harness == "claude";
    let unjoinable = |run: &mut Run, reason: &str| {
        run.ledger = Ledger::Unjoinable {
            reason: reason.to_string(),
        };
        run.spend.unjoinable = 1;
        run.spend.stated_incomplete = claude;
    };
    // hrafnar's usage report counts claude and codex only.
    if run.harness != "claude" && run.harness != "codex" {
        run.ledger = Ledger::Unsupported;
        run.spend.unsupported = 1;
        return Ok(());
    }
    let Some(id) = run.run_id.clone() else {
        unjoinable(run, "recorded without a run id");
        return Ok(());
    };
    if times.get(&id).copied().unwrap_or(0) > 1 {
        unjoinable(run, "its run id is listed more than once");
        return Ok(());
    }
    let Some(rec) = usage.run(&id)? else {
        unjoinable(run, "hrafnar has no run record of its id");
        return Ok(());
    };
    if let Some(field) = IDENTITY.iter().find(|k| rec.get(**k) != row.get(**k)) {
        unjoinable(run, &format!("its run record differs on `{field}`"));
        return Ok(());
    }
    if text(&rec, "source").as_deref() != Some("session_log") {
        unjoinable(run, "its run record is not from the session log");
        return Ok(());
    }
    let Some(ledger) = rec.get("usage_ledger") else {
        bail!("hrafnar's run record {id} has no `usage_ledger` field");
    };
    if ledger.is_null() {
        run.ledger = Ledger::Missing;
        run.spend.without_ledger = 1;
        run.spend.stated_incomplete = claude;
        return Ok(());
    }
    let (Some(complete), Some(models)) = (
        ledger.get("complete").and_then(Value::as_bool),
        ledger.get("models").and_then(Value::as_object),
    ) else {
        bail!("hrafnar's run record {id} has a ledger without `complete` or `models`");
    };
    run.ledger = Ledger::Read { complete };
    run.spend.partial = u64::from(!complete);
    run.spend.stated_incomplete = claude && !complete;
    for (model, m) in models {
        let (key, mut spent) = model_spend(&run.harness, model, m)?;
        run.spend.tokens.add(&spent.tokens);
        if claude {
            add_stated(&mut run.spend.stated_usd, spent.stated_usd);
            run.spend.stated_incomplete |= spent.cost_unknown;
        } else {
            // hrafnar's codex `cost_usd` is a placeholder, never a statement.
            spent.stated_usd = None;
        }
        run.spend.models.insert(key, spent);
    }
    Ok(())
}

/// One model's ledger entry. `input` is uncached; `cache_write` is every
/// write, of which the 5m and 1h parts are the split ones.
/// The counters a ledger always carries are required, so a schema change
/// fails the report instead of reading as zero spend. The cache split and
/// reasoning breakdown are optional.
fn model_spend(harness: &str, model: &str, m: &Value) -> Result<(String, HrafnarModel)> {
    let need = |k: &str| {
        m.get(k)
            .and_then(Value::as_u64)
            .with_context(|| format!("hrafnar's ledger for {model} has no counter `{k}`"))
    };
    // An optional field may be absent, never present with the wrong type.
    let bad = |k: &str| anyhow::anyhow!("hrafnar's ledger for {model} has a malformed `{k}`");
    let n = |k: &str| match m.get(k) {
        None => Ok(0),
        Some(v) => v.as_u64().ok_or_else(|| bad(k)),
    };
    let (written, w5, w1) = (
        need("cache_write")?,
        n("cache_write_5m")?,
        n("cache_write_1h")?,
    );
    let unknown_flag = match m.get("cost_unknown") {
        None => false,
        Some(v) => v.as_bool().ok_or_else(|| bad("cost_unknown"))?,
    };
    // A null cost reads as unstated, the side that can only understate.
    let reported = match m.get("cost_usd") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_f64().ok_or_else(|| bad("cost_usd"))?),
    };
    let split_invalid = w5.checked_add(w1).is_none_or(|s| s > written);
    let tokens = Tokens {
        input: need("input")?,
        cache_read: need("cache_read")?,
        cache_write_5m: if split_invalid { 0 } else { w5 },
        cache_write_1h: if split_invalid { 0 } else { w1 },
        cache_write_unclassified: if split_invalid {
            written
        } else {
            written - w5 - w1
        },
        output: need("output")?,
    };
    // hrafnar sums the stated costs and flags any unstated one, so a nonzero
    // figure with `cost_unknown` is a lower bound, not nothing; a zero with
    // it is hrafnar's placeholder for nothing stated.
    let cost_unknown = reported.is_none() || unknown_flag;
    let stated = reported.filter(|&v| !unknown_flag || v > 0.0);
    Ok((
        format!("{harness}:{model}"),
        HrafnarModel {
            harness: harness.to_string(),
            tokens,
            reasoning_output: n("reasoning_output")?,
            stated_usd: stated,
            cost_unknown,
            split_invalid,
        },
    ))
}

/// `YYYY-MM-DDTHH:MM:SS[.fff]Z` as Unix seconds; None for any other shape.
fn epoch_secs(ts: &str) -> Option<f64> {
    let ts = ts.strip_suffix('Z')?;
    let (date, time) = ts.split_once('T')?;
    let mut d = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    if d.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&day) {
        return None;
    }
    let mut t = time.split(':');
    let (h, min, s) = (t.next()?, t.next()?, t.next()?);
    if t.next().is_some() {
        return None;
    }
    let (h, min, s) = (
        h.parse::<i64>().ok()?,
        min.parse::<i64>().ok()?,
        s.parse::<f64>().ok()?,
    );
    // Howard Hinnant's days-from-civil.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    #[allow(clippy::cast_precision_loss)]
    Some((days * 86_400 + h * 3600 + min * 60) as f64 + s)
}

/// What claude stated, labelled as stated; None when it stated nothing.
fn stated(s: &Spend) -> Option<String> {
    let usd = s.stated_usd?;
    let bound = if s.stated_incomplete { " or more" } else { "" };
    Some(format!("${usd:.2}{bound} as claude stated"))
}

fn tokens_line(t: &Tokens) -> String {
    let mut s = format!(
        "input {}, cache read {}, write 5m {}, write 1h {}, output {}",
        t.input, t.cache_read, t.cache_write_5m, t.cache_write_1h, t.output
    );
    if t.cache_write_unclassified > 0 {
        s.push_str(&format!(", write unsplit {}", t.cache_write_unclassified));
    }
    s
}

fn print_models(models: &Models, pad: &str) {
    for (model, s) in models {
        println!(
            "{pad}{model}: {} responses, {}",
            s.responses,
            tokens_line(&s.tokens)
        );
    }
}

fn print_report(r: &Report) {
    println!("== session {}", r.session);
    println!("tokens only: orchestrate prices none; dollars appear only as claude stated them");
    println!("\nClaude Code transcripts (responses counted once by message id):");
    for s in &r.streams {
        println!("  {}  {}", s.handle, s.description);
        print_models(&s.models, "    ");
        let g = &s.gaps;
        println!(
            "    gaps: {} pairs measured, {} over 5m, {} over 1h",
            g.pairs, g.over_5m, g.over_1h
        );
        if g.over_5m > 0 {
            println!("    after gaps over 5m: {}", tokens_line(&g.after_5m));
        }
        let mut notes = Vec::new();
        if s.shared > 0 {
            notes.push(format!("{} shared with another stream", s.shared));
        }
        if s.unidentified_rows > 0 {
            notes.push(format!(
                "{} rows without a message id, not counted",
                s.unidentified_rows
            ));
        }
        if s.conflicting > 0 {
            notes.push(format!(
                "{} responses whose rows disagree, not counted",
                s.conflicting
            ));
        }
        if !notes.is_empty() {
            println!("    {}", notes.join("; "));
        }
        println!("    stream: {}", tokens_line(&s.tokens));
    }
    if !r.shared.models.is_empty() {
        println!("  shared between selected streams, counted once:");
        print_models(&r.shared.models, "    ");
    }
    if !r.shared_outside.models.is_empty() {
        println!("  shared with streams not selected, left out of the figures below:");
        print_models(&r.shared_outside.models, "    ");
    }
    if r.main_excluded {
        println!("  the session's own stream names no item, so --item leaves it out");
    }
    for h in &r.naming_several {
        println!("  {h} names several of the items; counted once, not split between them");
    }
    println!("  transcripts: {}", tokens_line(&r.native));
    println!("\nhrafnar invocations recorded under this session, each with its own ledger:");
    let h = &r.hrafnar;
    if h.available {
        print_runs(&r.session, &h.runs);
        print_groups("item", &h.by_item);
        print_groups("role", &h.by_role);
        println!("  hrafnar: {}", spend_line(&h.spend));
        for (key, m) in &h.spend.models {
            println!("    {key}: {}", m.tokens_line());
        }
        println!(
            "  codex states no cost. A run whose parent is the session is grouped under the \
             agent hrafnar recorded as launching it; one launched without --launch-id has none"
        );
    } else {
        println!("  hrafnar could not be asked; its runs are not counted");
    }
    println!(
        "\nrecorded tokens, both sources: {} ({} in all){} (assumes no response is in both \
         sources; the exclusions noted above are left out)\n",
        tokens_line(&r.total),
        r.total.total(),
        if !r.hrafnar.available || r.hrafnar.spend.incomplete() {
            " or more"
        } else {
            ""
        }
    );
}

/// Invocations, what made them a lower bound, their tokens and what claude
/// stated.
fn spend_line(s: &Spend) -> String {
    let mut gaps = Vec::new();
    for (n, what) in [
        (s.without_ledger, "without a ledger"),
        (s.partial, "partial"),
        (s.unjoinable, "not joined to a run record"),
        (s.unsupported, "on a harness with no ledger"),
    ] {
        if n > 0 {
            gaps.push(format!("{n} {what}"));
        }
    }
    let mut line = format!("{} invocations", s.invocations);
    if !gaps.is_empty() {
        line.push_str(&format!(" ({})", gaps.join(", ")));
    }
    let bound = if s.incomplete() { " or more" } else { "" };
    line.push_str(&format!(", {} tokens{bound}", s.tokens.total()));
    if let Some(st) = stated(s) {
        line.push_str(&format!(", {st}"));
    }
    line
}

fn print_groups(key: &str, groups: &[Group]) {
    println!("  by {key}:");
    if groups.is_empty() {
        println!("    (no invocations)");
    }
    for g in groups {
        println!(
            "    {}: {}",
            g.value.as_deref().unwrap_or("(none)"),
            spend_line(&g.spend)
        );
    }
}

/// Roots with no hrafnar parent, grouped under the agent that launched them
/// in order of first appearance, and the roots shown at the top only because
/// their parent is unselected, missing or ambiguous. Those are not grouped:
/// their caller launched a nested run, and they keep their parent note.
type Placed = (Vec<(String, Vec<usize>)>, Vec<usize>);

fn by_caller(session: &str, runs: &[Run], roots: &[usize]) -> Placed {
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    let mut detached = Vec::new();
    for &i in roots {
        if runs[i].parent_run.is_some() {
            detached.push(i);
            continue;
        }
        let heading = runs[i].caller.heading(session);
        match groups.iter_mut().find(|(h, _)| *h == heading) {
            Some((_, g)) => g.push(i),
            None => groups.push((heading, vec![i])),
        }
    }
    (groups, detached)
}

/// The selected runs as a tree by `parent_run`, each with its own spend.
fn print_runs(session: &str, runs: &[Run]) {
    // Only an id listed once can be a parent: a duplicated one names no
    // single run.
    let mut ids: HashMap<&str, Option<usize>> = HashMap::new();
    for (i, r) in runs.iter().enumerate() {
        if let Some(id) = r.run_id.as_deref() {
            ids.entry(id).and_modify(|e| *e = None).or_insert(Some(i));
        }
    }
    let parent = |r: &Run| {
        r.parent_run
            .as_deref()
            .filter(|_| !r.parent_ambiguous)
            .and_then(|p| ids.get(p).copied().flatten())
    };
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); runs.len()];
    let mut roots = Vec::new();
    for (i, r) in runs.iter().enumerate() {
        match parent(r) {
            Some(p) if p != i => children[p].push(i),
            _ => roots.push(i),
        }
    }
    let mut shown = vec![false; runs.len()];
    let mut order = Vec::new();
    let mut walk = |root: usize, cycle: bool, order: &mut Vec<_>| {
        let mut stack = vec![(root, 0)];
        while let Some((i, depth)) = stack.pop() {
            if shown[i] {
                continue;
            }
            shown[i] = true;
            order.push((i, depth, cycle && depth == 0));
            for &c in children[i].iter().rev() {
                stack.push((c, depth + 1));
            }
        }
    };
    let (groups, detached) = by_caller(session, runs, &roots);
    let mut headings = Vec::new();
    for (heading, group) in groups {
        headings.push((order.len(), heading));
        group.into_iter().for_each(|i| walk(i, false, &mut order));
    }
    detached
        .into_iter()
        .for_each(|i| walk(i, false, &mut order));
    // Runs left unshown hang off a loop of parent links that reaches no
    // root. Climb from one to a run on the loop and enter there, so what
    // hangs off the loop is nested under it rather than taken for part of
    // it.
    for i in 0..runs.len() {
        let mut on_loop = i;
        let mut climbed = vec![false; runs.len()];
        while !climbed[on_loop] {
            climbed[on_loop] = true;
            match parent(&runs[on_loop]) {
                Some(p) => on_loop = p,
                None => break,
            }
        }
        walk(on_loop, true, &mut order);
    }
    if order.is_empty() {
        println!("  (no invocations)");
    }
    let mut in_group = false;
    for (n, (i, depth, cycle)) in order.into_iter().enumerate() {
        if let Some((_, h)) = headings.iter().find(|(at, _)| *at == n) {
            println!("  {h}:");
            in_group = true;
        }
        let r = &runs[i];
        if depth == 0 && r.parent_run.is_some() {
            in_group = false;
        }
        let pad = "  ".repeat(depth + 1 + usize::from(in_group));
        let from = if depth > 0 {
            String::new()
        } else if cycle {
            "  [in a parent_run cycle]".to_string()
        } else {
            match (&r.parent_run, r.parent_listed) {
                (None, _) => String::new(),
                (Some(p), _) if r.run_id.as_ref() == Some(p) => "  [its own parent]".to_string(),
                (Some(p), _) if r.parent_ambiguous => {
                    format!("  [parent {p}, listed more than once]")
                }
                (Some(p), true) => format!("  [parent {p}, not selected]"),
                (Some(p), false) => format!("  [parent {p}, not in the listing]"),
            }
        };
        let labels = format!(
            "item={} role={}",
            r.item.as_deref().unwrap_or("-"),
            r.role.as_deref().unwrap_or("-")
        );
        println!(
            "{pad}{} {} {} {} {labels}{from}",
            r.timestamp.as_deref().unwrap_or("?"),
            r.harness,
            r.kind,
            r.run_id.as_deref().unwrap_or("(no run id)"),
        );
        println!("{pad}  {}", run_spend(r));
    }
}

/// One run's own spend, or why it has none.
fn run_spend(r: &Run) -> String {
    match &r.ledger {
        Ledger::Read { complete } => {
            let mut s = r
                .spend
                .models
                .iter()
                .map(|(k, m)| {
                    let bad = if m.split_invalid {
                        " (its 5m and 1h writes exceed its writes: counted unsplit)"
                    } else {
                        ""
                    };
                    format!("{k}: {}{bad}", m.tokens_line())
                })
                .collect::<Vec<_>>()
                .join("; ");
            if s.is_empty() {
                s = "no spend".to_string();
            }
            if !complete {
                s.push_str(" (partial)");
            }
            match stated(&r.spend) {
                Some(st) => format!("{s}; {st}"),
                None => s,
            }
        }
        Ledger::Missing => "no ledger recorded".to_string(),
        Ledger::Unjoinable { reason } => format!("not counted: {reason}"),
        Ledger::Unsupported => "no ledger on this harness".to_string(),
    }
}

#[cfg(test)]
mod tests;
