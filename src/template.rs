// Turn the embedded master into a resolved workflow document: strip the
// authoring-only "Project variables" section, then substitute every `{{TOKEN}}`
// with its hardcoded or autodetected value.

use anyhow::{Result, bail};
use std::collections::BTreeMap;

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
    // Plain, not backticked: this token also lands inside the cold-review
    // prompt, where a backtick would be shell-literal rather than markup.
    ("CONTRACT_DOCS", "AGENTS.md and reference/INVENTORY.md"),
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
