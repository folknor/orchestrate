use super::*;

fn fixture(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/test-fixtures/cost")
        .join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("clearing fixture");
    }
    fs::create_dir_all(dir.join("proj")).expect("creating fixture");
    dir
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().expect("has parent")).expect("mkdir");
    fs::write(path, text).expect("write");
}

/// An assistant row of response `id`; `id` None leaves it out.
fn row(id: Option<&str>, ts: &str, model: &str, input: u64, w1h: u64, output: u64) -> String {
    let mut message = serde_json::json!({
        "role": "assistant",
        "model": model,
        "content": [{"type": "text", "text": "x"}],
        "usage": {
            "input_tokens": input,
            "cache_creation_input_tokens": w1h,
            "cache_read_input_tokens": 0,
            "output_tokens": output,
            "cache_creation": {"ephemeral_5m_input_tokens": 0, "ephemeral_1h_input_tokens": w1h},
        },
    });
    if let Some(id) = id {
        message["id"] = serde_json::json!(id);
    }
    let r = serde_json::json!({"type": "assistant", "timestamp": ts, "message": message});
    format!("{r}\n")
}

/// hrafnar answering with a canned listing and run records.
#[derive(Default)]
struct Fake {
    listing: Option<Value>,
    runs: HashMap<String, Value>,
    asked: Vec<String>,
}

impl Usage for Fake {
    fn listing(&mut self, _: &str) -> Result<Option<Value>> {
        Ok(self.listing.clone())
    }

    fn run(&mut self, run_id: &str) -> Result<Option<Value>> {
        self.asked.push(run_id.to_string());
        Ok(self.runs.get(run_id).cloned())
    }
}

/// A listing row.
fn listed(id: Option<&str>, harness: &str, parent: Option<&str>, item: &str, role: &str) -> Value {
    serde_json::json!({
        "run_id": id, "session": "x", "harness": harness, "kind": "run",
        "timestamp": "2026-12-11T13:00:00Z", "epoch_secs": 1, "project": "/p",
        "launch": "l", "parent_run": parent,
        "labels": {"item": item, "role": role}, "claude_code_session": "S",
    })
}

/// The run record of a listing row, with `ledger` as its usage_ledger.
fn record(row: &Value, ledger: Value) -> Value {
    let mut r = row.clone();
    let o = r.as_object_mut().expect("object");
    o.remove("labels");
    o.remove("claude_code_session");
    o.remove("epoch_secs");
    o.insert("source".into(), serde_json::json!("session_log"));
    o.insert("usage_ledger".into(), ledger);
    r
}

fn ledger(model: &str, input: u64, w: [u64; 3], cost: f64, unknown: bool, complete: bool) -> Value {
    serde_json::json!({"complete": complete, "models": {model: {
        "input": input, "cache_read": 0, "cache_write": w[0], "cache_write_5m": w[1],
        "cache_write_1h": w[2], "output": 0, "cost_usd": cost, "cost_unknown": unknown,
    }}})
}

#[test]
fn parses_and_refuses() {
    assert_eq!(
        parse(&["a", "--item", "26", "a", "--json"]).expect("parses"),
        Query {
            sessions: vec!["a".into()],
            items: vec!["26".into()],
            json: true
        }
    );
    for args in [&[][..], &["a", "--item"], &["a", "--bogus"]] {
        parse(args).expect_err(&format!("{args:?}"));
    }
}

#[test]
fn epoch_secs_reads_utc_timestamps() {
    assert_eq!(epoch_secs("1970-01-01T00:00:00Z"), Some(0.0));
    assert_eq!(
        epoch_secs("2026-12-11T12:28:52.500Z"),
        Some(1_796_992_132.5)
    );
    assert_eq!(epoch_secs("2026-12-11T12:28:52+01:00"), None);
    assert_eq!(epoch_secs("t1"), None);
}

/// Rows of one response count once; ids shared with another stream are
/// charged to neither stream and, with that stream unselected, kept out of
/// the figures; rows without an id or disagreeing rows are not charged and
/// break gap adjacency.
#[test]
fn responses_count_once_and_shared_ones_belong_to_no_stream() {
    let dir = fixture("shared");
    let proj = dir.join("proj");
    let opus = "claude-opus-5-5";
    let main = [
        row(Some("m1"), "2026-12-11T10:00:00Z", opus, 1_000_000, 0, 0),
        row(Some("m1"), "2026-12-11T10:00:01Z", opus, 1_000_000, 0, 0),
        row(Some("m2"), "2026-12-11T10:10:00Z", opus, 0, 0, 1_000_000),
        row(Some("m3"), "2026-12-11T12:00:00Z", opus, 0, 1_000_000, 0),
        row(None, "2026-12-11T12:00:01Z", opus, 9, 0, 0),
        row(Some("m4"), "2026-12-11T12:00:02Z", opus, 1, 0, 0),
        row(Some("s1"), "2026-12-11T12:01:00Z", opus, 7, 0, 0),
    ]
    .concat();
    write(&proj.join("S.jsonl"), &main);
    let sub = proj.join("S/subagents");
    write(
        &sub.join("agent-a1.jsonl"),
        &[
            row(Some("s1"), "2026-12-11T10:01:00Z", opus, 7, 0, 0),
            row(Some("a1"), "2026-12-11T10:02:00Z", opus, 2, 0, 0),
            row(Some("c1"), "2026-12-11T10:03:00Z", opus, 2, 0, 0),
            row(Some("c1"), "2026-12-11T10:03:00Z", opus, 3, 0, 0),
        ]
        .concat(),
    );
    write(
        &sub.join("agent-a1.meta.json"),
        r#"{"description":"Implement 26+27"}"#,
    );
    let mut fake = Fake::default();
    let r = report(&dir, "S", &[], &mut fake).expect("reports");
    let main = r.streams.iter().find(|s| s.handle == "main").expect("main");
    let m = &main.models["claude-opus-5-5"];
    assert_eq!(m.responses, 4, "m1, m2, m3, m4");
    assert_eq!(main.shared, 1);
    assert_eq!(main.unidentified_rows, 1);
    // m1 -> m2 is 10 minutes; m2 -> m3 is 110 minutes; the id-less row
    // breaks m3 -> m4.
    assert_eq!(
        (main.gaps.pairs, main.gaps.over_5m, main.gaps.over_1h),
        (2, 2, 1)
    );
    assert_eq!(main.gaps.after_5m.output, 1_000_000);
    assert_eq!(main.gaps.after_5m.cache_write_1h, 1_000_000);
    // m1 input, m2 output, m3 1h write, m4 one input token; s1 is shared.
    assert_eq!(
        main.tokens,
        Tokens {
            input: 1_000_001,
            cache_write_1h: 1_000_000,
            output: 1_000_000,
            ..Tokens::default()
        }
    );
    // The shared s1 counts once, in the native total, beside a1's two.
    assert_eq!(r.native.input, 1_000_001 + 2 + 7);
    let a = r.streams.iter().find(|s| s.handle == "a1").expect("a1");
    assert_eq!(a.conflicting, 1);
    assert_eq!(a.models["claude-opus-5-5"].responses, 1);
    assert_eq!(r.shared.models["claude-opus-5-5"].responses, 1);
    assert!(r.shared_outside.models.is_empty());
    assert!(!r.hrafnar.available);

    // Selecting the subagent alone: the shared response is outside.
    let r = report(&dir, "S", &["27".to_string()], &mut fake).expect("reports");
    assert!(r.main_excluded);
    assert_eq!(r.streams.len(), 1);
    assert_eq!(r.shared_outside.models["claude-opus-5-5"].responses, 1);
    assert!(r.shared.models.is_empty());
    let r = report(&dir, "S", &["26".into(), "27".into()], &mut fake).expect("reports");
    assert_eq!(r.naming_several, vec!["a1".to_string()]);
    let r = report(&dir, "S", &["99".to_string()], &mut fake).expect("reports");
    assert!(r.streams.is_empty());
    report(&dir, "T", &["99".to_string()], &mut fake).expect_err("no such session");
}

fn reasoning_is_a_model_breakdown(r: &Report) {
    assert_eq!(r.total.total(), 3_000_010);
    let json = serde_json::to_value(r).expect("serializes");
    let hrafnar = &json["hrafnar"];
    let model = "codex:claude-opus-5-5";
    for spend in [
        &hrafnar["runs"][1]["spend"],
        &hrafnar["by_item"][0]["spend"],
        &hrafnar["by_role"][1]["spend"],
        &hrafnar["spend"],
    ] {
        assert_eq!(spend["models"][model]["reasoning_output"], 4);
        assert_eq!(spend["models"][model]["tokens"]["output"], 10);
    }
    assert!(
        hrafnar["spend"]["models"]["claude:claude-opus-5-5"]
            .get("reasoning_output")
            .is_none()
    );
    assert!(run_spend(&r.hrafnar.runs[1]).contains("output 10 (4 of output for reasoning)"));
}

/// The stated figures of `hrafnar_reads_by_item_then_by_role_and_keeps_only_stated_cost`'s
/// fixture: a states $3.50 with some cost unstated, h $1 on a partial
/// ledger, codex b states nothing.
fn stated_only_where_claude_stated(h: &Hrafnar) {
    let s = &h.spend;
    assert!((s.stated_usd.expect("stated") - 4.5).abs() < 1e-9 && s.stated_incomplete);
    assert_eq!(s.models["codex:claude-opus-5-5"].stated_usd, None);
    // Run a: a complete ledger, a partly stated cost.
    assert!(h.runs[0].spend.stated_incomplete);
    assert_eq!(
        stated(&h.runs[0].spend).as_deref(),
        Some("$3.50 or more as claude stated")
    );
    // The codex-only role states nothing; its tokens still show.
    let partner = h
        .by_role
        .iter()
        .find(|g| g.value.as_deref() == Some("partner"));
    let partner = &partner.expect("partner").spend;
    assert_eq!(
        (partner.stated_usd, partner.stated_incomplete),
        (None, false)
    );
    assert_eq!(partner.tokens.input, 1_000_000);
    assert!(!spend_line(partner).contains('$'));
}

#[test]
fn hrafnar_reads_by_item_then_by_role_and_keeps_only_stated_cost() {
    let dir = fixture("hrafnar");
    write(
        &dir.join("proj/S.jsonl"),
        &row(
            Some("m1"),
            "2026-12-11T10:00:00Z",
            "claude-opus-5-5",
            0,
            0,
            0,
        ),
    );
    let opus = "claude-opus-5-5";
    // a: claude, item 26; b: codex child of a, inherits 26; c: claude on
    // item 27 with no ledger; d: listed twice; e: no run id; f: maki;
    // g: record disagrees with the row; h: claude, partial, invalid split.
    let a = listed(Some("a"), "claude", None, "26", "implementer");
    let b = listed(Some("b"), "codex", Some("a"), "26", "partner");
    let c = listed(Some("c"), "claude", None, "27", "implementer");
    let d = listed(Some("d"), "claude", None, "27", "x");
    let e = listed(None, "codex", None, "27", "x");
    let f = listed(Some("f"), "maki", None, "27", "x");
    let g = listed(Some("g"), "claude", None, "27", "x");
    let hh = listed(Some("h"), "claude", Some("gone"), "37+38", "x");
    let mut fake = Fake {
        listing: Some(serde_json::json!({"invocations": [
            a, b, c, d, d, e, f, g, hh,
        ]})),
        ..Fake::default()
    };
    let ins = |fake: &mut Fake, id: &str, r: Value| {
        fake.runs.insert(id.into(), r);
    };
    ins(
        &mut fake,
        "a",
        // Stated $3.50 with some cost unstated: $3.50 or more.
        record(&a, ledger(opus, 1_000_000, [0; 3], 3.5, true, true)),
    );
    // A codex cost is never taken as stated, whatever its model's name.
    let mut codex = ledger(opus, 1_000_000, [0; 3], 0.0, true, true);
    codex["models"][opus]["output"] = serde_json::json!(10);
    codex["models"][opus]["reasoning_output"] = serde_json::json!(4);
    ins(&mut fake, "b", record(&b, codex));
    ins(&mut fake, "c", record(&c, Value::Null));
    ins(&mut fake, "d", record(&d, Value::Null));
    let mut gr = record(&g, Value::Null);
    gr["kind"] = serde_json::json!("session");
    ins(&mut fake, "g", gr);
    ins(
        &mut fake,
        "h",
        record(
            &hh,
            ledger(opus, 0, [1_000_000, 900_000, 900_000], 1.0, false, false),
        ),
    );

    let r = report(&dir, "S", &[], &mut fake).expect("reports");
    let h = &r.hrafnar;
    let s = &h.spend;
    assert_eq!(h.runs.len(), 9);
    assert_eq!(
        (
            s.invocations,
            s.without_ledger,
            s.partial,
            s.unjoinable,
            s.unsupported
        ),
        (9, 1, 1, 4, 1),
        "c missing; h partial; d twice, e, g unjoinable; f unsupported"
    );
    assert_eq!(fake.asked, ["a", "b", "c", "g", "h"]);
    // a and b a million input each; h's invalid split counted unsplit.
    assert_eq!(s.tokens.input, 2_000_000);
    assert_eq!(s.tokens.cache_write_unclassified, 1_000_000);
    reasoning_is_a_model_breakdown(&r);
    stated_only_where_claude_stated(h);
    // A listing row without labels fails rather than selecting nothing.
    let mut bad = Fake {
        listing: Some(serde_json::json!({"invocations": [{"run_id": "z", "harness": "claude"}]})),
        ..Fake::default()
    };
    report(&dir, "S", &["26".to_string()], &mut bad).expect_err("no labels");
    let hm = &s.models["claude:claude-opus-5-5"];
    assert!(hm.split_invalid);
    assert_eq!(hm.tokens.cache_write_unclassified, 1_000_000);
    assert!(s.models["codex:claude-opus-5-5"].cost_unknown);
    assert!(matches!(&h.runs[7].ledger, Ledger::Unjoinable { reason } if reason.contains("kind")));
    assert!(!h.runs[8].parent_listed && h.runs[1].parent_listed);
    // Groups are sums of the runs, by exact label value.
    let item26 = h.by_item.iter().find(|g| g.value.as_deref() == Some("26"));
    assert_eq!(item26.expect("26").spend.invocations, 2);
    assert_eq!(
        h.by_role.iter().map(|g| g.spend.invocations).sum::<u64>(),
        9
    );
    assert_eq!(r.total.input, 2_000_000);

    let r = report(&dir, "S", &["26".to_string()], &mut fake).expect("reports");
    assert!(r.streams.is_empty());
    assert_eq!(r.hrafnar.spend.invocations, 2);
    assert_eq!(r.total.input, 2_000_000);
    assert!((r.hrafnar.spend.stated_usd.expect("stated") - 3.5).abs() < 1e-9);
    let r = report(&dir, "S", &["37".to_string()], &mut fake).expect("reports");
    assert_eq!(r.hrafnar.spend.invocations, 0, "labels match exactly");
}

/// A row's caller is read strictly; an agent caller in the queried session
/// takes its stream's description even when --item leaves that stream out.
#[test]
fn callers_name_the_launching_agent() {
    let dir = fixture("callers");
    let opus = "claude-opus-5-5";
    write(
        &dir.join("proj/S.jsonl"),
        &row(Some("m1"), "2026-12-11T10:00:00Z", opus, 0, 0, 0),
    );
    let sub = dir.join("proj/S/subagents");
    write(
        &sub.join("agent-a1.jsonl"),
        &row(Some("x1"), "2026-12-11T10:01:00Z", opus, 0, 0, 0),
    );
    write(
        &sub.join("agent-a1.meta.json"),
        r#"{"description":"Implement 9"}"#,
    );
    let with = |id: &str, caller: Value| {
        let mut r = listed(Some(id), "codex", None, "26", "partner");
        r["caller"] = caller;
        r
    };
    let a = with(
        "a",
        serde_json::json!({"kind": "agent", "session": "S", "agent_id": "a1", "agent_type": "g"}),
    );
    let b = with("b", serde_json::json!({"kind": "main", "session": "S"}));
    let c = with("c", Value::Null);
    let d = with(
        "d",
        serde_json::json!({"kind": "agent", "session": "T", "agent_id": "a1"}),
    );
    let mut fake = Fake {
        listing: Some(serde_json::json!({"invocations": [a, b, c, d]})),
        ..Fake::default()
    };
    let r = report(&dir, "S", &["26".to_string()], &mut fake).expect("reports");
    assert!(
        r.streams.is_empty(),
        "the subagent's stream is not selected"
    );
    let runs = &r.hrafnar.runs;
    assert_eq!(
        runs[0].caller,
        Caller::Agent {
            session: "S".into(),
            agent_id: "a1".into(),
            agent_type: Some("g".into()),
            description: Some("Implement 9".into()),
        }
    );
    assert_eq!(
        runs[0].caller.heading("S"),
        "from subagent a1 (Implement 9)"
    );
    assert!(matches!(runs[1].caller, Caller::Main { .. }));
    assert_eq!(runs[2].caller, Caller::Unknown);
    assert!(
        matches!(
            &runs[3].caller,
            Caller::Agent {
                description: None,
                ..
            }
        ),
        "another session's agent is not looked up here"
    );
    assert!(
        runs[3]
            .caller
            .heading("S")
            .contains("another Claude Code session, T")
    );
    let json = serde_json::to_value(&r).expect("serializes");
    assert_eq!(json["hrafnar"]["runs"][0]["caller"]["kind"], "agent");

    for bad in [
        serde_json::json!({"kind": "agent", "session": "S"}),
        serde_json::json!({"kind": "robot", "session": "S"}),
        serde_json::json!({"kind": "main"}),
        serde_json::json!({"kind": "main", "session": "S", "agent_type": 3}),
    ] {
        let mut fake = Fake {
            listing: Some(serde_json::json!({"invocations": [with("z", bad.clone())]})),
            ..Fake::default()
        };
        report(&dir, "S", &[], &mut fake).expect_err(&bad.to_string());
    }
}
