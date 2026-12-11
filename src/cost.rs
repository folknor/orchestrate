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
// hrafnar: `hrafnar sessions --usage --all --claude-session SESSION --json`,
// its published report of the claude invocations recorded under the Claude
// Code session that started their tree, subagents' launches included. It
// counts claude runs only, aggregated: which run, and which subagent launched
// it, are not in it (listing a Claude Code session's runs is hrafnar#55).
// `--all` because the session, not the project, is the scope; no `--since`,
// because a session has no window.
//
// Dollars are list-price estimates at one fixed tariff, `RATES`, never the
// bill. hrafnar's buckets are repriced at the same tariff so the two sources
// compare; the cost claude itself reported is shown beside them. Tokens of a
// model or category without a rate are reported as unpriced.
//
// The two sources read different files: the native transcripts are the
// session's and its subagents', and every hrafnar claude run is a session of
// its own. Their sum assumes no response appears in both, which the aggregate
// cannot test, and says so. Sessions are reported one by one with no grand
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

/// The tariff: standard list rates, dollars per million tokens, as Anthropic
/// published them in 2026-12, which Claude Code's own `cost-state` arithmetic
/// reproduces exactly: `scripts/probe_prices.py` collects those records from
/// a projects folder and `scripts/fit_prices.py` recovers the rates, so a
/// new model's are checked the same way. A model not listed is unpriced.
pub const TARIFF: &str = "Anthropic standard list rates as of 2026-12";

#[derive(Debug, Clone, Copy)]
struct Rates {
    input: f64,
    output: f64,
    read: f64,
    write_5m: f64,
    write_1h: f64,
}

/// Each model's rates, by the model id the transcripts and hrafnar record. A
/// dated id matches its family's entry.
const RATES: [(&str, Rates); 5] = [
    ("claude-opus-5-5", rates(4.0, 20.0, 0.2, 5.0, 8.0)),
    ("claude-sonnet-5-5", rates(2.0, 10.0, 0.1, 2.5, 4.0)),
    ("claude-fable-5-2", rates(8.0, 40.0, 0.2, 10.0, 16.0)),
    ("claude-sonnet-5", rates(2.0, 10.0, 0.2, 2.5, 4.0)),
    ("claude-haiku-4-5", rates(1.0, 5.0, 0.1, 1.25, 2.0)),
];

const fn rates(input: f64, output: f64, read: f64, write_5m: f64, write_1h: f64) -> Rates {
    Rates {
        input,
        output,
        read,
        write_5m,
        write_1h,
    }
}

fn rates_of(model: &str) -> Option<Rates> {
    RATES.iter().find_map(|(name, r)| {
        let dated = model.strip_prefix(name).is_some_and(|rest| {
            rest.starts_with('-') && rest[1..].chars().all(|c| c.is_ascii_digit())
        });
        (model == *name || dated).then_some(*r)
    })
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

/// Dollars at the tariff for what it prices, and the tokens it does not.
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize)]
pub struct Priced {
    pub dollars: f64,
    pub unpriced_tokens: u64,
}

impl Priced {
    fn add(&mut self, o: Priced) {
        self.dollars += o.dollars;
        self.unpriced_tokens += o.unpriced_tokens;
    }
}

fn price(model: &str, t: &Tokens) -> Priced {
    let Some(r) = rates_of(model) else {
        return Priced {
            dollars: 0.0,
            unpriced_tokens: t.total(),
        };
    };
    #[allow(clippy::cast_precision_loss)]
    let m = |n: u64, rate: f64| n as f64 * rate / 1e6;
    Priced {
        dollars: m(t.input, r.input)
            + m(t.output, r.output)
            + m(t.cache_read, r.read)
            + m(t.cache_write_5m, r.write_5m)
            + m(t.cache_write_1h, r.write_1h),
        unpriced_tokens: t.cache_write_unclassified,
    }
}

/// Tokens and responses of one model.
#[derive(Debug, Default, Clone, Serialize)]
pub struct ModelSpend {
    pub responses: usize,
    pub tokens: Tokens,
    pub priced: Priced,
}

type Models = BTreeMap<String, ModelSpend>;

fn charge(models: &mut Models, model: &str, t: &Tokens) {
    let s = models.entry(model.to_string()).or_default();
    s.responses += 1;
    s.tokens.add(t);
    s.priced.add(price(model, t));
}

fn priced(models: &Models) -> Priced {
    let mut p = Priced::default();
    for s in models.values() {
        p.add(s.priced);
    }
    p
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
    pub priced: Priced,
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
    pub priced: Priced,
}

#[derive(Debug, Default, Serialize)]
pub struct Hrafnar {
    /// False when hrafnar could not be asked.
    pub available: bool,
    pub by_item: Vec<Group>,
    /// Absent when more than one item is selected: per-item role reads would
    /// not share one snapshot.
    pub by_role: Option<Vec<Group>>,
    /// The role read's invocations differ from the item read's.
    pub reads_disagree: bool,
    pub invocations: u64,
    pub without_ledger: u64,
    pub partial: u64,
    pub models: BTreeMap<String, HrafnarModel>,
    pub reported_usd: f64,
    /// Some model's reported cost was missing.
    pub reported_incomplete: bool,
    pub priced: Priced,
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct Group {
    /// The label's value; None for invocations without the label.
    pub value: Option<String>,
    pub invocations: u64,
    pub without_ledger: u64,
    pub partial: u64,
    pub models: BTreeMap<String, HrafnarModel>,
    pub priced: Priced,
    pub reported_usd: f64,
    pub reported_incomplete: bool,
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct HrafnarModel {
    pub tokens: Tokens,
    /// The cost claude reported, summed where it reported one.
    pub reported_usd: f64,
    /// Some invocation's cost was not reported.
    pub reported_incomplete: bool,
    pub partial: bool,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub session: String,
    pub tariff: &'static str,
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
    pub native: Priced,
    pub hrafnar: Hrafnar,
    /// `native` plus hrafnar's repriced figure, assuming no response is in
    /// both.
    pub total: Priced,
}

/// hrafnar's usage report, behind a trait so tests answer without a hrafnar.
pub trait Usage {
    /// The report for invocations under `session`, grouped by label `key`,
    /// narrowed to `item` when given. None when hrafnar cannot be asked.
    fn report(&mut self, session: &str, key: &str, item: Option<&str>) -> Result<Option<Value>>;
}

#[derive(Default)]
pub struct HrafnarUsage {
    missing: bool,
}

impl Usage for HrafnarUsage {
    fn report(&mut self, session: &str, key: &str, item: Option<&str>) -> Result<Option<Value>> {
        if self.missing {
            return Ok(None);
        }
        let mut args = vec![
            "sessions".to_string(),
            "--usage".to_string(),
            "--all".to_string(),
            format!("--claude-session={session}"),
            format!("--by=label:{key}"),
            "--json".to_string(),
        ];
        if let Some(item) = item {
            args.push(format!("--label=item={item}"));
        }
        let out = match Command::new("hrafnar").args(&args).output() {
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
            bail!("hrafnar sessions --usage: {}", stderr.trim());
        }
        for line in stderr.lines() {
            eprintln!("{line}");
        }
        let v = serde_json::from_slice(&out.stdout).context("parsing hrafnar's usage report")?;
        Ok(Some(v))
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
    if !items.is_empty() && !all.iter().any(|s| s.3) {
        bail!("no subagent of session {session} matches");
    }
    let mut read = Vec::new();
    for (_, _, path, _) in &all {
        let text =
            fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        read.push(responses(&text));
    }
    let seen = ids(&read);
    let mut out = Report {
        session: session.to_string(),
        tariff: TARIFF,
        streams: Vec::new(),
        shared: Shared::default(),
        shared_outside: Shared::default(),
        naming_several: Vec::new(),
        main_excluded: !items.is_empty() && located.main.is_some(),
        native: Priced::default(),
        hrafnar: Hrafnar::default(),
        total: Priced::default(),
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
        stream.priced = priced(&stream.models);
        out.native.add(stream.priced);
        out.streams.push(stream);
    }
    out.shared.priced = priced(&out.shared.models);
    out.shared_outside.priced = priced(&out.shared_outside.models);
    out.native.add(out.shared.priced);
    out.hrafnar = hrafnar(session, items, usage)?;
    out.total = out.native;
    out.total.add(out.hrafnar.priced);
    Ok(out)
}

/// hrafnar's figure: one read grouped by item for the headline, and a second
/// grouped by role when it covers the same invocations.
fn hrafnar(session: &str, items: &[String], usage: &mut dyn Usage) -> Result<Hrafnar> {
    let mut h = Hrafnar::default();
    let Some(v) = usage.report(session, "item", None)? else {
        return Ok(h);
    };
    h.available = true;
    h.by_item = groups(&v)?
        .into_iter()
        .filter(|g| items.is_empty() || g.value.as_ref().is_some_and(|v| items.contains(v)))
        .collect();
    for g in &h.by_item {
        h.invocations += g.invocations;
        h.without_ledger += g.without_ledger;
        h.partial += g.partial;
        h.reported_usd += g.reported_usd;
        h.reported_incomplete |= g.reported_incomplete;
        h.priced.add(g.priced);
        for (m, s) in &g.models {
            let e = h.models.entry(m.clone()).or_default();
            e.tokens.add(&s.tokens);
            e.partial |= s.partial;
            e.reported_usd += s.reported_usd;
            e.reported_incomplete |= s.reported_incomplete;
        }
    }
    if items.len() <= 1
        && let Some(v) = usage.report(session, "role", items.first().map(String::as_str))?
    {
        let roles = groups(&v)?;
        h.reads_disagree = roles.iter().map(|g| g.invocations).sum::<u64>() != h.invocations;
        h.by_role = Some(roles);
    }
    Ok(h)
}

fn groups(v: &Value) -> Result<Vec<Group>> {
    let Some(list) = v
        .get("by_label")
        .and_then(|b| b.get("groups"))
        .and_then(Value::as_array)
    else {
        bail!("hrafnar's usage report has no `by_label.groups`");
    };
    let n = |g: &Value, k: &str| g.get(k).and_then(Value::as_u64).unwrap_or(0);
    let mut out = Vec::new();
    for g in list {
        let mut group = Group {
            value: g.get("value").and_then(Value::as_str).map(str::to_string),
            invocations: n(g, "invocations"),
            without_ledger: n(g, "without_ledger"),
            partial: n(g, "partial"),
            ..Group::default()
        };
        if let Some(models) = g.get("models").and_then(Value::as_object) {
            for (model, m) in models {
                let tokens = Tokens {
                    input: n(m, "input"),
                    cache_read: n(m, "cache_read"),
                    cache_write_5m: n(m, "cache_write_5m"),
                    cache_write_1h: n(m, "cache_write_1h"),
                    cache_write_unclassified: n(m, "cache_write_unclassified"),
                    output: n(m, "output"),
                };
                let reported = m.get("cost_usd").and_then(Value::as_f64);
                group.priced.add(price(model, &tokens));
                match reported {
                    Some(d) => group.reported_usd += d,
                    None => group.reported_incomplete = true,
                }
                group.models.insert(
                    model.clone(),
                    HrafnarModel {
                        tokens,
                        reported_usd: reported.unwrap_or(0.0),
                        reported_incomplete: reported.is_none(),
                        partial: m.get("partial").and_then(Value::as_bool) == Some(true),
                    },
                );
            }
        }
        out.push(group);
    }
    Ok(out)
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

fn dollars(p: Priced) -> String {
    if p.unpriced_tokens > 0 {
        format!("${:.2} (+{} unpriced tokens)", p.dollars, p.unpriced_tokens)
    } else {
        format!("${:.2}", p.dollars)
    }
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
            "{pad}{model}: {} responses, {}: {}",
            s.responses,
            tokens_line(&s.tokens),
            dollars(s.priced)
        );
    }
}

fn print_report(r: &Report) {
    println!("== session {}", r.session);
    println!(
        "dollars are list-price estimates ({}), not the bill",
        r.tariff
    );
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
        println!("    stream: {}", dollars(s.priced));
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
    println!("  transcripts: {}", dollars(r.native));
    println!("\nhrafnar claude invocations recorded under this session:");
    let h = &r.hrafnar;
    if h.available {
        print_groups("item", &h.by_item);
        if let Some(roles) = &h.by_role {
            print_groups("role", roles);
            if h.reads_disagree {
                println!("  (the role read counts other invocations than the item read)");
            }
        } else {
            println!("  by role: not shown for several items");
        }
        let reported = if h.reported_incomplete {
            format!("${:.2} or more", h.reported_usd)
        } else {
            format!("${:.2}", h.reported_usd)
        };
        println!(
            "  hrafnar: {} invocations ({} without a ledger, {} partial), {} at list rates, \
             {reported} as claude reported",
            h.invocations,
            h.without_ledger,
            h.partial,
            dollars(h.priced)
        );
        println!(
            "  not counted: runs on other harnesses (hrafnar counts claude only); which \
             subagent launched which run is not published (hrafnar#55)"
        );
    } else {
        println!("  hrafnar could not be asked; its runs are not counted");
    }
    println!(
        "\ntotal: {} (assumes no response is in both sources)\n",
        dollars(r.total)
    );
}

fn print_groups(key: &str, groups: &[Group]) {
    println!("  by {key}:");
    if groups.is_empty() {
        println!("    (no invocations)");
    }
    for g in groups {
        println!(
            "    {}: {} invocations, {} at list rates",
            g.value.as_deref().unwrap_or("(none)"),
            g.invocations,
            dollars(g.priced)
        );
    }
}

#[cfg(test)]
mod tests;
