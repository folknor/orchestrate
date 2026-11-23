// Turn the embedded master into a resolved workflow document: strip the
// authoring-only "Project variables" section, expand the `{{SHARED_*}}`
// snippets, splice in the project's `{{PROJECT_*}}` sections, then substitute
// every remaining `{{TOKEN}}` with its hardcoded or autodetected value.

use anyhow::{Result, bail};
use std::collections::BTreeMap;

/// Prose that appears identically in more than one master, held once in
/// `shared.md` so a change lands in every document that uses it. Each `# name`
/// section there is the snippet `{{SHARED_NAME}}`, and each master carries the
/// token where the text belongs, which keeps the text in position - most of
/// these introduce the command block or table directly beneath them and cannot
/// be hoisted into one appended block.
///
/// A snippet may itself contain ordinary tokens, which is why expansion runs as
/// its own pass before substitution rather than sharing the one map.
const SHARED_MD: &str = include_str!("../shared.md");

// Embedded by `build.rs`, each keyed by file stem: `PROJECT_FILES`, the
// `projects/<name>.md` files, keyed by the project name `brokkr.toml`
// declares; and `HUNT_FILES`, the `hunt/<mode>.md` files, keyed by mode.
include!(concat!(env!("OUT_DIR"), "/embedded.rs"));

/// Every section a project file may carry, with the value a project without it
/// gets. Section `# name` fills the token `{{PROJECT_NAME}}`. Block sections
/// default to empty and vanish from the emit; the inline ones carry a default
/// a project may override.
const PROJECT_SECTIONS: &[(&str, &str)] = &[
    ("scout", ""),
    ("bz-scope", ""),
    ("gate", ""),
    ("implementer", ""),
    ("measure", ""),
    ("settle-with-user", ""),
    ("spec-extra-reads", ""),
    (
        "user-only-ex",
        "a credential, a partner test file, a ruling",
    ),
];

/// Split a markdown file into its `# name` sections, in order. Each body runs to
/// the next `# ` line, trimmed of the blank lines around it. Text before the
/// first heading, and a name used twice, are errors.
pub fn sections(md: &str) -> Result<Vec<(String, String)>> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut body: Vec<&str> = Vec::new();
    let flush = |out: &mut Vec<(String, String)>, body: &mut Vec<&str>| {
        if let Some(last) = out.last_mut() {
            last.1 = body.join("\n").trim_matches('\n').to_string();
        }
        body.clear();
    };
    for line in md.lines() {
        if let Some(name) = line.strip_prefix("# ") {
            flush(&mut out, &mut body);
            let name = name.trim().to_string();
            if out.iter().any(|(n, _)| *n == name) {
                bail!("section `# {name}` appears twice");
            }
            out.push((name, String::new()));
        } else if out.is_empty() {
            if !line.trim().is_empty() {
                bail!("text before the first `# ` section: {line:?}");
            }
        } else {
            body.push(line);
        }
    }
    flush(&mut out, &mut body);
    Ok(out)
}

/// The token a section fills: `prefix` plus the name, upper-cased, with dashes
/// as underscores.
fn section_token(prefix: &str, name: &str) -> String {
    format!("{prefix}_{}", name.to_uppercase().replace('-', "_"))
}

/// The shared snippets, keyed by token.
fn shared() -> Vec<(String, String)> {
    sections(SHARED_MD)
        .expect("shared.md parses")
        .into_iter()
        .map(|(name, body)| (section_token("SHARED", &name), body))
        .collect()
}

/// The `{{PROJECT_*}}` values for `project`: its file's sections over the
/// defaults. A section the procedure has no slot for is an error, so a typo or a
/// retired slot cannot sit in a project file doing nothing.
pub fn project_values(project: &str) -> Result<Vec<(String, String)>> {
    let mut values: Vec<(String, String)> = PROJECT_SECTIONS
        .iter()
        .map(|(name, default)| ((*name).to_string(), (*default).to_string()))
        .collect();
    if let Some((_, md)) = PROJECT_FILES.iter().find(|(name, _)| *name == project) {
        for (name, body) in sections(md)? {
            let Some(slot) = values.iter_mut().find(|(n, _)| *n == name) else {
                bail!("projects/{project}.md: no slot for section `# {name}`");
            };
            slot.1 = body;
        }
    }
    Ok(values
        .into_iter()
        .map(|(name, body)| (section_token("PROJECT", &name), body))
        .collect())
}

/// Every hunt mode, by the name `orchestrate hunt MODE` takes: one file per mode
/// in `hunt/`, which the parser, the help text and the tests all read, so a mode
/// cannot be added to one of them and missed by another.
pub fn hunt_modes() -> impl Iterator<Item = &'static str> {
    HUNT_FILES.iter().map(|(name, _)| *name)
}

/// The mode-specific half of `hunt.master.md`, as `{{HUNT_*}}` values: each
/// `# name` section of `hunt/<mode>.md` fills `{{HUNT_NAME}}`. One hunt
/// procedure serves several questions - what is wrong, what is in the wrong
/// shape or place, what has more than one owner, what makes the evidence
/// untrustworthy - and the only differences are the brief put to the hunters,
/// and how their findings are consolidated and where they land. A mode's values
/// may carry `{{SHARED_*}}` tokens, expanded like the master's own.
///
/// The modes are never run as one hunt with two briefs. A hunter given both
/// returns defects: a defect is concrete and a structural claim is an argument,
/// and a reader under a mixed brief takes the cheaper of the two. Hygiene is kept
/// apart from design for a related reason: its findings are individually small
/// and lose every contest with a structural argument when the two share a
/// brief. Verification is kept apart from hygiene so one hunter follows the
/// whole trail from a test file to the artifact it ran against. Performance is
/// kept apart from design because its claims are settled by a benchmark rather
/// than an argument, and its hunters are kept away from the history of earlier
/// attempts that the other modes read.
pub fn hunt_mode(name: &str) -> Option<Vec<(String, String)>> {
    let (_, md) = HUNT_FILES.iter().find(|(n, _)| *n == name)?;
    Some(
        sections(md)
            .expect("hunt mode file parses")
            .into_iter()
            .map(|(name, body)| (section_token("HUNT", &name), body))
            .collect(),
    )
}

/// Remove the `## Project variables` section (heading through the blank line
/// before the next `## ` heading). The resolved emit is a concrete workflow with
/// no templating metadata.
pub fn strip_project_variables(doc: &str) -> String {
    const HEADING: &str = "## Project variables";
    let Some(start) = doc.find(HEADING) else {
        return doc.to_string();
    };
    // Find the next level-2 heading after the section start.
    let after = &doc[start + HEADING.len()..];
    let Some(rel_next) = after.find("\n## ") else {
        return doc[..start].to_string();
    };
    // +1 skips the leading '\n' so the next heading starts at column 0.
    let next = start + HEADING.len() + rel_next + 1;
    format!("{}{}", &doc[..start], &doc[next..])
}

/// Expand every `{{SHARED_*}}` snippet in place. Runs before `substitute`, so a
/// snippet may carry ordinary tokens of its own. Snippets do not nest, so one
/// pass suffices; anything left behind is caught by `substitute`'s check for an
/// unresolved token.
///
/// Snippets are stored flush left and re-indented to wherever the token sits, so
/// the same text can be a standalone paragraph in one master and a list item in
/// another. A token that follows a `- ` bullet marker indents its continuation
/// lines two further columns, to sit under the bullet's text rather than under
/// its dash. A token inside a blockquote, as in a hunt brief, carries the whole
/// `>    ` prefix onto every continuation line, blank ones included, so the
/// snippet stays inside the quote.
pub fn expand_shared(doc: &str) -> String {
    splice(doc, &shared())
}

/// Splice the project's `{{PROJECT_*}}` sections in, placed like the shared
/// snippets. An empty block section whose token stands alone on its line takes
/// the line with it, and one blank line beside it, so a project without that
/// section emits no trace of the slot.
pub fn expand_project(doc: &str, values: &[(String, String)]) -> String {
    let mut out = doc.to_string();
    for (token, text) in values.iter().filter(|(_, t)| t.is_empty()) {
        let tok = format!("{{{{{token}}}}}");
        while let Some(pos) = out.find(&tok) {
            let line_start = out[..pos].rfind('\n').map_or(0, |i| i + 1);
            let line_end = out[pos..].find('\n').map_or(out.len(), |i| pos + i);
            let line = &out[line_start..line_end];
            if line.trim_start_matches(|c: char| c.is_whitespace() || c == '>') != tok {
                out.replace_range(pos..pos + tok.len(), text);
                continue;
            }
            // Drop the line and its newline; then, if that left two blank lines
            // meeting, drop one of them.
            let mut cut_end = (line_end + 1).min(out.len());
            let blank_before = line_start == 0 || out[..line_start].ends_with("\n\n");
            if blank_before && out[cut_end..].starts_with('\n') {
                cut_end += 1;
            }
            out.replace_range(line_start..cut_end, "");
        }
    }
    let filled: Vec<(String, String)> = values
        .iter()
        .filter(|(_, t)| !t.is_empty())
        .cloned()
        .collect();
    splice(&out, &filled)
}

/// Replace every `{{TOKEN}}` in `snippets` with its text, re-indented to where
/// the token sits.
fn splice(doc: &str, snippets: &[(String, String)]) -> String {
    let mut out = doc.to_string();
    for (token, text) in snippets {
        let tok = format!("{{{{{token}}}}}");
        while let Some(pos) = out.find(&tok) {
            let line_start = out[..pos].rfind('\n').map_or(0, |i| i + 1);
            let prefix = &out[line_start..pos];
            let indent = if prefix.trim_start().starts_with("- ") {
                format!("{}  ", &prefix[..prefix.len() - prefix.trim_start().len()])
            } else {
                prefix
                    .chars()
                    .take_while(|c| c.is_whitespace() || *c == '>')
                    .collect()
            };
            let body = if indent.is_empty() {
                text.clone()
            } else {
                text.lines()
                    .enumerate()
                    .map(|(i, l)| {
                        if i == 0 {
                            l.to_string()
                        } else if l.is_empty() {
                            indent.trim_end().to_string()
                        } else {
                            format!("{indent}{l}")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            out.replace_range(pos..pos + tok.len(), &body);
        }
    }
    out
}

/// Substitute all `{{TOKEN}}` occurrences from `values`. Fails if any `{{...}}`
/// token remains afterward, catching a token the map forgot.
pub fn substitute(doc: &str, values: &BTreeMap<&str, String>) -> Result<String> {
    let mut out = doc.to_string();
    for (token, value) in values {
        out = out.replace(&format!("{{{{{token}}}}}"), value);
    }
    if let Some(pos) = out.find("{{") {
        let tail = &out[pos..];
        let end = tail.find("}}").map(|e| pos + e + 2).unwrap_or(out.len());
        bail!("unsubstituted token: {}", &out[pos..end]);
    }
    Ok(out)
}

/// The whole pipeline for one master: strip the authoring section, expand the
/// shared snippets and then the project's sections in the master and in every
/// `extra` value, merge `extra` over the standing map for `project`, and
/// substitute.
pub fn resolve(master: &str, project: &str, extra: &[(String, String)]) -> Result<String> {
    let values = project_values(project)?;
    let mut map = token_map(project);
    for (key, value) in extra {
        map.insert(key.as_str(), expand_project(&expand_shared(value), &values));
    }
    let doc = expand_project(&expand_shared(&strip_project_variables(master)), &values);
    substitute(&doc, &map)
}

/// The standing token map: the autodetected project name. Everything else a
/// project sets comes from its file, through `expand_project`.
pub fn token_map(project: &str) -> BTreeMap<&str, String> {
    BTreeMap::from([("PROJECT", project.to_string())])
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn strips_project_variables_section() {
        let doc =
            "# Title\n\nintro\n\n## Project variables\n\n| a | b |\n\ntext\n\n## Roles\n\nbody\n";
        let out = strip_project_variables(doc);
        assert!(
            !out.contains("Project variables"),
            "section not stripped: {out:?}"
        );
        assert!(out.contains("## Roles"), "following section lost: {out:?}");
        assert!(out.contains("intro"), "preceding content lost: {out:?}");
        assert!(
            out.contains("## Roles\n\nbody"),
            "Roles must sit flush: {out:?}"
        );
    }

    #[test]
    fn substitutes_known_tokens() {
        let mut map = BTreeMap::new();
        map.insert("PROJECT", "gpt-x".to_string());
        let out = substitute("model is {{PROJECT}}.", &map).expect("known token resolves");
        assert_eq!(out, "model is gpt-x.");
    }

    #[test]
    fn shared_snippet_expands() {
        let out = expand_shared("a {{SHARED_LAUNCH}} b");
        assert!(out.contains("no-pipes"), "snippet not expanded: {out:?}");
        assert!(!out.contains("{{SHARED_LAUNCH}}"), "token left: {out:?}");
    }

    #[test]
    fn shared_snippet_indents_under_a_bullet() {
        let out = expand_shared("- {{SHARED_LAUNCH}}");
        let second = out.lines().nth(1).expect("snippet spans several lines");
        assert!(
            second.starts_with("  ") && !second.starts_with("   "),
            "continuation must sit under the bullet text: {second:?}"
        );
    }

    #[test]
    fn shared_snippet_flush_left_stays_flush() {
        let out = expand_shared("{{SHARED_LAUNCH}}");
        for line in out.lines() {
            assert!(
                !line.starts_with(' '),
                "flush-left placement must not indent: {line:?}"
            );
        }
    }

    #[test]
    fn unsubstituted_token_is_an_error() {
        let map = BTreeMap::new();
        let err = substitute("{{MISSING}}", &map).expect_err("missing token is an error");
        assert!(err.to_string().contains("{{MISSING}}"), "err: {err}");
    }

    #[test]
    fn embedded_resolve_spec_master_fully_resolves() {
        assert_resolves(crate::RESOLVE_SPEC);
    }

    #[test]
    fn embedded_resolve_waves_master_fully_resolves() {
        assert_resolves(crate::RESOLVE_WAVES);
    }

    #[test]
    fn embedded_resolve_spar_master_fully_resolves() {
        assert_resolves(crate::RESOLVE_SPAR);
    }

    #[test]
    fn embedded_resolve_swarm_master_fully_resolves() {
        assert_resolves(crate::RESOLVE_SWARM);
    }

    /// The swarm document is a layer, not a procedure of its own: it must send
    /// the orchestrator to the spar loop it layers on, or it is a list of
    /// changes to nothing.
    #[test]
    fn resolve_swarm_runs_the_spar_loop_beneath_it() {
        assert!(emit(crate::RESOLVE_SWARM, &[]).contains("Run `orchestrate resolve spar`"));
    }

    #[test]
    fn embedded_hunt_master_resolves_in_every_mode() {
        for (_, mode) in modes() {
            assert_resolves_with(crate::HUNT, &mode);
        }
    }

    /// Every hunt mode's values, by name.
    fn modes() -> Vec<(&'static str, Vec<(String, String)>)> {
        hunt_modes()
            .map(|name| (name, hunt_mode(name).expect("listed mode loads")))
            .collect()
    }

    /// A snippet embedded in a brief must stay inside the brief's blockquote,
    /// or the hunter reads the rest of the question as the orchestrator's prose.
    #[test]
    fn a_snippet_in_a_brief_stays_quoted() {
        let out = expand_shared(">    lead\n>    {{SHARED_HOST_FOOTPRINT}}\n\nafter");
        let quoted: Vec<&str> = out.lines().take_while(|l| !l.is_empty()).collect();
        assert!(quoted.len() > 2, "snippet did not expand: {out:?}");
        for line in &quoted {
            assert!(line.starts_with(">    "), "line left the quote: {line:?}");
        }
    }

    /// The host-and-footprint list is the one item both hygiene and
    /// verification carry, each for its own subject.
    #[test]
    fn hygiene_and_verification_both_carry_the_host_footprint() {
        for name in ["hygiene", "verification"] {
            let mode = hunt_mode(name).expect("mode exists");
            assert!(emit(crate::HUNT, &mode).contains("NUMA topology"));
        }
    }

    /// Every mode file must fill exactly the same tokens, or one mode resolves
    /// and another bails on whatever the master asked for and it forgot.
    #[test]
    fn hunt_modes_fill_the_same_tokens() {
        let keys = |set: &[(String, String)]| -> Vec<String> {
            let mut k: Vec<String> = set.iter().map(|(k, _)| k.clone()).collect();
            k.sort();
            k
        };
        let all = modes();
        let (_, first) = all.first().expect("at least one hunt mode");
        for (name, mode) in &all {
            assert_eq!(keys(first), keys(mode), "mode {name}");
        }
    }

    #[test]
    fn embedded_spar_master_fully_resolves() {
        assert_resolves(crate::SPAR);
    }

    /// Every emitted document, each hunt mode included.
    pub(crate) fn every_emit() -> Vec<String> {
        let mut out = every_standalone_emit();
        out.push(emit(crate::RESOLVE_SWARM, &[]));
        out
    }

    /// Every emitted document that is a whole procedure on its own. The swarm
    /// document is left out: it layers on the spar loop, whose document carries
    /// the launch rules for it.
    fn every_standalone_emit() -> Vec<String> {
        let mut out: Vec<String> = [
            crate::RESOLVE_SPEC,
            crate::RESOLVE_WAVES,
            crate::RESOLVE_SPAR,
            crate::SPAR,
        ]
        .into_iter()
        .map(|m| emit(m, &[]))
        .collect();
        for (_, mode) in modes() {
            out.push(emit(crate::HUNT, &mode));
        }
        out
    }

    /// Every document sends the agent to `hrafnar list`, since that is the only
    /// place the available providers and profiles are resolved.
    #[test]
    fn every_emit_sends_the_agent_to_hrafnar_list() {
        for doc in every_standalone_emit() {
            assert!(
                doc.contains("run `hrafnar list`"),
                "missing hrafnar list: {doc}"
            );
        }
    }

    /// Every document launches `hrafnar`, so every one carries the harness
    /// timeout workaround, and none keeps a blanket ban that contradicts it.
    #[test]
    fn every_emit_carries_the_bash_timeout_rule() {
        for doc in every_standalone_emit() {
            assert!(
                doc.contains("`timeout: 18000000`"),
                "missing the bash timeout rule"
            );
            assert!(
                !doc.contains("Never set a timeout on anything."),
                "blanket timeout ban contradicts the rule"
            );
        }
    }

    /// The launcher was renamed from `review` to `hrafnar`, and `--provider` to
    /// `--harness`, so a master keeping an old spelling would send the agent to a
    /// command that no longer exists. Every fresh launch pins a provider, since a
    /// profile may define several and the default pick varies by host. And no
    /// launch passes an archetype: the brief is the whole instruction, so a
    /// persona configured elsewhere would be a hidden one.
    #[test]
    fn every_launch_uses_current_hrafnar_syntax() {
        for doc in every_emit() {
            for stale in [
                "--profile",
                "--session",
                "--provider",
                "| review",
                "`review ",
                "`review`",
                ".review.toml",
                "review config",
            ] {
                assert!(!doc.contains(stale), "stale launcher syntax {stale:?}");
            }
            for line in doc.lines().filter(|l| l.contains("| hrafnar ")) {
                assert!(
                    !line.contains(" -a ") && !line.contains("--archetype"),
                    "launch with an archetype: {line:?}"
                );
                if line.contains("| hrafnar message") {
                    continue;
                }
                assert!(
                    line.contains("--harness "),
                    "launch without --harness: {line:?}"
                );
            }
        }
    }

    /// The user names the model for every role, so no document may name one
    /// itself. Spar's partner is a codex session by design, which is a provider
    /// and not a Claude model, so spar passes too.
    #[test]
    fn no_emit_names_a_claude_model() {
        for doc in every_emit() {
            let lower = doc.to_lowercase();
            for model in ["opus", "sonnet", "fable", "haiku", "agent("] {
                assert!(!lower.contains(model), "names a model: {model:?}");
            }
        }
    }

    /// Every loop that launches Claude agents carries the report-file rule.
    /// Spar is exempt: its only partner is a codex session.
    #[test]
    fn every_loop_carries_the_report_file_rule() {
        let mut loops: Vec<String> = [
            crate::RESOLVE_SPEC,
            crate::RESOLVE_WAVES,
            crate::RESOLVE_SPAR,
        ]
        .into_iter()
        .map(|m| emit(m, &[]))
        .collect();
        for (_, mode) in modes() {
            loops.push(emit(crate::HUNT, &mode));
        }
        for doc in loops {
            assert!(
                doc.contains("## A Claude agent writes its own report to disk"),
                "missing the report-file rule"
            );
        }
    }

    #[test]
    fn sections_split_on_level_one_headings() {
        let got = sections("\n# a\n\nfirst\n## kept\n\n# b-c\nsecond\n").expect("parses");
        assert_eq!(
            got,
            vec![
                ("a".to_string(), "first\n## kept".to_string()),
                ("b-c".to_string(), "second".to_string()),
            ]
        );
        assert_eq!(section_token("PROJECT", "b-c"), "PROJECT_B_C");
    }

    #[test]
    fn sections_refuse_stray_text_and_duplicates() {
        assert!(sections("stray\n# a\n").is_err());
        assert!(sections("# a\nx\n# a\ny\n").is_err());
    }

    /// Every project file parses and carries only sections the procedure has a
    /// slot for, and every slot is used by some emitted document, so neither a
    /// typo in a project file nor a slot no master reads survives the gate.
    #[test]
    fn project_files_fill_only_real_slots() {
        for (name, _) in PROJECT_FILES {
            project_values(name).expect("project file has only known sections");
        }
        let raw: Vec<String> = [
            crate::RESOLVE_SPEC,
            crate::RESOLVE_WAVES,
            crate::RESOLVE_SPAR,
            crate::RESOLVE_SWARM,
            crate::SPAR,
            crate::HUNT,
        ]
        .into_iter()
        .map(expand_shared)
        .collect();
        for (slot, _) in PROJECT_SECTIONS {
            let tok = format!("{{{{{}}}}}", section_token("PROJECT", slot));
            assert!(
                raw.iter().any(|doc| doc.contains(&tok)),
                "no master uses {tok}"
            );
        }
    }

    #[test]
    fn an_empty_slot_leaves_no_trace() {
        let values = vec![("PROJECT_X".to_string(), String::new())];
        assert_eq!(expand_project("a\n\n{{PROJECT_X}}\n\nb", &values), "a\n\nb");
        assert_eq!(
            expand_project("- a\n{{PROJECT_X}}\n- b", &values),
            "- a\n- b"
        );
    }

    #[test]
    fn a_filled_slot_is_placed_like_a_snippet() {
        let values = vec![("PROJECT_X".to_string(), "one\ntwo".to_string())];
        assert_eq!(expand_project("- {{PROJECT_X}}", &values), "- one\n  two");
    }

    /// Every known project resolves every document, its sections spliced in.
    #[test]
    fn every_project_resolves_every_document() {
        for (project, _) in PROJECT_FILES {
            for master in [
                crate::RESOLVE_SPEC,
                crate::RESOLVE_WAVES,
                crate::RESOLVE_SPAR,
                crate::RESOLVE_SWARM,
                crate::SPAR,
            ] {
                resolve(master, project, &[]).expect("resolves");
            }
            for (_, mode) in modes() {
                resolve(crate::HUNT, project, &mode).expect("resolves");
            }
        }
    }

    fn emit(master: &str, extra: &[(String, String)]) -> String {
        resolve(master, "orchestrate", extra).expect("master should fully resolve")
    }

    /// An embedded master must carry no token the map does not fill, and must
    /// emit plain ascii.
    fn assert_resolves(master: &str) {
        assert_resolves_with(master, &[]);
    }

    fn assert_resolves_with(master: &str, extra: &[(String, String)]) {
        let out = emit(master, extra);
        assert!(!out.contains("Project variables"));
        // Output is pure ascii: no escapes, and no gremlin characters (em-dash,
        // smart quotes) that a hand edit to a master could smuggle in.
        assert!(!out.contains('\x1b'), "output must carry no ANSI escapes");
        if let Some(ch) = out.chars().find(|c| !c.is_ascii()) {
            panic!("non-ascii character in emitted document: {ch:?}");
        }
    }
}
