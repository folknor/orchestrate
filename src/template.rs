// Turn the embedded master into a resolved workflow document: strip the
// authoring-only "Project variables" section, expand the `{{SHARED_*}}`
// snippets, then substitute every `{{TOKEN}}` with its hardcoded or
// autodetected value.

use anyhow::{Result, bail};
use std::collections::BTreeMap;

/// Prose that appears identically in more than one master, held once here so a
/// change lands in every document that uses it. Each master carries the
/// `{{SHARED_*}}` token where the text belongs, which keeps the text in
/// position - most of these introduce the command block or table directly
/// beneath them and cannot be hoisted into one appended block.
///
/// A snippet may itself contain ordinary tokens (SHARED_PROFILES names
/// `{{HOST_BLOCK}}`), which is why expansion runs as its own pass before
/// substitution rather than sharing the one map.
const SHARED: &[(&str, &str)] = &[
    (
        "SHARED_PREAMBLE",
        "The procedure is project-agnostic. Every concrete command, path, or convention\n\
         it names is a project variable, substituted per repository. The procedure itself\n\
         does not change between projects; only these values do.",
    ),
    (
        "SHARED_TIERS_RW",
        "The tokens above are hardcoded per project. The tokens below are instead\n\
         **autodetected** from the nearest `.review.toml`: the current host's `codex`\n\
         profiles are read, the `read-only` one supplying the read tier and the\n\
         `workspace-write` one the write tier, identified by sandbox rather than by name\n\
         since names drift (`deep`/`build` vs `read`/`write`).\n\
         \n\
         | Token | Meaning | Example |\n\
         |---|---|---|\n\
         | `{{CRITIQUE_PROFILE}}` | Profile name of the read-only tier | `deep` |\n\
         | `{{CRITIQUE_MODEL}}` | Its model | `gpt-5.6-sol` |\n\
         | `{{CRITIQUE_EFFORT}}` | Its reasoning effort | `xhigh` |\n\
         | `{{IMPLEMENT_PROFILE}}` | Profile name of the workspace-write tier | `build` |\n\
         | `{{IMPLEMENT_MODEL}}` | Its model | `gpt-5.6-terra` |\n\
         | `{{IMPLEMENT_EFFORT}}` | Its reasoning effort | `medium` |",
    ),
    (
        "SHARED_TIERS_RO",
        "The tokens above are hardcoded per project. The tokens below are instead\n\
         **autodetected** from the nearest `.review.toml`. Only the `read-only` tier is\n\
         used, identified by sandbox rather than by name since names drift\n\
         (`deep`/`build` vs `read`/`write`).\n\
         \n\
         | Token | Meaning | Example |\n\
         |---|---|---|\n\
         | `{{CRITIQUE_PROFILE}}` | Profile name of the read-only tier | `deep` |\n\
         | `{{CRITIQUE_MODEL}}` | Its model | `gpt-5.6-sol` |\n\
         | `{{CRITIQUE_EFFORT}}` | Its reasoning effort | `xhigh` |",
    ),
    (
        "SHARED_GATE_NOTE",
        "The project's **formatter** and **green-tree gate** are named in prose, not as\n\
         tokens - the orchestrator runs whatever the project uses (e.g. `brokkr fmt` /\n\
         `brokkr check`, or `pnpm run check` / `pnpm test`).",
    ),
    (
        "SHARED_PROFILES",
        "Profiles resolve per host from `[<host>.<provider>.<profile>]`, and one not\n\
         defined for the host running this procedure silently supplies nothing, so\n\
         confirm `.review.toml` carries `{{HOST_BLOCK}}` for this host before relying on\n\
         it. `--dry-run` prints the assembled prompt without sending.",
    ),
    (
        "SHARED_LAUNCH",
        "Launch in the background, one Bash call, the prompt piped in on stdin -\n\
         `echo ... | review` being the one sanctioned exception to the repo's no-pipes\n\
         rule - and nothing before or after it.",
    ),
    (
        "SHARED_INSTRUCTION_FILES",
        "Do not restate rules the agent already inherits. Never instruct any agent to\n\
         read `AGENTS.md` or `CLAUDE.md`. Doing so is at worst destructive:\n\
         `CLAUDE.md` is Claude-specific, so directing a codex agent to read it feeds\n\
         that agent a set of rules written for a different harness. Do instruct agents\n\
         to read the relevant contract and reference documents when a step rides on\n\
         them.",
    ),
    (
        "SHARED_POSTURE",
        "- This is NOT primarily about preserving existing stage boundaries.\n\
         - This is NOT primarily about preserving existing internal APIs.\n\
         - Prefer structural and architectural opportunities over micro-optimizations.\n\
         - Assume pre-1.0: breaking internal API is acceptable.\n\
         - Do not assume public or internal API stability matters pre-1.0.\n\
         - Assume we are willing to rewrite internals aggressively if the payoff is real.\n\
         - We do care about correctness and maintainability, but not about preserving old\n  \
           abstractions just because they already exist.\n\
         - Do not preserve structure just because it exists today.\n\
         - Do not preserve abstractions just because they are shared.\n\
         - Do not optimize for minimal or least-invasive change by default.\n\
         - Do not default to conservative or minimal suggestions.\n\
         - If you think the right move is a big rewrite, say so directly.\n\
         - Do not assume engineering time or resource constraints. We have unlimited\n  \
           resources.",
    ),
    (
        "SHARED_CONSTRAINTS",
        "## The two unwaivable constraints\n\
         \n\
         - **Commit on the main branch, never a branch.** No branches, no worktrees.\n\
         - **Never push.** Stop at the commit.",
    ),
    (
        "SHARED_FORK_BAN",
        "Never launch a fork. The harness can start a sub-agent as a fork of the calling\n\
         session, inheriting its entire conversation. Nothing here may be launched that\n\
         way - the plain Agent types are the only ones used. Every agent in this\n\
         procedure is meant to arrive with exactly what its document gives it and\n\
         nothing else, and a fork arrives already holding the launcher's conclusions.",
    ),
];

/// Project-specific tokens whose values do not vary at runtime. The review-tier
/// tokens and `HOST_BLOCK`/`PROJECT` are supplied separately (autodetected).
const HARDCODED: &[(&str, &str)] = &[
    ("ITEM_SOURCE", "TODO.md"),
    ("SPEC_EXTRA_READS", ""),
    ("EXTRA_GATES", ""),
    (
        "USER_ONLY_EX",
        "a credential, a partner test file, a ruling",
    ),
    ("BUG_SOURCE", "notes/bugs-*.md"),
    ("CROSS_REPO_SINK", "TODO.md"),
];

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
/// its dash.
pub fn expand_shared(doc: &str) -> String {
    let mut out = doc.to_string();
    for (token, text) in SHARED {
        let tok = format!("{{{{{token}}}}}");
        while let Some(pos) = out.find(&tok) {
            let line_start = out[..pos].rfind('\n').map_or(0, |i| i + 1);
            let prefix = &out[line_start..pos];
            let indent = if prefix.trim_start().starts_with("- ") {
                format!("{}  ", &prefix[..prefix.len() - prefix.trim_start().len()])
            } else {
                prefix.chars().take_while(|c| c.is_whitespace()).collect()
            };
            let body = if indent.is_empty() {
                (*text).to_string()
            } else {
                text.lines()
                    .enumerate()
                    .map(|(i, l)| {
                        if i == 0 || l.is_empty() {
                            l.to_string()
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
///
/// An empty value would otherwise leave an ugly empty inline-code span where the
/// template wrapped the token in backticks (e.g. step 7's `` `{{EXTRA_GATES}}` ``),
/// so an empty value also removes the surrounding backticks and one adjacent
/// space. A non-empty value keeps the backticks, wrapping the value.
pub fn substitute(doc: &str, values: &BTreeMap<&str, String>) -> Result<String> {
    let mut out = doc.to_string();
    for (token, value) in values {
        let tok = format!("{{{{{token}}}}}");
        if value.is_empty() {
            for wrapped in [format!("`{tok}` "), format!(" `{tok}`"), format!("`{tok}`")] {
                out = out.replace(&wrapped, "");
            }
        }
        out = out.replace(&tok, value);
    }
    if let Some(pos) = out.find("{{") {
        let tail = &out[pos..];
        let end = tail.find("}}").map(|e| pos + e + 2).unwrap_or(out.len());
        bail!("unsubstituted token: {}", &out[pos..end]);
    }
    Ok(out)
}

/// Build the full token map from the autodetected context plus the hardcoded set.
pub fn token_map<'a>(
    tiers: &'a crate::config::ReviewTiers,
    project: &'a str,
) -> BTreeMap<&'a str, String> {
    let mut map: BTreeMap<&str, String> = HARDCODED
        .iter()
        .map(|(k, v)| (*k, (*v).to_string()))
        .collect();
    map.insert("PROJECT", project.to_string());
    map.insert("HOST_BLOCK", format!("[{}.codex.*]", tiers.host));
    map.insert("CRITIQUE_PROFILE", tiers.critique_profile.clone());
    map.insert("CRITIQUE_MODEL", tiers.critique_model.clone());
    map.insert("CRITIQUE_EFFORT", tiers.critique_effort.clone());
    map.insert("IMPLEMENT_PROFILE", tiers.implement_profile.clone());
    map.insert("IMPLEMENT_MODEL", tiers.implement_model.clone());
    map.insert("IMPLEMENT_EFFORT", tiers.implement_effort.clone());
    map
}

#[cfg(test)]
mod tests {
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
        map.insert("CRITIQUE_MODEL", "gpt-x".to_string());
        let out = substitute("model is {{CRITIQUE_MODEL}}.", &map).expect("known token resolves");
        assert_eq!(out, "model is gpt-x.");
    }

    #[test]
    fn empty_value_drops_surrounding_backticks() {
        let mut map = BTreeMap::new();
        map.insert("EXTRA_GATES", String::new());
        let out =
            substitute("3. `{{EXTRA_GATES}}` - every gate", &map).expect("empty token resolves");
        assert_eq!(out, "3. - every gate", "empty span not cleaned: {out:?}");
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

    /// A snippet carrying a token of its own must resolve, which only holds
    /// because expansion runs as its own pass before substitution.
    #[test]
    fn shared_snippet_carrying_a_token_resolves() {
        let mut map = BTreeMap::new();
        map.insert("HOST_BLOCK", "[h.codex.*]".to_string());
        let expanded = expand_shared("{{SHARED_PROFILES}}");
        assert!(
            expanded.contains("{{HOST_BLOCK}}"),
            "snippet should still carry its own token: {expanded:?}"
        );
        let out = substitute(&expanded, &map).expect("snippet token must resolve");
        assert!(out.contains("[h.codex.*]"), "token unresolved: {out:?}");
    }

    #[test]
    fn unsubstituted_token_is_an_error() {
        let map = BTreeMap::new();
        let err = substitute("{{MISSING}}", &map).expect_err("missing token is an error");
        assert!(err.to_string().contains("{{MISSING}}"), "err: {err}");
    }

    #[test]
    fn embedded_master_fully_resolves() {
        assert_resolves(crate::MASTER);
    }

    #[test]
    fn embedded_bugs_master_fully_resolves() {
        assert_resolves(crate::BUGS);
    }

    #[test]
    fn embedded_hunt_master_fully_resolves() {
        assert_resolves(crate::HUNT);
    }

    #[test]
    fn embedded_spar_master_fully_resolves() {
        assert_resolves(crate::SPAR);
    }

    /// An embedded master must carry no token the map does not fill, and must
    /// emit plain ascii.
    fn assert_resolves(master: &str) {
        let doc = strip_project_variables(master);
        let doc = expand_shared(&doc);
        let tiers = crate::config::ReviewTiers {
            host: "h".into(),
            critique_profile: "deep".into(),
            critique_model: "sol".into(),
            critique_effort: "xhigh".into(),
            implement_profile: "build".into(),
            implement_model: "terra".into(),
            implement_effort: "medium".into(),
        };
        let map = token_map(&tiers, "orchestrate");
        let out = substitute(&doc, &map).expect("master should fully resolve");
        assert!(!out.contains("Project variables"));
        // Output is pure ascii: no escapes, and no gremlin characters (em-dash,
        // smart quotes) that a hand edit to a master could smuggle in.
        assert!(!out.contains('\x1b'), "output must carry no ANSI escapes");
        if let Some(ch) = out.chars().find(|c| !c.is_ascii()) {
            panic!("non-ascii character in emitted document: {ch:?}");
        }
    }
}
