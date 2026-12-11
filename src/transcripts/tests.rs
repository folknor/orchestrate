use super::records::{Ask, Found, Read};
use super::*;

fn q(args: &[&str]) -> Query {
    parse(args).expect("parses")
}

#[test]
fn parses_sessions_items_and_grep() {
    assert_eq!(
        q(&[
            "abc", "def", "--item", "BUG-1", "--grep", "L3", "--item", "BUG-2", "--tree"
        ]),
        Query {
            sessions: vec!["abc".into(), "def".into()],
            items: vec!["BUG-1".into(), "BUG-2".into()],
            mode: Mode::Grep {
                pattern: "L3".into(),
                tree: true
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
        q(&["abc", "--show", "--from", "0"]).mode,
        Mode::Show(Show {
            agent: None,
            page: Page::From {
                from: 0,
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
        &["abc", "--tail", "3"],
        &["abc", "def", "--show"],
        &["abc", "--show", "--tail", "3", "--from", "2"],
        &["abc", "--show", "--tail", "3", "--limit", "2"],
        &["abc", "--show", "--tail", "0"],
        &["abc", "--show", "--from", "-1"],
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

fn items(items: &[&str]) -> Vec<String> {
    items.iter().map(ToString::to_string).collect()
}

fn sessions(agent: &Agent) -> Vec<&str> {
    agent.mentions.iter().map(|m| m.session.as_str()).collect()
}

/// An entry as hrafnar publishes it.
fn e(kind: &str, ts: &str, text: &str) -> Value {
    serde_json::json!({ "kind": kind, "timestamp": ts, "text": text })
}

/// Records held in memory: session and run objects by ID, the
/// listing, and transcript pages by session and agent.
#[derive(Default)]
struct Fake {
    inventories: std::collections::HashMap<String, Value>,
    sessions: Vec<(String, Value)>,
    runs: Vec<(String, Value)>,
    listing: Vec<Value>,
    transcripts: Vec<((String, Option<String>), Value)>,
    /// Fail on any question of the records; transcripts are still read.
    refuse: bool,
}

impl Records for Fake {
    fn available(&self) -> bool {
        true
    }

    fn ask(&mut self, ask: Ask) -> Result<Found> {
        if self.refuse {
            bail!("asked {ask:?}");
        }
        let (list, id) = match ask {
            Ask::Session(id) => (&self.sessions, id),
            Ask::Run(id) => (&self.runs, id),
            Ask::Listing => {
                return Ok(Found::Record(
                    serde_json::json!({ "invocations": self.listing }),
                ));
            }
        };
        Ok(list
            .iter()
            .find(|(k, _)| k == id)
            .map_or(Found::Absent, |(_, v)| Found::Record(v.clone())))
    }

    fn agents(&mut self, session: &str) -> Result<Option<Inventory>> {
        self.inventories
            .get(session)
            .cloned()
            .map(serde_json::from_value)
            .transpose()
            .context("fake inventory")
    }

    fn transcript(&mut self, session: &str, agent: Option<&str>) -> Result<Read> {
        let key = (session.to_string(), agent.map(str::to_string));
        Ok(self
            .transcripts
            .iter()
            .find(|(k, _)| *k == key)
            .map_or_else(
                || Read::Refused(format!("hrafnar transcript: no {key:?}")),
                |(_, v)| Read::Page(v.clone()),
            ))
    }
}

fn child(run: &str, session: Option<&str>) -> Value {
    serde_json::json!({
        "run_id": run, "session": session, "harness": "codex",
        "kind": "run", "source": "session_log",
    })
}

/// A listing row.
fn row(run: &str, session: &str, parent: Option<&str>, claude: &str, item: Option<&str>) -> Value {
    let labels = match item {
        Some(i) => serde_json::json!({ "item": i }),
        None => serde_json::json!({}),
    };
    serde_json::json!({
        "run_id": run, "session": session, "harness": "codex", "kind": "run",
        "parent_run": parent, "labels": labels, "claude_code_session": claude,
    })
}

impl Fake {
    fn inventory(mut self, session: &str, main: bool, agents: &[(&str, &str)]) -> Self {
        let path = format!("/recorded-config/projects/proj/{session}.jsonl");
        let errors = if main {
            Vec::new()
        } else {
            vec![format!(
                "{path} could not be read: No such file or directory"
            )]
        };
        let agents = agents.iter().map(|(handle, description)| {
            serde_json::json!({"agent_id": handle, "meta": "ok", "description": description})
        }).collect::<Vec<_>>();
        self.inventories.insert(
            session.to_owned(),
            serde_json::json!({
                "path": path, "errors": errors, "complete": main, "agents": agents,
            }),
        );
        self
    }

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

    /// A stream's entries, numbered from 0 as hrafnar numbers them.
    fn stream(mut self, session: &str, agent: Option<&str>, entries: Vec<Value>) -> Self {
        let entries: Vec<Value> = entries
            .into_iter()
            .enumerate()
            .map(|(n, mut e)| {
                e["n"] = n.into();
                e
            })
            .collect();
        let path = format!("/t/{session}-{}.jsonl", agent.unwrap_or("main"));
        self.transcripts.push((
            (session.to_string(), agent.map(str::to_string)),
            serde_json::json!({ "path": path, "entries": entries }),
        ));
        self
    }
}

fn none() -> Fake {
    Fake::default()
}

fn agents_of(session: &str, fake: &mut Fake) -> Vec<Agent> {
    collect(session, &[], fake).expect("collects").0
}

/// A recorded root shows its tree run by run, nested runs included; a
/// subagent naming a recorded session gets a reference to where the
/// record puts it, and the main transcript does not repeat it.
#[test]
fn a_recorded_root_walks_its_runs() {
    let mut fake = none()
        .inventory("s1", true, &[("a1", "Fix BUG-1")])
        .session("s1", vec![child("r1", Some("c1"))])
        .run("r1", vec![child("r2", Some("c2")), child("r3", None)])
        .run("r2", vec![child("r1", Some("c1"))])
        .run("r3", vec![])
        .stream(
            "s1",
            Some("a1"),
            vec![e("assistant", "t2", "--- codex ---\nsession: c1\n")],
        )
        .stream(
            "s1",
            None,
            vec![e("assistant", "t1", "--- codex ---\nsession: c2\n")],
        );
    let agents = agents_of("s1", &mut fake);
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

/// A run's outcome, including its brief and start, comes from its own record.
#[test]
fn a_run_carries_its_outcome() {
    let mut fake = none().session("cx", vec![child("r1", Some("c1"))]);
    fake.runs.push((
        "r1".into(),
        serde_json::json!({
            "run_id": "r1", "children": [], "timestamp": "2026-12-11T12:29:14Z",
            "launch": "L1", "started_epoch": 1_796_992_132, "response": "half", "error": null,
            "digest": {"exit_code": 0, "captured": false},
            "operator_prompt": {"text": "Do X", "chars": 4000, "truncated": true},
        }),
    ));
    let agents = agents_of("cx", &mut fake);
    let run = &agents[0].record.as_ref().expect("record")[0].children[0];
    assert_eq!(
        run.outcome,
        Some(records::Outcome {
            brief: Some(Brief {
                text: "Do X".into(),
                chars: 4000,
                truncated: true
            }),
            session_brief: None,
            completed: Some("2026-12-11T12:29:14Z".into()),
            started_epoch: Some(1_796_992_132),
            exit_code: Some(0),
            captured: Some(false),
            error: None,
            response: Some("half".into()),
        })
    );
    assert!(
        agents[0].unread.is_some(),
        "a transcript hrafnar cannot read leaves the record standing"
    );
}

/// A session named only in text is weighed: hrafnar knowing it shows its
/// history as unconfirmed, hrafnar not knowing it says so.
#[test]
fn a_text_mention_carries_its_evidence() {
    let mut fake = none()
        .inventory("s1", true, &[])
        .session("known", vec![child("k1", Some("kc"))])
        .run("k1", vec![])
        .stream(
            "s1",
            None,
            vec![e(
                "user",
                "t1",
                "--- claude ---\nsession: known\n--- codex ---\nsession: forged\n",
            )],
        );
    let agents = agents_of("s1", &mut fake);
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
    let mut audit = child("r2", Some("c2"));
    audit["source"] = "audit".into();
    audit["kind"] = Value::Null;
    let mut fake = none()
        .inventory("s1", false, &[("a1", "x")])
        .session("s1", vec![child("r1", Some("c1")), audit])
        .run("r1", vec![])
        .stream(
            "s1",
            Some("a1"),
            vec![e(
                "assistant",
                "t2",
                "--- claude ---\nsession: c1\n--- codex ---\nsession: c2\n",
            )],
        );
    let agents = agents_of("s1", &mut fake);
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

/// A Claude Code session hrafnar did not launch: the runs listed under it
/// are walked, an orphan kept with its missing parent, a run reached under
/// another seed shown there only, and a mention of one of their sessions is
/// listed evidence.
#[test]
fn a_native_root_walks_the_runs_listed_under_it() {
    let mut fake = none()
        .inventory("s1", true, &[("a1", "Fix BUG-1")])
        .run("r1", vec![child("r2", Some("c2"))])
        .run("r2", vec![])
        .run("r9", vec![child("r1", Some("c1"))])
        .stream(
            "s1",
            Some("a1"),
            vec![e("assistant", "t2", "--- codex ---\nsession: c2\n")],
        )
        .stream("s1", None, vec![e("user", "t1", "go")]);
    fake.listing = vec![
        row("r1", "c1", Some("gone"), "s1", None),
        row("r2", "c2", Some("r1"), "s1", None),
        row("r9", "c9", Some("audit-bridge"), "s1", Some("BUG-1")),
        row("x1", "cx", None, "other", None),
        row("r6", "c6", None, "s1", None),
        row("r8", "c8", Some("r6"), "s1", None),
    ];
    fake.listing[2]["caller"] =
        serde_json::json!({"kind": "agent", "session": "s1", "agent_id": "a1"});
    fake.listing[4]["caller"] = serde_json::json!({"kind": "main", "session": "s1"});
    let agents = agents_of("s1", &mut fake);
    let main = agents.iter().find(|a| a.is_main).expect("main");
    let a1 = agents.iter().find(|a| !a.is_main).expect("agent");
    let launched = a1.launched.as_ref().expect("agent's recorded launches");
    assert_eq!(launched.len(), 1);
    assert_eq!(launched[0].run_id, "r9");
    assert_eq!(launched[0].orphan_of.as_deref(), Some("audit-bridge"));
    assert_eq!(launched[0].children[0].run_id, "r1");
    let launched = main.launched.as_ref().expect("main's recorded launches");
    assert_eq!(launched.len(), 1);
    assert_eq!(launched[0].run_id, "r6");
    assert!(launched[0].unrecorded);
    assert_eq!(main.other_launches.len(), 1);
    assert_eq!(main.other_launches[0].run_id, "r8");
    assert_eq!(main.other_launches[0].orphan_of.as_deref(), Some("r6"));
    assert_eq!(main.other_launches[0].caller, Some(Caller::Unknown));
    assert_eq!(
        a1.mentions[0].evidence,
        Evidence::Listed {
            runs: vec!["r2".into()]
        }
    );

    let (agents, items) = collect("s1", &["BUG-1".into()], &mut fake).expect("filtered");
    assert_eq!(agents.len(), 1);
    assert!(agents[0].launched.is_none());
    assert_eq!(items[0].runs.len(), 1);
    assert_eq!(items[0].runs[0].run_id, "r9");
    assert_eq!(
        items[0].runs[0].caller,
        Some(Caller::parse(&fake.listing[2]).expect("recorded caller"))
    );
}

/// --item selects runs by their effective label, exactly; a selected run's
/// children are context, and one labelled again is shown once, inside.
#[test]
fn an_item_selects_runs_by_label() {
    let mut fake = none()
        .inventory("s1", true, &[])
        .run("r1", vec![child("r2", Some("c2")), child("r3", Some("c3"))])
        .run("r2", vec![])
        .run("r3", vec![])
        .run("r4", vec![]);
    fake.listing = vec![
        row("r1", "c1", None, "s1", Some("A")),
        row("r2", "c2", Some("r1"), "s1", Some("A")),
        row("r3", "c3", Some("r1"), "s1", Some("B")),
        row("r4", "c4", None, "s1", Some("A+B")),
    ];
    let mut nameless = row("x", "c5", None, "s1", Some("A"));
    nameless["run_id"] = Value::Null;
    fake.listing.push(nameless);
    let (agents, notes) = collect("s1", &items(&["A"]), &mut fake).expect("collects");
    assert!(agents.is_empty(), "no subagent; main is left out");
    let note = &notes[0];
    let tops: Vec<&str> = note.runs.iter().map(|r| r.run_id.as_str()).collect();
    assert_eq!(tops, vec!["r1"], "A+B is one value; r2 is inside r1");
    let kids = &note.runs[0].children;
    assert_eq!(kids[0].items, vec!["A".to_string()]);
    assert!(kids[1].items.is_empty(), "r3 is B: context");
    assert!(
        note.unselected
            .as_deref()
            .is_some_and(|u| u.contains("1 run(s)")),
        "{note:?}"
    );
}

/// A message back into a recorded root's session is both one of its
/// invocations and a descendant of the first: selected once.
#[test]
fn a_run_reached_twice_is_selected_once() {
    let mut fake = none()
        .run("cr-inv", vec![child("d1", Some("cd"))])
        .run("d1", vec![child("msg", Some("cr"))])
        .run("msg", vec![]);
    fake.sessions.push((
        "cr".into(),
        serde_json::json!({"session_id": "cr", "harness": "codex", "invocations": [
            {"run_id": "cr-inv", "kind": "run", "source": "session_log", "children": [
                child("d1", Some("cd"))]},
            {"run_id": "msg", "kind": "session", "source": "session_log", "children": []},
        ]}),
    ));
    fake.listing = vec![
        row("cr-inv", "cr", None, "n", Some("A")),
        row("msg", "cr", Some("d1"), "n", Some("A")),
    ];
    for descendant_first in [false, true] {
        if descendant_first {
            let invs = fake.sessions[0].1["invocations"]
                .as_array_mut()
                .expect("list");
            invs.reverse();
        }
        let (_, notes) = collect("cr", &items(&["A"]), &mut fake).expect("collects");
        let tops: Vec<&str> = notes[0].runs.iter().map(|r| r.run_id.as_str()).collect();
        assert_eq!(tops, vec!["cr-inv"], "descendant first: {descendant_first}");
    }
}

/// A grep without --tree reads the session's streams and never asks the
/// records; hits carry the entry they are in.
#[test]
fn grep_never_walks_the_records() {
    let mut fake = none().inventory("s1", true, &[]).stream(
        "s1",
        None,
        vec![
            e("user", "t1", "nothing"),
            e("assistant", "t2", "a needle here"),
        ],
    );
    fake.refuse = true;
    let report = grep("s1", &grep_query(false), "needle", false, &mut fake).expect("no lookup");
    assert_eq!(report.hits.len(), 1);
    assert_eq!(
        (report.hits[0].entry, report.hits[0].kind),
        (1, Kind::Assistant)
    );
    assert_eq!(report.coverage.len(), 1);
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

/// --tree searches each session the record confirms, once, whatever its
/// harness, and lists what hrafnar cannot read with its reason.
#[test]
fn grep_tree_searches_confirmed_sessions_and_says_what_it_skipped() {
    let mut grok = child("r3", Some("cg"));
    grok["harness"] = "grok".into();
    let mut fake = none()
        .inventory("s1", true, &[])
        .session("s1", vec![child("r1", Some("cx")), grok])
        .run("r1", vec![child("r9", Some("cx"))])
        .run("r9", vec![])
        .run("r3", vec![])
        .stream("s1", None, vec![e("user", "t1", "root")])
        .stream("cx", None, vec![e("assistant", "t2", "the needle")]);
    let report = grep("s1", &grep_query(true), "needle", true, &mut fake).expect("greps");
    assert_eq!(report.hits.len(), 1, "cx once, though two runs");
    assert_eq!(report.hits[0].source, "hrafnar codex cx");
    let skipped: Vec<&str> = report
        .coverage
        .iter()
        .filter(|c| !c.searched)
        .map(|c| c.source.as_str())
        .collect();
    assert_eq!(skipped, vec!["hrafnar grok cg"]);
}

/// Under --item, --tree searches the sessions of the item's runs, and each
/// hit says per item how its run stands.
#[test]
fn grep_tree_by_item_relates_each_hit() {
    let mut fake = none()
        .inventory("s1", true, &[])
        .run("r1", vec![child("r2", Some("c1"))])
        .run("r2", vec![])
        .stream(
            "c1",
            None,
            vec![
                serde_json::json!({"kind": "assistant", "text": "needle a", "run_id": "r1"}),
                serde_json::json!({"kind": "assistant", "text": "needle b", "run_id": "r2"}),
                serde_json::json!({"kind": "assistant", "text": "needle c", "run_id": "z"}),
                serde_json::json!({"kind": "assistant", "text": "needle d"}),
            ],
        );
    fake = fake.run("r5", vec![]).stream(
        "c9",
        None,
        vec![serde_json::json!({"kind": "assistant", "text": "needle e", "run_id": "r5"})],
    );
    fake.listing = vec![
        row("r1", "c1", None, "s1", Some("A")),
        row("r2", "c1", Some("r1"), "s1", Some("B")),
        row("r5", "c9", None, "s1", Some("A")),
    ];
    let mut q = grep_query(true);
    q.items = items(&["A", "B"]);
    let report = grep("s1", &q, "needle", true, &mut fake).expect("greps");
    let rels: Vec<Vec<(&str, Relation)>> = report
        .hits
        .iter()
        .map(|h| h.items.iter().map(|(i, r)| (i.as_str(), *r)).collect())
        .collect();
    use Relation::{Context, Match, Other, Unattributed};
    assert_eq!(
        rels,
        vec![
            vec![("A", Match), ("B", Other)],
            vec![("A", Context), ("B", Match)],
            vec![("A", Other), ("B", Other)],
            vec![("A", Unattributed), ("B", Unattributed)],
            vec![("A", Match)],
        ],
        "c9 came into the search for A only"
    );
}

/// A tool call's strings are searched as written: a pattern spanning lines
/// of a command matches, and a hrafnar header inside one is found.
#[test]
fn a_calls_strings_are_searched_as_written() {
    let call = serde_json::json!({"kind": "tool_call", "timestamp": "t1", "name": "Bash",
        "arguments": {"command": "echo 'a\nb'\n--- codex ---\nsession: c9\n"}});
    let mut fake = none()
        .inventory("s1", true, &[])
        .stream("s1", None, vec![call]);
    let report = grep("s1", &grep_query(false), "a\nb", false, &mut fake).expect("greps");
    assert_eq!(report.hits.len(), 1);
    let agents = agents_of("s1", &mut fake);
    assert_eq!(sessions(&agents[0]), vec!["c9"]);
}

/// A recorded root's own invocations carry their outcomes, and a descendant
/// that resumed the root is not searched again.
#[test]
fn a_root_invocation_has_its_outcome_and_is_searched_once() {
    let mut resumed = child("r1", Some("cr"));
    resumed["harness"] = "claude".into();
    let mut fake = none()
        .session("cr", vec![resumed])
        .run("r1", vec![])
        .stream("cr", None, vec![e("user", "t1", "needle")]);
    fake.runs.push((
        "cr-inv".into(),
        serde_json::json!({"run_id": "cr-inv", "children": [], "response": "ok"}),
    ));
    let agents = agents_of("cr", &mut fake);
    let inv = &agents[0].record.as_ref().expect("record")[0];
    assert_eq!(
        inv.outcome.as_ref().and_then(|o| o.response.as_deref()),
        Some("ok")
    );
    assert_eq!(
        agents[0].transcript.as_deref(),
        Some(Path::new("/t/cr-main.jsonl"))
    );
    let mut q = grep_query(true);
    q.sessions = vec!["cr".into()];
    let report = grep("cr", &q, "needle", true, &mut fake).expect("greps");
    assert_eq!(report.hits.len(), 1, "{:?}", report.coverage);
}

/// --show pages a subagent's entries from 0 and cuts tool results unless
/// --full.
#[test]
fn show_pages_and_cuts() {
    let big = "r".repeat(RESULT_BYTES + 10);
    let mut fake = none().stream(
        "s1",
        Some("h1"),
        vec![
            e("user", "t1", "brief"),
            serde_json::json!({"kind": "tool_call", "timestamp": "t2", "name": "Bash",
                "arguments": {"command": "ls\n-l"}}),
            serde_json::json!({"kind": "tool_result", "timestamp": "t3", "content": big}),
            e("assistant", "t4", "done"),
        ],
    );
    let show = |page, full| Show {
        agent: Some("agent-h1".into()),
        page,
        full,
    };
    let page = read_page("s1", &show(Page::Tail(3), false), &mut fake).expect("page");
    assert_eq!(page.total, 4);
    let texts: Vec<&str> = page.entries.iter().map(|e| e.text.as_str()).collect();
    assert_eq!(texts[0], "ls\\n-l");
    assert!(texts[1].ends_with("[+10 bytes]"), "{}", texts[1]);
    assert_eq!(texts[2], "done");
    let page = read_page(
        "s1",
        &show(Page::From { from: 2, limit: 1 }, true),
        &mut fake,
    )
    .expect("page");
    assert_eq!(page.entries.len(), 1);
    assert_eq!(page.entries[0].text, big);
    let err = read_page("s1", &show(Page::Tail(1), false), &mut none()).expect_err("unread");
    assert!(err.to_string().contains("hrafnar transcript"), "{err}");
}

/// A session hrafnar launched on another harness has no Claude files; its
/// record is enough.
#[test]
fn a_recorded_root_needs_no_claude_files() {
    let mut fake = none()
        .session("cx", vec![child("r1", Some("c1"))])
        .run("r1", vec![]);
    let agents = agents_of("cx", &mut fake);
    assert_eq!(agents.len(), 1);
    assert!(agents[0].record.as_ref().is_some_and(|r| r.len() == 1));
    collect("-x", &[], &mut none()).expect_err("reads as an option");
    // No Claude inventory is needed for a recorded root.
    let mut fake = none().session("cx", vec![]);
    let agents = agents_of("cx", &mut fake);
    assert_eq!(
        agents.len(),
        1,
        "a known root with nothing nested is still shown"
    );
}

#[test]
fn a_lone_session_is_summarized_and_an_unknown_one_fails() {
    let mut fake =
        none()
            .inventory("s1", true, &[])
            .stream("s1", None, vec![e("user", "t1", "nothing here")]);
    let agents = agents_of("s1", &mut fake);
    assert_eq!(agents.len(), 1, "summarized though it launched nothing");
    assert_eq!(
        agents[0].first_prompt.as_ref().map(|e| e.text.as_str()),
        Some("nothing here")
    );
    let err = collect("absent", &[], &mut none()).expect_err("no session");
    assert!(err.to_string().contains("no session absent"), "{err}");
}

#[test]
fn main_does_not_repeat_a_subagents_runs() {
    let mut fake = none()
        .inventory("s1", true, &[("a1", "Fix BUG-1")])
        .stream(
            "s1",
            Some("a1"),
            vec![
                e("user", "t2", "--- codex ---\nsession: by-agent\n"),
                e("assistant", "t5", "all fixed"),
            ],
        )
        .stream(
            "s1",
            None,
            vec![
                e("user", "t1", "--- claude ---\nsession: by-main\n"),
                e("user", "t3", "report:\n--- codex ---\nsession: by-agent\n"),
            ],
        );
    let agents = agents_of("s1", &mut fake);
    assert_eq!(agents.len(), 2);
    assert!(agents[0].is_main, "sorted by start");
    assert_eq!(sessions(&agents[0]), vec!["by-main"]);
    assert_eq!(sessions(&agents[1]), vec!["by-agent"]);
    assert_eq!(
        agents[1].last_text.as_ref().map(|e| e.text.as_str()),
        Some("all fixed")
    );
    let (agents, _) = collect("s1", &items(&["BUG-1"]), &mut fake).expect("collects");
    assert_eq!(agents.len(), 1, "an item filter leaves main out");
    assert!(!agents[0].is_main);
    // An item no description names is an empty result, since its work may
    // all have run through hrafnar.
    let (agents, notes) = collect("s1", &items(&["BUG-2"]), &mut fake).expect("collects");
    assert!(agents.is_empty());
    assert_eq!(notes[0].subagents, 0);
    assert!(collect("nowhere", &items(&["BUG-1"]), &mut none()).is_err());
}

/// Several sessions list oldest first.
#[test]
fn sessions_list_oldest_first() {
    let mut fake = none()
        .inventory("late", true, &[])
        .inventory("early", true, &[])
        .stream("late", None, vec![e("user", "t9", "x")])
        .stream("early", None, vec![e("user", "t1", "y")]);
    let query = Query {
        sessions: vec!["late".into(), "early".into()],
        items: Vec::new(),
        mode: Mode::List,
        json: false,
    };
    let reports = list(&query, &mut fake).expect("lists");
    let order: Vec<&str> = reports.iter().map(|r| r.session.as_str()).collect();
    assert_eq!(order, vec!["early", "late"]);
}

#[test]
fn subagent_report_preserves_inventory_model_and_finished_state() {
    let mut fake = none().inventory(
        "s1",
        true,
        &[
            ("done", "Fix"),
            ("active", "Review"),
            ("unknown", "Scout"),
            ("legacy", "Scout"),
        ],
    );
    let inventory = fake.inventories.get_mut("s1").expect("inventory");
    inventory["agents"][0]["model"] = serde_json::json!("sonnet");
    inventory["agents"][0]["finished"] = serde_json::json!(true);
    inventory["agents"][1]["model"] = Value::Null;
    inventory["agents"][1]["finished"] = serde_json::json!(false);
    inventory["agents"][2]["model"] = serde_json::json!("opus");
    inventory["agents"][2]["finished"] = Value::Null;
    let (agents, _) = collect("s1", &[], &mut fake).expect("collects");
    let metadata: Vec<_> = agents
        .iter()
        .map(|agent| {
            (
                agent.handle.as_str(),
                agent.model.as_deref(),
                agent.finished,
            )
        })
        .collect();
    assert_eq!(
        metadata,
        [
            ("done", Some("sonnet"), Some(true)),
            ("active", None, Some(false)),
            ("unknown", Some("opus"), None),
            ("legacy", None, None),
            ("main", None, None),
        ]
    );
}

#[test]
fn an_inventory_row_without_a_description_fails() {
    let mut fake = none().inventory("s1", false, &[("a1", "x")]);
    fake.inventories.get_mut("s1").expect("inventory")["agents"][0]["description"] = Value::Null;
    let err = collect("s1", &[], &mut fake).expect_err("no description");
    assert!(err.to_string().contains("description"), "{err}");
}

#[test]
fn grep_searches_surviving_subagents_when_main_is_missing() {
    let mut fake = none()
        .inventory("s1", false, &[("a1", "Fix BUG-1")])
        .stream("s1", Some("a1"), vec![e("assistant", "t1", "needle")]);
    let report = grep("s1", &grep_query(false), "needle", false, &mut fake).expect("greps");
    assert_eq!(report.hits.len(), 1);
    assert_eq!(report.hits[0].source, "a1");
    assert!(
        report
            .coverage
            .iter()
            .any(|c| c.source == "main" && !c.searched)
    );
}
