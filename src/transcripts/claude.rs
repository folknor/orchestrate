// Claude Code's transcript format, decoded once for every reader: the
// summary, `--show` and `--grep` all see the same numbered entries, so a hit's
// entry number pages straight to it.
//
// A transcript is JSONL. The records that carry the conversation have `type`
// `user` or `assistant`, a `timestamp`, and a `message` whose `content` is a
// string or a list of blocks: `text`, `thinking`, `tool_use` (name and input)
// and `tool_result`. Everything else - attachments, the harness's copies of
// API requests (which carry a `message` but no `timestamp`), mode and snapshot
// records - is the harness's bookkeeping and is not an entry. The format is
// the harness's internal one, not a published contract; a record of a kind
// not read here is skipped, and a line that is not JSON is counted.
//
// Transcripts of other harnesses (a codex rollout, say) are not decoded here:
// hrafnar locates them and owns their formats (hrafnar#56).

use anyhow::{Context, Result};
use serde::Serialize;
use serde_json::Value;
use std::borrow::Cow;
use std::fs;
use std::path::Path;

/// What one entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    User,
    Assistant,
    Thinking,
    ToolCall,
    ToolResult,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::User => "user",
            Kind::Assistant => "assistant",
            Kind::Thinking => "thinking",
            Kind::ToolCall => "call",
            Kind::ToolResult => "result",
        }
    }
}

/// One logical entry: a text, a thinking block, a tool call or its result.
#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    /// 1-based position in the transcript.
    pub n: usize,
    pub timestamp: String,
    pub kind: Kind,
    /// The tool a call names.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// The whole text: a call's input as JSON, a result's content.
    pub text: String,
    /// The harness marked the record as its own (`isMeta`), not the user's.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub meta: bool,
}

impl Entry {
    /// The texts a search reads, each searched on its own. A tool call's
    /// input is kept as JSON for display, where a multiline string is
    /// escaped; a search reads the tool's name and each string of its input
    /// as written, separately, so a pattern or a hrafnar header spanning
    /// lines of a command matches, and none is made up across two values.
    pub fn searchable(&self) -> Vec<Cow<'_, str>> {
        if self.kind != Kind::ToolCall {
            return vec![Cow::Borrowed(&self.text)];
        }
        let input = serde_json::from_str::<Value>(&self.text).ok();
        let mut parts = Vec::new();
        match &input {
            Some(input) => strings_in(input, &mut parts),
            None => parts.push(&self.text),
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

/// A decoded transcript.
#[derive(Debug, Default)]
pub struct Transcript {
    pub entries: Vec<Entry>,
    /// First and last timestamp of any record: the last is the last activity
    /// observed, not necessarily an end.
    pub start: Option<String>,
    pub end: Option<String>,
    pub unreadable: usize,
}

pub fn read(path: &Path) -> Result<Transcript> {
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    Ok(decode(&text))
}

pub fn decode(text: &str) -> Transcript {
    let mut t = Transcript::default();
    for line in text.lines() {
        let Ok(record) = serde_json::from_str::<Value>(line) else {
            t.unreadable += 1;
            continue;
        };
        let Some(ts) = record.get("timestamp").and_then(Value::as_str) else {
            continue;
        };
        if t.start.is_none() {
            t.start = Some(ts.to_string());
        }
        t.end = Some(ts.to_string());
        let role = match record.get("type").and_then(Value::as_str) {
            Some("user") => Kind::User,
            Some("assistant") => Kind::Assistant,
            _ => continue,
        };
        let Some(content) = record.get("message").and_then(|m| m.get("content")) else {
            continue;
        };
        let meta = record.get("isMeta").and_then(Value::as_bool) == Some(true);
        let mut push = |kind, tool, text: String| {
            let n = t.entries.len() + 1;
            t.entries.push(Entry {
                n,
                timestamp: ts.to_string(),
                kind,
                tool,
                text,
                meta,
            });
        };
        match content {
            Value::String(s) => push(role, None, s.clone()),
            Value::Array(blocks) => {
                for block in blocks {
                    if let Some((kind, tool, text)) = block_entry(block, role) {
                        push(kind, tool, text);
                    }
                }
            }
            _ => {}
        }
    }
    t
}

fn block_entry(block: &Value, role: Kind) -> Option<(Kind, Option<String>, String)> {
    let str_of = |key| block.get(key).and_then(Value::as_str).map(str::to_string);
    match block.get("type").and_then(Value::as_str)? {
        "text" => Some((role, None, str_of("text")?)),
        "thinking" => Some((Kind::Thinking, None, str_of("thinking")?)),
        "tool_use" => {
            let input = block.get("input").map(Value::to_string).unwrap_or_default();
            Some((Kind::ToolCall, str_of("name"), input))
        }
        // A result's content is a string or a list of blocks, of which only
        // the text ones are read.
        "tool_result" => {
            let text = match block.get("content") {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Array(blocks)) => blocks
                    .iter()
                    .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
                    .filter_map(|b| b.get("text").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join("\n"),
                _ => String::new(),
            };
            Some((Kind::ToolResult, None, text))
        }
        _ => None,
    }
}

impl Transcript {
    /// The first user text that reads as a prompt: not the harness's own
    /// record, and not one of the tagged blocks the harness injects for a
    /// shell command, a slash command, a hook, a reminder or a task
    /// notification, nor the marker it writes when the user interrupts a
    /// turn. A
    /// heuristic over an undocumented format, so it is shown as the
    /// first prompt, not as a verified brief.
    pub fn first_prompt(&self) -> Option<&Entry> {
        const INJECTED: [&str; 7] = [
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
            e.kind == Kind::User && !e.meta && !INJECTED.iter().any(|p| text.starts_with(p))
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

    /// Blocks become numbered entries; bookkeeping records and records
    /// without a timestamp are not entries; the first prompt skips injected
    /// and meta text.
    #[test]
    fn decodes_entries_and_picks_the_prompt_and_the_last_text() {
        let lines = [
            r#"{"type":"mode","mode":"normal"}"#,
            r#"{"type":"user","timestamp":"t1","message":{"role":"user","content":"<bash-input>ls</bash-input>"}}"#,
            r#"{"type":"user","timestamp":"t2","isMeta":true,"message":{"role":"user","content":"caveat"}}"#,
            r#"{"type":"user","timestamp":"t3","message":{"role":"user","content":"Fix the bug"}}"#,
            r#"{"type":"api-request-blob","message":{"role":"user","content":"copy"}}"#,
            r#"{"type":"assistant","timestamp":"t4","message":{"role":"assistant","content":[{"type":"thinking","thinking":"hmm"},{"type":"tool_use","name":"Bash","input":{"command":"ls"}}]}}"#,
            r#"{"type":"user","timestamp":"t5","message":{"role":"user","content":[{"type":"tool_result","content":[{"type":"text","text":"a.rs"}]}]}}"#,
            r#"{"type":"assistant","timestamp":"t6","message":{"role":"assistant","content":[{"type":"text","text":"Done."}]}}"#,
            "not json",
        ];
        let t = decode(&lines.join("\n"));
        let kinds: Vec<Kind> = t.entries.iter().map(|e| e.kind).collect();
        assert_eq!(
            kinds,
            vec![
                Kind::User,
                Kind::User,
                Kind::User,
                Kind::Thinking,
                Kind::ToolCall,
                Kind::ToolResult,
                Kind::Assistant
            ]
        );
        assert_eq!(t.entries[4].tool.as_deref(), Some("Bash"));
        assert_eq!(t.entries[5].text, "a.rs");
        assert_eq!(t.first_prompt().map(|e| e.n), Some(3));
        assert_eq!(t.last_text().map(|e| e.text.as_str()), Some("Done."));
        assert_eq!(
            (t.start.as_deref(), t.end.as_deref()),
            (Some("t1"), Some("t6"))
        );
        assert_eq!(t.unreadable, 1);
    }

    #[test]
    fn cut_marks_what_it_left_out() {
        assert_eq!(cut("abcdef", Some(3)), "abc [+3 bytes]");
        assert_eq!(cut("abc", Some(3)), "abc");
        assert_eq!(cut("abcdef", None), "abcdef");
        assert_eq!(cut("\u{e9}\u{e9}", Some(3)), "\u{e9} [+2 bytes]");
    }
}
