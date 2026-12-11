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

/// hrafnar answering with canned reports by label key.
#[derive(Default)]
struct Fake {
    reports: HashMap<String, Value>,
    asked: Vec<(String, Option<String>)>,
}

impl Usage for Fake {
    fn report(&mut self, _: &str, key: &str, item: Option<&str>) -> Result<Option<Value>> {
        self.asked.push((key.to_string(), item.map(str::to_string)));
        Ok(self.reports.get(key).cloned())
    }
}

fn group(value: Option<&str>, invocations: u64, input: u64, cost: Option<f64>) -> Value {
    serde_json::json!({
        "value": value,
        "invocations": invocations,
        "without_ledger": 0,
        "partial": 0,
        "models": {"claude-opus-5-5": {
            "input": input, "cache_read": 0, "cache_write": 0, "cache_write_5m": 0,
            "cache_write_1h": 0, "cache_write_unclassified": 0, "output": 0,
            "cost_usd": cost, "partial": false,
        }},
    })
}

fn by_label(groups: &[Value]) -> Value {
    serde_json::json!({"by_label": {"groups": groups}, "profiles": {}})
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
fn rates_match_dated_ids_only() {
    assert!(rates_of("claude-haiku-4-5-20251001").is_some());
    assert!(rates_of("claude-opus-5-5").is_some());
    assert!(rates_of("claude-opus-5-5-x").is_none());
    assert!(rates_of("claude-opus-5").is_none());
    let p = price(
        "claude-opus-5-5",
        &Tokens {
            input: 4,
            cache_read: 18_090,
            cache_write_1h: 18_265,
            output: 326,
            ..Tokens::default()
        },
    );
    // Claude Code's own cost-state figure for these tokens.
    assert!((p.dollars - 0.156_274).abs() < 1e-9, "{p:?}");
    let p = price(
        "claude-new",
        &Tokens {
            input: 5,
            ..Tokens::default()
        },
    );
    assert_eq!(p.unpriced_tokens, 5);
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
    // $4 input + $20 output + $8 1h write + 1 token of input.
    assert!(
        (main.priced.dollars - 32.000_004).abs() < 1e-9,
        "{:?}",
        main.priced
    );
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
    report(&dir, "S", &["99".to_string()], &mut fake).expect_err("nothing matches");
    report(&dir, "T", &[], &mut fake).expect_err("no such session");
}

#[test]
fn hrafnar_reads_by_item_then_by_role_and_reprices() {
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
    let mut fake = Fake::default();
    fake.reports.insert(
        "item".into(),
        by_label(&[
            group(Some("26"), 2, 1_000_000, Some(3.5)),
            group(None, 1, 1_000_000, None),
        ]),
    );
    fake.reports.insert(
        "role".into(),
        by_label(&[group(Some("partner"), 2, 1_000_000, Some(3.5))]),
    );
    let r = report(&dir, "S", &[], &mut fake).expect("reports");
    let h = &r.hrafnar;
    assert_eq!(h.invocations, 3);
    assert!((h.priced.dollars - 8.0).abs() < 1e-9);
    assert!((h.reported_usd - 3.5).abs() < 1e-9 && h.reported_incomplete);
    assert!(h.reads_disagree, "role read counts 2 of 3");
    assert!((r.total.dollars - 8.0).abs() < 1e-9);

    fake.asked.clear();
    let r = report(&dir, "S", &["26".to_string()], &mut fake);
    // No subagent names 26 in this fixture.
    r.expect_err("nothing matches");
    write(
        &dir.join("proj/S/subagents/agent-b.meta.json"),
        r#"{"description":"Scout 26"}"#,
    );
    write(&dir.join("proj/S/subagents/agent-b.jsonl"), "");
    let r = report(&dir, "S", &["26".to_string()], &mut fake).expect("reports");
    assert_eq!(r.hrafnar.invocations, 2);
    assert_eq!(
        fake.asked,
        vec![
            ("item".to_string(), None),
            ("role".to_string(), Some("26".to_string()))
        ]
    );
    fake.asked.clear();
    let r = report(&dir, "S", &["26".into(), "27".into()], &mut fake).expect("reports");
    assert!(r.hrafnar.by_role.is_none());
    assert_eq!(fake.asked.len(), 1);
}
