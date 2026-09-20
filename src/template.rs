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
        "SHARED_FALSE_COMPLETION",
        "## A Claude agent's completion notification is not proof of completion\n\
         \n\
         The Claude harness fires completion notifications for Claude agents that are\n\
         still working. They arrive carrying `status: completed` and the usual note\n\
         about re-notification, and both of those fields read identically whether the\n\
         agent finished or not. Neither is a signal. This is not rare: one agent has\n\
         produced four of them in a single run.\n\
         \n\
         This is a defect in one harness, not a general property of asynchronous work,\n\
         and the scope matters because it decides what you may trust. It afflicts Claude\n\
         agents launched with the Agent tool, and nothing else. A codex run launched\n\
         through `review` is a separate operating-system process, and the signal that it\n\
         ended is that process exiting; a process does not exit while it is still\n\
         running. Codex exits are true. Only Claude agent notifications lie.\n\
         \n\
         The `result` field is the only discriminator, and you read it before you react\n\
         to anything:\n\
         \n\
         - **A real completion carries a report** - what was verified, what was fixed,\n  \
           what was rejected and why, mutation evidence, a commit sha. The agent is done.\n\
         - **A false completion carries no report**, only the agent's turn-ending\n  \
           narration: a status line, a note that it is waiting on a background command,\n  \
           an \"I will continue when it completes.\" The agent is still running.\n\
         \n\
         The test is substance, not format, and it is a judgment you make rather than a\n\
         field you check - there is no mechanical version of it, because the mechanical\n\
         fields lie. Judge it anyway: absence of a report is unmistakable in practice.\n\
         \n\
         On a false notification, do nothing. Do not message the agent, do not read the\n\
         files it may be editing, do not launch anything that touches its work, do not\n\
         infer tree state from it, and do not report that state to the user. Repetition\n\
         changes nothing - four false notifications is one running agent, not four\n\
         events. Wait for a notification that carries a report.\n\
         \n\
         The cost of getting this wrong is invisible afterward, which is why the rule is\n\
         absolute. A message sent to a running agent is injected into its live turn: the\n\
         work is corrupted mid-flight, and what you see later is a half-applied\n\
         migration, a change that appeared and then vanished, an agent verifying the\n\
         same thing twice. It presents as agent incompetence. It is not. You cannot\n\
         diagnose it after the fact, so you avoid causing it.",
    ),
    (
        "SHARED_STALE_DIAGNOSTICS",
        "Compiler and editor diagnostics read while ANY agent is mid-flight are ALWAYS\n\
         stale - Claude, codex, or anything else, since this is a property of the tree\n\
         being written under you rather than of who is writing it. The LSP lags behind\n\
         the tree, so what you are reading is a refactor in progress and not a broken\n\
         tree. Such a diagnostic is never a finding, never grounds to message an agent,\n\
         never grounds to re-run a gate, and never tree state worth reporting to the\n\
         user. Every contradicting diagnostic on record has been a stale mid-edit\n\
         snapshot; there is not yet a counterexample.",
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

/// The mode-specific half of `hunt.master.md`. One hunt procedure serves two
/// questions - what is wrong, and what is in the wrong shape or place - and the
/// only differences are the brief put to the hunters, how their findings are
/// consolidated and where they land, and which codex archetype suits the
/// reading. Selected by
/// `orchestrate hunt [MODE]` and merged over the ordinary token map.
///
/// The two are never run as one hunt with both briefs. A hunter given both
/// returns defects: a defect is concrete and a structural claim is an argument,
/// and a reader under a mixed brief takes the cheaper of the two.
pub const HUNT_DEFECT: &[(&str, &str)] = &[
    ("HUNT_MODE", "bug-hunt"),
    ("HUNT_ARCHETYPE", "bugs"),
    (
        "HUNT_FILING",
        "Findings go into `notes/bugs-*.md`, in the shape `orchestrate bugs` expects: one\n\
         document per coherent body of work, `## ` headings per finding, full detail\n\
         retained.\n\
         \n\
         Deduplicate as you file, so each finding is listed exactly once. Two hunters\n\
         over an overlapping boundary report the same thing twice, and one defect shows\n\
         up under three scopes; each is one entry, keeping the fuller writeup and naming\n\
         the other scopes it surfaced in. A finding listed twice is a finding fixed\n\
         twice - or, worse, fixed once and then hunted again from the copy.",
    ),
    (
        "HUNT_ARCHETYPE_NOTE",
        "The `bugs` archetype primes a bug-hunting persona, which is what this phase\n\
         wants.",
    ),
    (
        "HUNT_PURPOSE",
        "The standing procedure for producing the reports the bug-hunt loop consumes. It\n\
         is the phase before `orchestrate bugs`: that loop starts from a document stating\n\
         what is wrong and where, and this loop is how such a document comes to exist.",
    ),
    (
        "HUNT_BRIEF",
        "> What in this scope is wrong. What is incorrect under some input, unsafe under\n\
         > concurrency or a partial failure, in violation of a contract the repo says it\n\
         > keeps, or quietly doing something other than what its name, its signature, or\n\
         > its documentation claims.\n\
         \n\
         A finding is something the code does, not something it could be made to do\n\
         better. Say so, or the reports come back half full of preferences.",
    ),
];

/// The design half of the hunt: shape and placement rather than correctness.
pub const HUNT_DESIGN: &[(&str, &str)] = &[
    ("HUNT_MODE", "design-hunt"),
    ("HUNT_ARCHETYPE", "bare"),
    (
        "HUNT_FILING",
        "Findings are consolidated into exactly three documents, however many hunters\n\
         ran:\n\
         \n\
         - `notes/consolidations.md` - one decision answered in more than one place. The\n  \
           unit of an entry is the question, not the site: every site that answers it\n  \
           belongs to the one entry, along with where its single owner should live.\n\
         - `notes/structural.md` - shape and placement. The axes that should be types,\n  \
           and the moves, splits and rewrites, each with the payoff it buys.\n\
         - `notes/bugs.md` - the defects the hunters turned up on the way. They are not\n  \
           what you asked for, which is exactly why you invited them; they are also the\n  \
           findings the bugs loop can land immediately.\n\
         \n\
         Three documents, not one per hunter and not one per scope. A scope is how the\n\
         reading was divided up, and it is not how the work divides. A consolidation\n\
         spanning four scopes is one entry, and four hunters each reporting one end of it\n\
         are still one entry. Deduplicate across the whole hunt, not within a wave.",
    ),
    (
        "HUNT_ARCHETYPE_NOTE",
        "The `bare` archetype is the right one here. The question this hunt asks is in\n\
         the prompt in full, and a bug-hunting persona laid over it pulls a structural\n\
         reading back toward defects - which is the failure mode this mode exists to\n\
         avoid.",
    ),
    (
        "HUNT_PURPOSE",
        "The standing procedure for producing a structural reading of a codebase: where a\n\
         domain fact travels as a loose primitive, where one decision is answered\n\
         independently in several places, and where code would be better off living\n\
         somewhere else. Like the bug hunt it is a phase before something that lands\n\
         commits - `orchestrate bugs` for the findings that round down to fixes,\n\
         `orchestrate spar` for the ones that are a rewrite - and both of those start\n\
         from a document saying what should change and where.",
    ),
    (
        "HUNT_BRIEF",
        "> Three things, per scope:\n\
         >\n\
         > 1. **Axes that should be types.** Domain facts travelling as a primitive - a\n\
         >    string, an integer, a float, a bool, a bare tuple, a loosely keyed map -\n\
         >    where a type would make the wrong value impossible to construct, impossible\n\
         >    to swap with a sibling of the same primitive, or impossible to mint without\n\
         >    saying where it came from. Also failures that reach an operator or a machine\n\
         >    caller only as prose, where a typed outcome would let a caller branch.\n\
         >\n\
         > 2. **Decisions made in more than one place.** Sites that each answer the same\n\
         >    domain question independently - whether something is allowed, how it is\n\
         >    classified, what unit or currency applies, whether something is proven or\n\
         >    gone, which status an outcome maps to. The answers agree today only because\n\
         >    someone kept them in step, and nothing would catch them drifting. Name the\n\
         >    question, every site answering it, whether they already disagree, and where\n\
         >    the single owner should live.\n\
         >\n\
         > 3. **Structure.** A critical review of how the scope is organised and what\n\
         >    moving code around would buy long term: boundaries that do not follow the\n\
         >    real seams, files doing several unrelated jobs, types owned by the wrong\n\
         >    crate, dependency edges pointing the wrong way, state split from the\n\
         >    behaviour acting on it, test layouts mirroring an accident rather than the\n\
         >    design.\n\
         \n\
         Two distinctions do the work, and leaving them out is what turns this hunt into\n\
         a list of duplicated helpers:\n\
         \n\
         - **Duplicated code is not the quarry; a duplicated decision is.** Two identical\n  \
           helpers are harmless. Two places that independently decide the same thing are\n  \
           not, however little code each one is.\n\
         - **A deliberate re-check of one answer is not a duplicate.** Verifying the same\n  \
           value at every chokepoint is one answer confirmed twice, not two answers made\n  \
           up separately. Two copies held in step by a pairwise-agreement test, though,\n  \
           are a finding: the copies are still there, and the test catches only the drift\n  \
           it happens to exercise.\n\
         \n\
         Questions 2 and 3 overlap - a scattered decision often exists because the\n\
         structure offers it no home - and they stay separate questions anyway. One asks\n\
         whether an answer is made in one place; the other asks whether code is in the\n\
         right place.\n\
         \n\
         If the repo has already made this move somewhere, name those commits and tell\n\
         the hunter to read them. A worked example of the change you are asking for beats\n\
         any description of it.",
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
    fn embedded_hunt_master_resolves_in_both_modes() {
        assert_resolves_with(crate::HUNT, HUNT_DEFECT);
        assert_resolves_with(crate::HUNT, HUNT_DESIGN);
    }

    /// Both mode sets must fill exactly the same tokens, or one mode resolves
    /// and the other bails on whatever the master asked for and it forgot.
    #[test]
    fn hunt_modes_fill_the_same_tokens() {
        let keys = |set: &[(&str, &str)]| -> Vec<String> {
            let mut k: Vec<String> = set.iter().map(|(k, _)| (*k).to_string()).collect();
            k.sort();
            k
        };
        assert_eq!(keys(HUNT_DEFECT), keys(HUNT_DESIGN));
    }

    #[test]
    fn embedded_spar_master_fully_resolves() {
        assert_resolves(crate::SPAR);
    }

    /// An embedded master must carry no token the map does not fill, and must
    /// emit plain ascii.
    fn assert_resolves(master: &str) {
        assert_resolves_with(master, &[]);
    }

    fn assert_resolves_with(master: &str, extra: &[(&str, &str)]) {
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
        let mut map = token_map(&tiers, "orchestrate");
        for (key, value) in extra {
            map.insert(key, (*value).to_string());
        }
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
