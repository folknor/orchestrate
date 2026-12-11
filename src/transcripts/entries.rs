// Transcripts as hrafnar decodes them (`hrafnar transcript ID [--agent A]
// --json`, `hrafnar man transcript`): one decoder for every harness hrafnar
// reads, Claude Code's main and subagent streams and codex rollouts alike, so
// the summary, `--show` and `--grep` see the same numbered entries as hrafnar
// does, and a hit's entry number pages straight to it here and in
// `hrafnar transcript --from`. Entries are numbered from 0. The harnesses'
// file formats are theirs and hrafnar's, not ours; this module reads only
// hrafnar's published entry shape.

use anyhow::{Context, Result, bail};
use serde::Serialize;
use serde_json::Value;
use std::borrow::Cow;
use std::path::PathBuf;

/// What one entry is, as hrafnar names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The stream's input: what the operator sent, or in a subagent's
    /// stream what its parent agent sent.
    User,
    /// Instructions the harness injected.
    Context,
    /// A user-role message the transcript does not settle as either.
    Unconfirmed,
    Assistant,
    Reasoning,
    ToolCall,
    ToolResult,
}

impl Kind {
    fn parse(s: &str) -> Option<Kind> {
        Some(match s {
            "user" => Kind::User,
            "context" => Kind::Context,
            "unconfirmed" => Kind::Unconfirmed,
            "assistant" => Kind::Assistant,
            "reasoning" => Kind::Reasoning,
            "tool_call" => Kind::ToolCall,
            "tool_result" => Kind::ToolResult,
            _ => return None,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::User => "user",
            Kind::Context => "context",
            Kind::Unconfirmed => "unconfirmed",
            Kind::Assistant => "assistant",
            Kind::Reasoning => "reasoning",
            Kind::ToolCall => "call",
            Kind::ToolResult => "result",
        }
    }
}

/// One entry.
#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    /// hrafnar's number, from 0.
    pub n: usize,
    pub timestamp: Option<String>,
    pub kind: Kind,
    /// The tool a call names.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// The whole text: a call's arguments, a result's content.
    pub text: String,
    /// A codex message's `commentary` or `final_answer`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    /// The invocation hrafnar verified appended it; always None in a
    /// subagent's stream.
    pub run_id: Option<String>,
    /// The call's arguments or the result's content as hrafnar gave them.
    #[serde(skip)]
    raw: Option<Value>,
}

impl Entry {
    /// The texts a search reads, each searched on its own. A tool call is
    /// shown with its arguments as JSON, where a multiline string is escaped;
    /// a search reads the tool's name and each string of its arguments as
    /// written, separately, so a pattern or a hrafnar header spanning lines
    /// of a command matches, and none is made up across two values.
    pub fn searchable(&self) -> Vec<Cow<'_, str>> {
        let Some(raw) = &self.raw else {
            return vec![Cow::Borrowed(&self.text)];
        };
        // Codex hands a call's arguments over as a JSON string.
        let parsed = match raw {
            Value::String(s) => serde_json::from_str::<Value>(s).ok(),
            _ => None,
        };
        let mut parts = Vec::new();
        strings_in(parsed.as_ref().unwrap_or(raw), &mut parts);
        if parts.is_empty() {
            parts.push(&self.text);
        }
        self.tool
            .iter()
            .map(|t| Cow::Borrowed(t.as_str()))
            .chain(parts.into_iter().map(|s| Cow::Owned(s.to_string())))
            .collect()
    }
}

fn strings_in<'a>(value: &'a Value, out: &mut Vec<&'a str>) {
    match value {
        Value::String(s) => out.push(s),
        Value::Array(items) => items.iter().for_each(|v| strings_in(v, out)),
        Value::Object(map) => map.values().for_each(|v| strings_in(v, out)),
        _ => {}
    }
}

/// A decoded stream: one read of the whole file as hrafnar saw it.
#[derive(Debug, Default)]
pub struct Transcript {
    pub path: PathBuf,
    pub entries: Vec<Entry>,
    /// First and last entry timestamp: the last is the last activity
    /// observed, not necessarily an end.
    pub start: Option<String>,
    pub end: Option<String>,
    /// Records hrafnar could not decode or did not recognise.
    pub unreadable: usize,
}

/// hrafnar's `--json` page of a whole stream.
pub fn decode(v: &Value) -> Result<Transcript> {
    let path = v
        .get("path")
        .and_then(Value::as_str)
        .context("hrafnar's transcript has no `path`")?;
    let Some(list) = v.get("entries").and_then(Value::as_array) else {
        bail!("hrafnar's transcript of {path} has no `entries`");
    };
    let mut t = Transcript {
        path: PathBuf::from(path),
        ..Transcript::default()
    };
    let str_of = |e: &Value, k: &str| e.get(k).and_then(Value::as_str).map(str::to_string);
    for e in list {
        let n = e
            .get("n")
            .and_then(Value::as_u64)
            .with_context(|| format!("hrafnar's entry has no `n`: {e}"))?;
        let kind_name = str_of(e, "kind").unwrap_or_default();
        let Some(kind) = Kind::parse(&kind_name) else {
            bail!("hrafnar's entry {n} has an unknown kind `{kind_name}`");
        };
        let raw = match kind {
            Kind::ToolCall => e.get("arguments"),
            Kind::ToolResult => e.get("content"),
            _ => None,
        }
        .filter(|v| !v.is_null())
        .cloned();
        let text = match &raw {
            Some(Value::String(s)) => s.clone(),
            Some(other) => content_text(other),
            None => str_of(e, "text").unwrap_or_default(),
        };
        let timestamp = str_of(e, "timestamp");
        if let Some(ts) = &timestamp {
            if t.start.is_none() {
                t.start = Some(ts.clone());
            }
            t.end = Some(ts.clone());
        }
        t.entries.push(Entry {
            n: usize::try_from(n).context("entry number")?,
            timestamp,
            kind,
            tool: str_of(e, "name"),
            text,
            phase: str_of(e, "phase"),
            run_id: str_of(e, "run_id"),
            raw,
        });
    }
    let coverage = v.get("coverage");
    let malformed = coverage
        .and_then(|c| c.get("malformed"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let skipped: u64 = coverage
        .and_then(|c| c.get("skipped"))
        .and_then(Value::as_object)
        .map_or(0, |m| m.values().filter_map(Value::as_u64).sum());
    t.unreadable = usize::try_from(malformed + skipped).unwrap_or(usize::MAX);
    Ok(t)
}

/// A result's content as text: a list of text blocks joined, else the whole
/// value as JSON, so a block that is not text (an image, say) is never
/// dropped.
fn content_text(v: &Value) -> String {
    if let Value::Array(blocks) = v {
        let texts: Option<Vec<&str>> = blocks
            .iter()
            .map(|b| {
                // Codex names its text blocks `input_text`, `output_text`.
                b.get("type")
                    .and_then(Value::as_str)
                    .is_some_and(|t| t.ends_with("text"))
                    .then(|| b.get("text").and_then(Value::as_str))
                    .flatten()
            })
            .collect();
        if let Some(texts) = texts.filter(|t| !t.is_empty()) {
            return texts.join("\n");
        }
    }
    v.to_string()
}

impl Transcript {
    /// The first input that reads as a prompt. hrafnar marks what the
    /// harness injected as `context`, but in a Claude Code main stream a
    /// shell command the user ran, a slash command's output or an interrupt
    /// marker is still the user's own input, so those are passed over too.
    /// In a subagent's stream (`subagent`) the first `user` entry is what its
    /// parent sent it, taken as it is.
    pub fn first_prompt(&self, subagent: bool) -> Option<&Entry> {
        const NOT_A_PROMPT: [&str; 7] = [
            "<bash-",
            "<command-",
            "<local-command-",
            "<system-reminder>",
            "<task-notification>",
            "<user-prompt-submit-hook>",
            "[Request interrupted",
        ];
        self.entries.iter().find(|e| {
            let text = e.text.trim_start();
            e.kind == Kind::User && (subagent || !NOT_A_PROMPT.iter().any(|p| text.starts_with(p)))
        })
    }

    /// The last assistant text, which is a conclusion only if the agent
    /// finished.
    pub fn last_text(&self) -> Option<&Entry> {
        self.entries
            .iter()
            .rev()
            .find(|e| e.kind == Kind::Assistant)
    }

    /// Every hrafnar session the transcript's text names, as (harness, ID),
    /// once each.
    pub fn hrafnar_sessions(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for e in &self.entries {
            for text in e.searchable() {
                hrafnar_sessions(&text, &mut out);
            }
        }
        out
    }
}

/// Every `--- <harness> ---` line followed by `session: <ID>` in `text`, added
/// to `out` once each. A line may carry the `N\t` prefix of a file read.
pub fn hrafnar_sessions(text: &str, out: &mut Vec<(String, String)>) {
    let lines: Vec<&str> = text.lines().map(strip_line_number).collect();
    for pair in lines.windows(2) {
        let Some(harness) = pair[0]
            .strip_prefix("--- ")
            .and_then(|l| l.strip_suffix(" ---"))
        else {
            continue;
        };
        let Some(id) = pair[1].strip_prefix("session: ").map(str::trim) else {
            continue;
        };
        let plausible = id.starts_with(|c: char| c.is_ascii_alphanumeric())
            && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        let entry = (harness.to_string(), id.to_string());
        if plausible && !out.contains(&entry) {
            out.push(entry);
        }
    }
}

fn strip_line_number(line: &str) -> &str {
    match line.split_once('\t') {
        Some((n, rest)) if !n.is_empty() && n.trim().chars().all(|c| c.is_ascii_digit()) => rest,
        _ => line,
    }
}

/// `text` cut to at most `max` bytes on a char boundary, with a marker naming
/// how much was left out; None for `max` keeps it whole.
pub fn cut(text: &str, max: Option<usize>) -> String {
    match max {
        Some(max) if text.len() > max => {
            let end = floor_boundary(text, max);
            format!("{} [+{} bytes]", &text[..end], text.len() - end)
        }
        _ => text.to_string(),
    }
}

/// Bytes of context printed either side of a `--grep` hit.
const GREP_CONTEXT: usize = 160;

/// Each hit of `pattern` in `text` with context either side, on one line, hits
/// whose context overlaps reported once.
pub fn snippets(text: &str, pattern: &str) -> Vec<String> {
    let mut out = Vec::new();
    if pattern.is_empty() {
        return out;
    }
    let mut from = 0;
    while let Some(pos) = text[from..].find(pattern) {
        let hit = from + pos;
        let start = floor_boundary(text, hit.saturating_sub(GREP_CONTEXT));
        let end = ceil_boundary(text, hit + pattern.len() + GREP_CONTEXT);
        let lead = if start > 0 { "..." } else { "" };
        let tail = if end < text.len() { "..." } else { "" };
        out.push(format!(
            "{lead}{}{tail}",
            text[start..end].replace('\n', "\\n")
        ));
        from = end;
    }
    out
}

fn floor_boundary(text: &str, mut i: usize) -> usize {
    i = i.min(text.len());
    while !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn ceil_boundary(text: &str, i: usize) -> usize {
    let mut i = i.min(text.len());
    while !text.is_char_boundary(i) {
        i += 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_each_hrafnar_session_once() {
        let mut out = Vec::new();
        let run = "harness: codex\n--- codex ---\nsession: 01a2-ff\nexit: 0\n";
        hrafnar_sessions(run, &mut out);
        hrafnar_sessions("6\t--- codex ---\n7\tsession: 01a2-ff\n", &mut out);
        hrafnar_sessions(
            "a `--- <harness> ---` header, then `session: <ID>`",
            &mut out,
        );
        hrafnar_sessions("--- claude ---\nsession: <ID>\n", &mut out);
        assert_eq!(out, vec![("codex".to_string(), "01a2-ff".to_string())]);
    }

    #[test]
    fn snippets_stay_on_char_boundaries_and_merge() {
        let text = format!("{}L3 and L3{}", "\u{e9}".repeat(200), "\n".repeat(3));
        let hits = snippets(&text, "L3");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert!(hits[0].starts_with("..."), "{hits:?}");
        assert!(hits[0].contains("\\n"), "{hits:?}");
    }

    /// hrafnar's entries keep their numbers and kinds; a call's arguments
    /// and a result's content become text; the first prompt passes over a
    /// shell command the user ran; a codex call's JSON-string arguments are
    /// searched value by value.
    #[test]
    fn decodes_entries_and_picks_the_prompt_and_the_last_text() {
        let v = serde_json::json!({
            "path": "/p.jsonl",
            "entries": [
                {"n": 0, "kind": "user", "timestamp": "t1", "text": "<bash-input>ls</bash-input>"},
                {"n": 1, "kind": "context", "timestamp": "t2", "text": "caveat"},
                {"n": 2, "kind": "user", "timestamp": "t3", "text": "Fix the bug", "run_id": "r1"},
                {"n": 3, "kind": "reasoning", "timestamp": "t4", "text": "hmm"},
                {"n": 4, "kind": "tool_call", "timestamp": "t4", "name": "Bash",
                 "arguments": {"command": "ls"}},
                {"n": 5, "kind": "tool_result", "timestamp": "t5",
                 "content": [{"type": "text", "text": "a.rs"}]},
                {"n": 6, "kind": "tool_call", "timestamp": "t5", "name": "exec",
                 "arguments": "{\"cmd\":\"a\\nb\"}"},
                {"n": 7, "kind": "assistant", "timestamp": "t6", "text": "Done.",
                 "phase": "final_answer"},
            ],
            "coverage": {"skipped": {"x": 2}, "malformed": 1},
        });
        let t = decode(&v).expect("decodes");
        assert_eq!(t.entries[4].tool.as_deref(), Some("Bash"));
        assert_eq!(t.entries[4].text, r#"{"command":"ls"}"#);
        assert_eq!(t.entries[5].text, "a.rs");
        assert!(
            t.entries[6]
                .searchable()
                .iter()
                .any(|s| s.as_ref() == "a\nb")
        );
        assert_eq!(t.first_prompt(false).map(|e| e.n), Some(2));
        assert_eq!(
            t.first_prompt(false).and_then(|e| e.run_id.as_deref()),
            Some("r1")
        );
        assert_eq!(
            t.first_prompt(true).map(|e| e.n),
            Some(0),
            "a parent's text as sent"
        );
        assert_eq!(t.last_text().map(|e| e.text.as_str()), Some("Done."));
        assert_eq!(
            (t.start.as_deref(), t.end.as_deref()),
            (Some("t1"), Some("t6"))
        );
        assert_eq!(t.unreadable, 3);
        let bad = serde_json::json!({"path": "/p", "entries": [{"n": 0, "kind": "nope"}]});
        assert!(decode(&bad).is_err());
    }

    #[test]
    fn cut_marks_what_it_left_out() {
        assert_eq!(cut("abcdef", Some(3)), "abc [+3 bytes]");
        assert_eq!(cut("abc", Some(3)), "abc");
        assert_eq!(cut("abcdef", None), "abcdef");
        assert_eq!(cut("\u{e9}\u{e9}", Some(3)), "\u{e9} [+2 bytes]");
    }
}
