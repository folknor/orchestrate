// Turn a package's procedure into a resolved workflow document: expand the
// `{{SHARED_*}}` snippets, splice in the project's `{{PROJECT_*}}` slot values,
// then substitute every remaining `{{TOKEN}}` with its autodetected value.
//
// Scope of a package's names, chosen as the simplest rule that keeps every
// bundled emit unchanged: a procedure and its mode files expand the shared
// snippets of their own package plus those of every base it lists in `uses`,
// and splice the slots declared by the same set. A name declared twice across
// that set is an error rather than a silent precedence. `{{PROJECT}}` is not a
// slot: the resolver supplies it, as the project name.

use crate::package::{Kind, Package, Procedure, Slot};
use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;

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
pub fn section_token(prefix: &str, name: &str) -> String {
    format!("{prefix}_{}", name.to_uppercase().replace('-', "_"))
}

/// `pkg` followed by every base it `uses`, looked up in `packages`.
fn scope<'a>(packages: &'a [Package], pkg: &'a Package) -> Result<Vec<&'a Package>> {
    let mut out = vec![pkg];
    for used in &pkg.uses {
        let Some(base) = packages.iter().find(|p| p.name == *used) else {
            bail!(
                "package `{}` uses `{used}`, which is not installed",
                pkg.name
            );
        };
        out.push(base);
    }
    Ok(out)
}

/// The shared snippets `pkg`'s procedures may expand, keyed by token.
///
/// Prose that appears identically in more than one procedure is held once in a
/// package's `shared.md`, so a change lands in every document that uses it.
/// Each `# name` section there is the snippet `{{SHARED_NAME}}`, and each master
/// carries the token where the text belongs, which keeps the text in position.
/// A snippet may itself contain ordinary tokens, which is why expansion runs as
/// its own pass before substitution rather than sharing the one map.
pub fn snippets(packages: &[Package], pkg: &Package) -> Result<Vec<(String, String)>> {
    let mut out: Vec<(String, String)> = Vec::new();
    for p in scope(packages, pkg)? {
        for (name, body) in &p.shared {
            let token = section_token("SHARED", name);
            if out.iter().any(|(t, _)| *t == token) {
                bail!("shared snippet `{name}` of `{}` is declared twice", p.name);
            }
            out.push((token, body.clone()));
        }
    }
    Ok(out)
}

/// The slots `pkg`'s procedures may splice, by name.
fn slots<'a>(packages: &'a [Package], pkg: &'a Package) -> Result<BTreeMap<&'a str, &'a Slot>> {
    let mut out = BTreeMap::new();
    for p in scope(packages, pkg)? {
        for (name, slot) in &p.slots {
            if out.insert(name.as_str(), slot).is_some() {
                bail!("slot `{name}` of `{}` is declared twice", p.name);
            }
        }
    }
    Ok(out)
}

/// The `{{PROJECT_*}}` values `pkg`'s procedures splice: the slot defaults of
/// its scope, overridden by the values of every overlay in `overlays` that
/// extends a package of that scope. The registry has already checked that each
/// overlay section names a slot of the package it extends and that no two
/// overlays set one slot; the check here only keeps a caller that skipped the
/// registry from dropping a value silently.
pub fn project_values(
    packages: &[Package],
    overlays: &[Package],
    pkg: &Package,
) -> Result<Vec<(String, String)>> {
    let scope_names: Vec<&str> = scope(packages, pkg)?
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    let mut values: Vec<(String, String)> = slots(packages, pkg)?
        .into_iter()
        .map(|(name, slot)| (name.to_string(), slot.default.clone()))
        .collect();
    for overlay in overlays {
        let Kind::Overlay { extends, .. } = &overlay.kind else {
            bail!("`{}` is not an overlay", overlay.name);
        };
        if !scope_names.contains(&extends.as_str()) {
            continue;
        }
        for (name, body) in &overlay.values {
            let Some(slot) = values.iter_mut().find(|(n, _)| n == name) else {
                bail!("overlay `{}`: no slot for section `# {name}`", overlay.name);
            };
            slot.1.clone_from(body);
        }
    }
    Ok(values
        .into_iter()
        .map(|(name, body)| (section_token("PROJECT", &name), body))
        .collect())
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
pub fn expand_shared(doc: &str, snippets: &[(String, String)]) -> String {
    splice(doc, snippets)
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
        // Escaped: the text has not yet passed `check_text`.
        bail!("unsubstituted token: {}", out[pos..end].escape_debug());
    }
    Ok(out)
}

/// The whole pipeline for one procedure of `pkg`, in `mode` if it has modes:
/// expand the shared snippets and then the project's slot values in the master
/// and in every mode value, merge the mode values over the standing map for
/// `project`, and substitute.
///
/// One procedure may serve several questions, each a mode file whose `# name`
/// sections fill the master's `{{PREFIX_NAME}}` tokens. The hunt is the bundled
/// case: the modes differ only in the brief put to the hunters and in how their
/// findings are consolidated and where they land. Its modes are never run as
/// one hunt with two briefs: a hunter given both returns the cheaper, more
/// concrete kind of finding, and a mode whose findings are individually small
/// loses every contest with a structural argument sharing its brief.
pub fn resolve(
    packages: &[Package],
    overlays: &[Package],
    pkg: &Package,
    procedure: &Procedure,
    mode: Option<&str>,
    project: &str,
) -> Result<String> {
    let extra = match (&procedure.modes, mode) {
        (None, None) => Vec::new(),
        (Some(modes), Some(name)) => modes
            .values(name)
            .with_context(|| format!("{}: no mode `{name}`", procedure.command.join(" ")))?,
        (Some(_), None) => bail!("{}: a mode is required", procedure.command.join(" ")),
        (None, Some(name)) => bail!(
            "{}: takes no mode, got `{name}`",
            procedure.command.join(" ")
        ),
    };
    let shared = snippets(packages, pkg)?;
    let values = project_values(packages, overlays, pkg)?;
    let mut map = token_map(project);
    for (key, value) in &extra {
        map.insert(
            key.as_str(),
            expand_project(&expand_shared(value, &shared), &values),
        );
    }
    let doc = expand_project(&expand_shared(&procedure.text, &shared), &values);
    let doc = substitute(&doc, &map).with_context(|| format!("resolving {}", procedure.source))?;
    check_text(&doc).with_context(|| format!("resolving {}", procedure.source))?;
    Ok(doc)
}

/// The character policy for every emitted document and every help summary.
/// Text is UTF-8: an overlay may carry a project's own prose in any language.
/// What is refused is what can act on a terminal or hide what an agent reads:
/// every control character but newline and tab (so CR, ESC, DEL and the C1
/// controls, U+009B among them, which some terminals read as CSI), the bidi
/// embedding, override and isolate controls, the byte order mark, and the
/// Unicode line and paragraph separators, which `str::lines` does not split on.
/// That the bundled set is also plain ascii is this repository's own
/// convention, held by its tests, not a rule for installed packages.
pub fn check_text(text: &str) -> Result<()> {
    for (n, line) in text.split('\n').enumerate() {
        if let Some(c) = line.chars().find(|&c| refused_char(c)) {
            bail!(
                "line {}: refused character {:?} (U+{:04X}): \
                 no control characters but newline and tab, no bidi controls",
                n + 1,
                c,
                u32::from(c)
            );
        }
    }
    Ok(())
}

fn refused_char(c: char) -> bool {
    (c.is_control() && c != '\t' && c != '\n')
        || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        || matches!(c, '\u{feff}' | '\u{2028}' | '\u{2029}')
}

/// The standing token map: the autodetected project name. Everything else a
/// project sets comes from its slot values, through `expand_project`.
pub fn token_map(project: &str) -> BTreeMap<&str, String> {
    BTreeMap::from([("PROJECT", project.to_string())])
}

/// Slots of `pkg` that none of its procedures or mode files carries, once its
/// shared snippets are expanded: a slot nothing reads would accept a project's
/// value and silently drop it. The registry runs it on every package it loads.
pub fn unused_slots(packages: &[Package], pkg: &Package) -> Result<Vec<String>> {
    let shared = snippets(packages, pkg)?;
    let mut raw: Vec<String> = Vec::new();
    for p in &pkg.procedures {
        raw.push(expand_shared(&p.text, &shared));
        for secs in p.modes.iter().flat_map(|m| m.modes.values()) {
            for (_, body) in secs {
                raw.push(expand_shared(body, &shared));
            }
        }
    }
    Ok(pkg
        .slots
        .keys()
        .filter(|slot| {
            let tok = format!("{{{{{}}}}}", section_token("PROJECT", slot));
            !raw.iter().any(|doc| doc.contains(&tok))
        })
        .cloned()
        .collect())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::package;

    pub(crate) fn bundled() -> Vec<Package> {
        package::bundled().expect("bundled packages parse")
    }

    /// The bundled overlays of `project`, checked against the bundled bases.
    fn bundled_overlays(project: &str) -> Result<Vec<Package>> {
        crate::registry::Registry::bundled_only()?.overlays_for(project)
    }

    /// Every project with a bundled overlay.
    fn bundled_projects() -> Vec<String> {
        let reg = crate::registry::Registry::bundled_only().expect("bundled packages load");
        reg.bundled_projects()
            .into_iter()
            .map(str::to_string)
            .collect()
    }

    fn core_snippets() -> Vec<(String, String)> {
        let all = bundled();
        let core = all
            .iter()
            .find(|p| p.name == "core")
            .expect("core is bundled");
        snippets(&all, core).expect("core snippets")
    }

    /// Emit `command` of the core package for `project`, in `mode`.
    fn emit_for(command: &str, mode: Option<&str>, project: &str) -> Result<String> {
        let all = bundled();
        let core = all
            .iter()
            .find(|p| p.name == "core")
            .expect("core is bundled");
        let words: Vec<String> = command.split(' ').map(str::to_string).collect();
        let proc = core.procedure(&words).expect("procedure exists");
        let overlays = bundled_overlays(project)?;
        resolve(&all, &overlays, core, proc, mode, project)
    }

    fn emit(command: &str, mode: Option<&str>) -> String {
        emit_for(command, mode, "orchestrate").expect("procedure should fully resolve")
    }

    /// Every procedure of every bundled package, in every mode it has, as
    /// (package, command, mode).
    fn every_invocation() -> Vec<(String, String, Option<String>)> {
        let mut out = Vec::new();
        for pkg in bundled() {
            for p in &pkg.procedures {
                let cmd = p.command.join(" ");
                match &p.modes {
                    None => out.push((pkg.name.clone(), cmd, None)),
                    Some(m) => {
                        for name in m.modes.keys() {
                            out.push((pkg.name.clone(), cmd.clone(), Some(name.clone())));
                        }
                    }
                }
            }
        }
        out
    }

    fn hunt_modes() -> Vec<String> {
        let all = bundled();
        let core = all
            .iter()
            .find(|p| p.name == "core")
            .expect("core is bundled");
        let hunt = core.procedure(&["hunt".to_string()]).expect("hunt exists");
        hunt.modes
            .as_ref()
            .expect("hunt has modes")
            .modes
            .keys()
            .cloned()
            .collect()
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
        let out = expand_shared("a {{SHARED_LAUNCH}} b", &core_snippets());
        assert!(out.contains("no-pipes"), "snippet not expanded: {out:?}");
        assert!(!out.contains("{{SHARED_LAUNCH}}"), "token left: {out:?}");
    }

    #[test]
    fn shared_snippet_indents_under_a_bullet() {
        let out = expand_shared("- {{SHARED_LAUNCH}}", &core_snippets());
        let second = out.lines().nth(1).expect("snippet spans several lines");
        assert!(
            second.starts_with("  ") && !second.starts_with("   "),
            "continuation must sit under the bullet text: {second:?}"
        );
    }

    #[test]
    fn shared_snippet_flush_left_stays_flush() {
        let out = expand_shared("{{SHARED_LAUNCH}}", &core_snippets());
        for line in out.lines() {
            assert!(
                !line.starts_with(' '),
                "flush-left placement must not indent: {line:?}"
            );
        }
    }

    #[test]
    fn the_character_policy_allows_prose_and_refuses_controls() {
        check_text("Svar \u{e6}rlig.\n\tinnrykk\n\u{200d}\u{200c}\u{200f}").expect("prose passes");
        for bad in [
            '\r', '\u{1b}', '\u{7f}', '\u{9b}', '\u{202a}', '\u{2069}', '\u{feff}', '\u{2028}',
        ] {
            let e = check_text(&format!("one\ntwo {bad}")).expect_err("refused");
            let e = e.to_string();
            assert!(e.starts_with("line 2:"), "{bad:?}: {e}");
            assert!(
                e.contains(&format!("U+{:04X}", u32::from(bad))),
                "{bad:?}: {e}"
            );
        }
    }

    #[test]
    fn unsubstituted_token_is_an_error() {
        let map = BTreeMap::new();
        let err = substitute("{{MISSING}}", &map).expect_err("missing token is an error");
        assert!(err.to_string().contains("{{MISSING}}"), "err: {err}");
    }

    /// Every procedure of every bundled package resolves in every mode, for
    /// the project with no file and for every project file, to plain ascii.
    /// Ascii is this repository's own convention for what it bundles; the
    /// character policy every document is held to is `check_text`.
    #[test]
    fn every_procedure_resolves_for_every_project() {
        let all = bundled();
        let mut projects = vec!["orchestrate".to_string()];
        projects.extend(bundled_projects());
        for (pkg, cmd, mode) in every_invocation() {
            let pkg = all.iter().find(|p| p.name == pkg).expect("listed package");
            let words: Vec<String> = cmd.split(' ').map(str::to_string).collect();
            let proc = pkg.procedure(&words).expect("listed procedure");
            for project in &projects {
                let overlays = bundled_overlays(project)
                    .unwrap_or_else(|e| panic!("overlay for {project}: {e:#}"));
                let out = resolve(&all, &overlays, pkg, proc, mode.as_deref(), project)
                    .unwrap_or_else(|e| panic!("{cmd} {mode:?} for {project}: {e:#}"));
                // Output is pure ascii: no escapes, and no gremlin characters
                // (em-dash, smart quotes) that a hand edit could smuggle in.
                assert!(!out.contains('\x1b'), "output must carry no ANSI escapes");
                if let Some(ch) = out.chars().find(|c| !c.is_ascii()) {
                    panic!("{cmd} {mode:?}: non-ascii character {ch:?}");
                }
            }
        }
    }

    /// The swarm document is a layer, not a procedure of its own: it must send
    /// the orchestrator to the spar loop it layers on, or it is a list of
    /// changes to nothing.
    #[test]
    fn resolve_swarm_runs_the_spar_loop_beneath_it() {
        assert!(emit("resolve swarm", None).contains("Run `orchestrate resolve spar`"));
    }

    /// A snippet embedded in a brief must stay inside the brief's blockquote,
    /// or the hunter reads the rest of the question as the orchestrator's prose.
    #[test]
    fn a_snippet_in_a_brief_stays_quoted() {
        let out = expand_shared(
            ">    lead\n>    {{SHARED_HOST_FOOTPRINT}}\n\nafter",
            &core_snippets(),
        );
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
            assert!(emit("hunt", Some(name)).contains("NUMA topology"));
        }
    }

    /// Every mode file of a family must fill exactly the same tokens, or one
    /// mode resolves and another bails on whatever the master asked for and it
    /// forgot. The reader refuses such a package; this pins that it still does
    /// for the bundled ones.
    #[test]
    fn mode_families_fill_the_same_tokens() {
        for pkg in bundled() {
            for p in &pkg.procedures {
                let Some(m) = &p.modes else { continue };
                let keys = |name: &str| -> Vec<String> {
                    let mut k: Vec<String> = m
                        .values(name)
                        .expect("listed mode")
                        .into_iter()
                        .map(|(k, _)| k)
                        .collect();
                    k.sort();
                    k
                };
                let first = m.modes.keys().next().expect("at least one mode");
                for name in m.modes.keys() {
                    assert_eq!(keys(first), keys(name), "mode {name}");
                }
            }
        }
    }

    /// Every emitted document, each hunt mode included.
    pub(crate) fn every_emit() -> Vec<String> {
        let mut out = every_standalone_emit();
        out.push(emit("resolve swarm", None));
        out
    }

    /// Every emitted document that is a whole procedure on its own. The swarm
    /// document is left out: it layers on the spar loop, whose document carries
    /// the launch rules for it.
    fn every_standalone_emit() -> Vec<String> {
        let mut out: Vec<String> = ["resolve spec", "resolve waves", "resolve spar", "spar"]
            .into_iter()
            .map(|c| emit(c, None))
            .collect();
        for mode in hunt_modes() {
            out.push(emit("hunt", Some(mode.as_str())));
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
        let mut loops: Vec<String> = ["resolve spec", "resolve waves", "resolve spar"]
            .into_iter()
            .map(|c| emit(c, None))
            .collect();
        for mode in hunt_modes() {
            loops.push(emit("hunt", Some(mode.as_str())));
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

    /// Every bundled overlay carries only sections some package has a slot
    /// for, and every slot of every bundled package is used by one of its
    /// procedures, so neither a typo in an overlay nor a slot no master reads
    /// survives the gate.
    #[test]
    fn bundled_overlays_fill_only_real_slots() {
        let all = bundled();
        let core = all
            .iter()
            .find(|p| p.name == "core")
            .expect("core is bundled");
        let projects = bundled_projects();
        assert!(!projects.is_empty(), "no bundled overlays");
        for name in &projects {
            let overlays = bundled_overlays(name).expect("overlay has only known sections");
            assert!(!overlays.is_empty(), "{name}");
            project_values(&all, &overlays, core).expect("overlay has only known sections");
        }
        for pkg in &all {
            let unused = unused_slots(&all, pkg).expect("scope resolves");
            assert!(
                unused.is_empty(),
                "{}: no procedure uses {unused:?}",
                pkg.name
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

    #[test]
    fn a_mode_is_required_exactly_where_there_are_modes() {
        assert!(emit_for("hunt", None, "orchestrate").is_err());
        assert!(emit_for("spar", Some("defect"), "orchestrate").is_err());
        assert!(emit_for("hunt", Some("nope"), "orchestrate").is_err());
    }
}
