use super::records::{Ask, Found};
use super::*;

fn q(args: &[&str]) -> Query {
    parse(args).expect("parses")
}

#[test]
fn parses_sessions_items_and_grep() {
    assert_eq!(
        q(&[
            "abc", "def", "--item", "BUG-1", "--grep", "L3", "--item", "BUG-2"
        ]),
        Query {
            sessions: vec!["abc".into(), "def".into()],
            items: vec!["BUG-1".into(), "BUG-2".into()],
            mode: Mode::Grep {
                pattern: "L3".into(),
                tree: false
            },
            json: false,
        }
    );
    assert_eq!(
        q(&["abc", "--show", "--agent", "h1", "--tail", "5", "--json"]).mode,
        Mode::Show(Show {
            agent: Some("h1".into()),
            page: Page::Tail(5),
            full: false
        })
    );
    assert_eq!(
        q(&["abc", "--show", "--from", "40"]).mode,
        Mode::Show(Show {
            agent: None,
            page: Page::From {
                from: 40,
                limit: PAGE
            },
            full: false
        })
    );
}

#[test]
fn refuses_what_does_not_fit_together() {
    for args in [
        &[][..],
        &["abc", "--grep"],
        &["abc", "--bogus"],
        &["abc", "--tree"],
        &["abc", "--grep", "x", "--tree", "--item", "B"],
        &["abc", "--tail", "3"],
        &["abc", "def", "--show"],
        &["abc", "--show", "--tail", "3", "--from", "2"],
        &["abc", "--show", "--tail", "3", "--limit", "2"],
        &["abc", "--show", "--from", "0"],
        &["abc", "--grep", "a", "--grep", "b"],
    ] {
        parse(args).expect_err(&format!("{args:?}"));
    }
}

#[test]
fn an_item_matches_a_word_or_a_merged_part() {
    let items = vec!["FMT-016".to_string()];
    assert!(names_an_item("Scout FMT-016+FMT-017 inventory", &items));
    assert!(names_an_item("Implement FMT-016 under spar", &items));
    assert!(!names_an_item("Implement FMT-0161 under spar", &items));
}

#[test]
fn iso_utc_converts_epochs() {
    assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
    assert_eq!(iso_utc(951_782_400), "2000-02-29T00:00:00Z");
    assert_eq!(iso_utc(1_796_992_132), "2026-12-11T12:28:52Z");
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
    record_as("user", ts, text)
}

fn record_as(role: &str, ts: &str, text: &str) -> String {
    let r = serde_json::json!({
        "type": role,
        "timestamp": ts,
        "message": {"role": role, "content": [{"type": "text", "text": text}]},
    });
    format!("{r}\n")
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().expect("has parent")).expect("mkdir");
    fs::write(path, text).expect("write");
}

fn items(items: &[&str]) -> Vec<String> {
    items.iter().map(ToString::to_string).collect()
}

fn sessions(agent: &Agent) -> Vec<&str> {
    agent.mentions.iter().map(|m| m.session.as_str()).collect()
}

/// Records held in memory: session, run and launch objects by ID.
#[derive(Default)]
struct Fake {
    sessions: Vec<(String, Value)>,
    runs: Vec<(String, Value)>,
    launches: Vec<(String, Value)>,
}

impl Records for Fake {
    fn available(&self) -> bool {
        true
    }

    fn ask(&mut self, ask: Ask) -> Result<Found> {
        let (list, id) = match ask {
            Ask::Session(id) => (&self.sessions, id),
            Ask::Run(id) => (&self.runs, id),
            Ask::Launch(id) => (&self.launches, id),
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
    let agents = collect(&projects, "s1", &[], &mut fake).expect("collects");
    let main = agents.iter().find(|a| a.is_main).expect("main shown");
    assert!(
        main.mentions.is_empty(),
        "c2 is in the record: {:?}",
        main.mentions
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
        a1.mentions[0].evidence,
        Evidence::Recorded {
            edges: vec![("r1".into(), "s1-inv".into()), ("r1".into(), "r2".into())]
        },
        "every recorded edge into c1, each with its exact parent run"
    );
}

/// A run's outcome comes from its own record, its start from its launch.
#[test]
fn a_run_carries_its_outcome() {
    let projects = fixture("outcome");
    let mut fake = none().session("cx", vec![child("r1", Some("c1"))]);
    fake.runs.push((
        "r1".into(),
        serde_json::json!({
            "run_id": "r1", "children": [], "timestamp": "2026-12-11T12:29:14Z",
            "launch": "L1", "response": "half", "error": null,
            "digest": {"exit_code": 0, "captured": false},
        }),
    ));
    fake.launches.push((
        "L1".into(),
        serde_json::json!({"launch": "L1", "started_epoch": 1_796_992_132}),
    ));
    let agents = collect(&projects, "cx", &[], &mut fake).expect("collects");
    let run = &agents[0].record.as_ref().expect("record")[0].children[0];
    assert_eq!(
        run.outcome,
        Some(records::Outcome {
            completed: Some("2026-12-11T12:29:14Z".into()),
            launch_started_epoch: Some(1_796_992_132),
            exit_code: Some(0),
            captured: Some(false),
            error: None,
            response: Some("half".into()),
        })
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
    let agents = collect(&projects, "s1", &[], &mut fake).expect("collects");
    assert_eq!(agents.len(), 1);
    let m = &agents[0].mentions;
    let Evidence::Unconfirmed { history } = &m[0].evidence else {
        panic!("{m:?}");
    };
    assert_eq!(history[0].children[0].session.as_deref(), Some("kc"));
    assert_eq!(m[1].evidence, Evidence::NoRecord);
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
    let agents = collect(&projects, "s1", &[], &mut fake).expect("collects");
    let a1 = agents.iter().find(|a| !a.is_main).expect("agent");
    let evidence: Vec<&Evidence> = a1.mentions.iter().map(|m| &m.evidence).collect();
    assert_eq!(
        evidence,
        vec![&Evidence::NoRecord, &Evidence::NoRecord],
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

/// Records that fail on any question.
struct Refuse;
impl Records for Refuse {
    fn available(&self) -> bool {
        true
    }
    fn ask(&mut self, _: Ask) -> Result<Found> {
        bail!("asked")
    }
}

fn grep_query(tree: bool) -> Query {
    Query {
        sessions: vec!["s1".into()],
        items: Vec::new(),
        mode: Mode::Grep {
            pattern: "needle".into(),
            tree,
        },
        json: false,
    }
}

/// A grep without --tree reads local transcripts only and never asks
/// hrafnar; hits carry the entry they are in.
#[test]
fn grep_never_asks_hrafnar() {
    let projects = fixture("grep");
    write(
        &projects.join("proj/s1.jsonl"),
        &format!(
            "{}{}",
            record("t1", "nothing"),
            record_as("assistant", "t2", "a needle here")
        ),
    );
    let report = grep(
        &projects,
        "s1",
        &grep_query(false),
        "needle",
        false,
        &mut Refuse,
    )
    .expect("no lookup");
    assert_eq!(report.hits.len(), 1);
    assert_eq!(
        (report.hits[0].entry, report.hits[0].kind),
        (2, Kind::Assistant)
    );
    assert_eq!(report.coverage.len(), 1);
}

/// --tree searches each Claude session the record confirms, once, and lists
/// the others with the reason; a native root says its runs were not
/// enumerated.
#[test]
fn grep_tree_searches_confirmed_sessions_and_says_what_it_skipped() {
    let projects = fixture("grep-tree");
    write(&projects.join("proj/s1.jsonl"), &record("t1", "root"));
    let child_path = projects.join("elsewhere/cc.jsonl");
    write(&child_path, &record("t2", "the needle"));
    let mut claude_child = child("r2", Some("cc"));
    claude_child["harness"] = "claude".into();
    let mut fake = none()
        .session("s1", vec![child("r1", Some("cx")), claude_child])
        .run("r1", vec![child("r9", Some("cx"))])
        .run("r9", vec![])
        .run("r2", vec![]);
    fake.sessions.push((
        "cc".into(),
        serde_json::json!({"session_id": "cc", "harness": "claude",
            "transcript": {"status": "found", "path": child_path}}),
    ));
    fake.sessions.push((
        "cx".into(),
        serde_json::json!({"session_id": "cx", "harness": "codex",
            "transcript": {"status": "found", "path": "/x/rollout.jsonl"}}),
    ));
    let report = grep(
        &projects,
        "s1",
        &grep_query(true),
        "needle",
        true,
        &mut fake,
    )
    .expect("greps");
    assert_eq!(report.hits.len(), 1);
    assert_eq!(report.hits[0].source, "hrafnar claude cc");
    let skipped: Vec<&str> = report
        .coverage
        .iter()
        .filter(|c| !c.searched)
        .map(|c| c.source.as_str())
        .collect();
    assert_eq!(
        skipped,
        vec!["hrafnar codex cx"],
        "cx once, though two runs"
    );
    let report = grep(
        &projects,
        "s1",
        &grep_query(true),
        "needle",
        true,
        &mut none(),
    )
    .expect("native root");
    assert!(
        report.coverage.iter().any(|c| !c.searched
            && c.reason
                .as_deref()
                .is_some_and(|r| r.contains("not enumerated"))),
        "{:?}",
        report.coverage
    );
}

/// A tool call's strings are searched as written: a pattern spanning lines
/// of a command matches, and a hrafnar header inside one is found.
#[test]
fn a_calls_strings_are_searched_as_written() {
    let projects = fixture("call-text");
    let call = serde_json::json!({"type": "assistant", "timestamp": "t1", "message": {"content": [
        {"type": "tool_use", "name": "Bash",
         "input": {"command": "echo 'a\nb'\n--- codex ---\nsession: c9\n"}}]}});
    write(&projects.join("proj/s1.jsonl"), &format!("{call}\n"));
    let report = grep(
        &projects,
        "s1",
        &grep_query(false),
        "a\nb",
        false,
        &mut Refuse,
    )
    .expect("greps");
    assert_eq!(report.hits.len(), 1);
    let agents = collect(&projects, "s1", &[], &mut none()).expect("collects");
    assert_eq!(sessions(&agents[0]), vec!["c9"]);
}

/// A recorded root's own invocations carry their outcomes, and a descendant
/// that resumed the root is not searched again.
#[test]
fn a_root_invocation_has_its_outcome_and_is_searched_once() {
    let projects = fixture("root-outcome");
    let path = projects.join("elsewhere/root.jsonl");
    write(&path, &record("t1", "needle"));
    let mut fake = none().session("cr", vec![child("r1", Some("cr"))]);
    fake.sessions[0].1["transcript"] = serde_json::json!({"status": "found", "path": path});
    fake.runs.push((
        "cr-inv".into(),
        serde_json::json!({"run_id": "cr-inv", "children": [], "response": "ok"}),
    ));
    let mut resumed = child("r1", Some("cr"));
    resumed["harness"] = "claude".into();
    fake.sessions[0].1["invocations"][0]["children"] = serde_json::json!([resumed]);
    fake = fake.run("r1", vec![]);
    let agents = collect(&projects, "cr", &[], &mut fake).expect("collects");
    let inv = &agents[0].record.as_ref().expect("record")[0];
    assert_eq!(
        inv.outcome.as_ref().and_then(|o| o.response.as_deref()),
        Some("ok")
    );
    assert_eq!(agents[0].transcript.as_deref(), Some(path.as_path()));
    let mut q = grep_query(true);
    q.sessions = vec!["cr".into()];
    let report = grep(&projects, "cr", &q, "needle", true, &mut fake).expect("greps");
    assert_eq!(report.hits.len(), 1, "{:?}", report.coverage);
}

/// --show pages a subagent's entries and cuts tool results unless --full.
#[test]
fn show_pages_and_cuts() {
    let projects = fixture("show");
    let sub = projects.join("proj/s1/subagents");
    let big = "r".repeat(RESULT_BYTES + 10);
    let lines = [
        record("t1", "brief"),
        format!(
            "{}\n",
            serde_json::json!({"type": "assistant", "timestamp": "t2", "message": {"content": [
                {"type": "tool_use", "name": "Bash", "input": {"command": "ls\n-l"}}]}})
        ),
        format!(
            "{}\n",
            serde_json::json!({"type": "user", "timestamp": "t3", "message": {"content": [
                {"type": "tool_result", "content": big}]}})
        ),
        record_as("assistant", "t4", "done"),
    ];
    write(&sub.join("agent-h1.jsonl"), &lines.concat());
    let show = |page, full| Show {
        agent: Some("agent-h1".into()),
        page,
        full,
    };
    let page = read_page(&projects, "s1", &show(Page::Tail(3), false), &mut Refuse).expect("page");
    assert_eq!(page.total, 4);
    let texts: Vec<&str> = page.entries.iter().map(|e| e.text.as_str()).collect();
    assert_eq!(texts[0], "ls\\n-l");
    assert!(texts[1].ends_with("[+10 bytes]"), "{}", texts[1]);
    assert_eq!(texts[2], "done");
    let page = read_page(
        &projects,
        "s1",
        &show(Page::From { from: 3, limit: 1 }, true),
        &mut Refuse,
    )
    .expect("page");
    assert_eq!(page.entries.len(), 1);
    assert_eq!(page.entries[0].text, big);
}

/// A session hrafnar launched on another harness has no Claude files; its
/// record is enough.
#[test]
fn a_recorded_root_needs_no_claude_files() {
    let projects = fixture("record-only");
    let mut fake = none()
        .session("cx", vec![child("r1", Some("c1"))])
        .run("r1", vec![]);
    let agents = collect(&projects, "cx", &[], &mut fake).expect("collects");
    assert_eq!(agents.len(), 1);
    assert!(agents[0].record.as_ref().is_some_and(|r| r.len() == 1));
    collect(&projects, "-x", &[], &mut none()).expect_err("reads as an option");
    // No Claude projects folder at all is absence, not an error.
    let gone = projects.join("no-such-dir");
    let mut fake = none().session("cx", vec![]);
    let agents = collect(&gone, "cx", &[], &mut fake).expect("record alone");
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
    let agents = collect(&projects, "s1", &[], &mut none()).expect("collects");
    assert_eq!(agents.len(), 1);
    assert!(agents[0].is_main);
    assert_eq!(sessions(&agents[0]), vec!["nested-1"]);
}

#[test]
fn a_lone_session_is_summarized_and_an_unknown_one_fails() {
    let projects = fixture("neither");
    write(
        &projects.join("proj/s1.jsonl"),
        &record("t1", "nothing here"),
    );
    let agents = collect(&projects, "s1", &[], &mut none()).expect("a lone transcript");
    assert_eq!(agents.len(), 1, "summarized though it launched nothing");
    assert_eq!(
        agents[0].first_prompt.as_ref().map(|e| e.text.as_str()),
        Some("nothing here")
    );
    let err = collect(&projects, "absent", &[], &mut none()).expect_err("no session");
    assert!(err.to_string().contains("no session absent"), "{err}");
}

#[test]
fn main_does_not_repeat_a_subagents_runs() {
    let projects = fixture("both");
    let sub = projects.join("proj/s1/subagents");
    write(
        &sub.join("agent-a1.jsonl"),
        &format!(
            "{}{}",
            record("t2", "--- codex ---\nsession: by-agent\n"),
            record_as("assistant", "t5", "all fixed")
        ),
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
    let agents = collect(&projects, "s1", &[], &mut none()).expect("collects");
    assert_eq!(agents.len(), 2);
    assert!(agents[0].is_main, "sorted by start");
    assert_eq!(sessions(&agents[0]), vec!["by-main"]);
    assert_eq!(sessions(&agents[1]), vec!["by-agent"]);
    assert_eq!(
        agents[1].last_text.as_ref().map(|e| e.text.as_str()),
        Some("all fixed")
    );
    let agents = collect(&projects, "s1", &items(&["BUG-1"]), &mut none()).expect("collects");
    assert_eq!(agents.len(), 1, "an item filter leaves main out");
    assert!(!agents[0].is_main);
    // An item no description names is an empty result, since its work may
    // all have run through hrafnar; each item says what it selected and where
    // its hrafnar runs are listed.
    let agents = collect(&projects, "s1", &items(&["BUG-2"]), &mut none()).expect("collects");
    assert!(agents.is_empty());
    let query = Query {
        sessions: vec!["s1".to_string()],
        items: items(&["BUG-1", "BUG-2"]),
        mode: Mode::List,
        json: false,
    };
    let reports = list(&projects, &query, &mut none()).expect("lists");
    let notes: Vec<_> = reports[0]
        .items
        .iter()
        .map(|n| (n.item.as_str(), n.subagents))
        .collect();
    assert_eq!(notes, vec![("BUG-1", 1), ("BUG-2", 0)]);
    assert!(
        reports[0].items[1]
            .unselected
            .contains("--claude-session s1 --label item=BUG-2")
    );
    assert!(collect(&projects, "nowhere", &items(&["BUG-1"]), &mut none()).is_err());
}

/// Several sessions list oldest first.
#[test]
fn sessions_list_oldest_first() {
    let projects = fixture("several");
    write(
        &projects.join("proj/late.jsonl"),
        &record("t9", "--- codex ---\nsession: x\n"),
    );
    write(
        &projects.join("proj/early.jsonl"),
        &record("t1", "--- codex ---\nsession: y\n"),
    );
    let query = Query {
        sessions: vec!["late".into(), "early".into()],
        items: Vec::new(),
        mode: Mode::List,
        json: false,
    };
    let reports = list(&projects, &query, &mut none()).expect("lists");
    let order: Vec<&str> = reports.iter().map(|r| r.session.as_str()).collect();
    assert_eq!(order, vec!["early", "late"]);
}

#[test]
fn a_meta_file_without_a_description_fails() {
    let projects = fixture("bad-meta");
    let sub = projects.join("proj/s1/subagents");
    write(&sub.join("agent-a1.jsonl"), &record("t1", "hi"));
    write(&sub.join("agent-a1.meta.json"), r#"{"model": "x"}"#);
    let err = collect(&projects, "s1", &[], &mut none()).expect_err("no description");
    assert!(err.to_string().contains("description"), "{err}");
}
