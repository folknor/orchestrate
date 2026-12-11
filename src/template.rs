// Turn a package's procedure into a resolved workflow document. Masters, shared
// snippets and mode sections are minijinja templates written by the base's
// author; overlay values are data and are never parsed. Resolution:
//
// 1. Assemble: splice the `{{SHARED_*}}` snippets into the mode sections, then
//    the snippets and mode sections into the master, each placed to the column
//    of its site. The result is one template source.
// 2. Check names on the assembled source, by token: no `SHARED_*` or mode name
//    left unspliced, no `PROJECT_*` name that is not a declared slot, and the
//    reserved function name `slot` nowhere.
// 3. Lower each bare slot site `{{PROJECT_X}}`: an empty value standing alone
//    on its line takes the line (and one blank) away; any other becomes a call
//    to `slot`, which places the value from Rust, so its text never reaches the
//    parser and it lands at its site's column like a snippet.
// 4. Render with `PROJECT` (the project name) and every slot value in the
//    context, so `{% if PROJECT_X %}` and filters see the values as strings.
//
// Splicing and lowering act only at sites: the exact text `{{NAME}}`, found by
// the engine's own tokenizer, so a token inside a raw block, a comment or a
// string is not one. Inserted text is never rescanned, so no value or snippet
// is expanded twice and the order of names cannot matter.
//
// Scope of a package's names, chosen as the simplest rule that keeps every
// bundled emit unchanged: a procedure and its mode files expand the shared
// snippets of their own package plus those of every base it lists in `uses`,
// and read the slots declared by the same set. A name declared twice across
// that set is an error rather than a silent precedence. `{{PROJECT}}` is not a
// slot: the resolver supplies it, as the project name.

use crate::package::{Kind, Package, Procedure, Slot};
use anyhow::{Context, Result, anyhow, bail};
use minijinja::machinery::{Span, Token, tokenize};
use minijinja::syntax::SyntaxConfig;
use minijinja::{AutoEscape, Environment, ErrorKind, UndefinedBehavior, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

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

/// The engine's syntax: block tags alone on their line leave no trace (so a
/// `{% if %}` around a heading drops cleanly), and a document keeps its final
/// newline.
fn syntax() -> Result<SyntaxConfig> {
    SyntaxConfig::builder()
        .trim_blocks(true)
        .lstrip_blocks(true)
        .keep_trailing_newline(true)
        .build()
        .map_err(|e| anyhow!("{e}"))
}

/// An environment for one resolution: strict about undefined names, escaping
/// nothing, with no templates registered, so an `include` or `import` names
/// nothing it can load.
fn environment() -> Result<Environment<'static>> {
    let mut env = Environment::new();
    env.set_syntax(syntax()?);
    env.set_undefined_behavior(UndefinedBehavior::Strict);
    env.set_auto_escape_callback(|_| AutoEscape::None);
    Ok(env)
}

/// The engine's tokens of `text`. A syntax error is reported against `name`.
fn lex<'a>(name: &str, text: &'a str) -> Result<Vec<(Token<'a>, Span)>> {
    tokenize(text, false, syntax()?)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| anyhow!("{name}: {e}"))
}

/// A site: the exact text `{{NAME}}`, as one interpolation of a bare name. A
/// spaced or whitespace-controlled spelling is an ordinary expression.
struct Site {
    start: usize,
    end: usize,
    name: String,
}

fn offset(o: u32) -> Result<usize> {
    usize::try_from(o).context("template offset out of range")
}

fn sites(text: &str, toks: &[(Token<'_>, Span)]) -> Result<Vec<Site>> {
    let mut out = Vec::new();
    for w in toks.windows(3) {
        if let [
            (Token::VariableStart, open),
            (Token::Ident(name), _),
            (Token::VariableEnd, close),
        ] = w
        {
            let (start, end) = (offset(open.start_offset)?, offset(close.end_offset)?);
            if text[start..end] == format!("{{{{{name}}}}}") {
                out.push(Site {
                    start,
                    end,
                    name: (*name).to_string(),
                });
            }
        }
    }
    Ok(out)
}

/// The prefix continuation lines take for text placed after `lead`, the part
/// of its line before the site. Text is stored flush left and re-indented to
/// wherever its site sits, so the same snippet can be a standalone paragraph in
/// one master and a list item in another. After a `- ` bullet marker the
/// continuation sits two columns past the dash, under the bullet's text; inside
/// a blockquote, as in a hunt brief, the whole `>    ` prefix is carried, so
/// the text stays inside the quote.
fn continuation(lead: &str) -> String {
    if lead.trim_start().starts_with("- ") {
        format!("{}  ", &lead[..lead.len() - lead.trim_start().len()])
    } else {
        lead.chars()
            .take_while(|c| c.is_whitespace() || *c == '>')
            .collect()
    }
}

/// `text` with `indent` put before every line but the first; a blank line gets
/// the indent with its trailing whitespace trimmed (`>` inside a quote).
fn place(text: &str, indent: &str) -> String {
    if indent.is_empty() {
        return text.to_string();
    }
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
}

/// Refuse placing template `text` (named `name`) under a non-empty indent when
/// one of its newlines falls inside a tag: the indent would land inside the
/// tag's syntax, or inside a string literal there.
fn check_placeable(name: &str, text: &str) -> Result<()> {
    let toks = lex(name, text)?;
    let mut open: Option<usize> = None;
    for (tok, span) in &toks {
        match tok {
            Token::VariableStart | Token::BlockStart => open = Some(offset(span.end_offset)?),
            Token::VariableEnd | Token::BlockEnd => {
                if let Some(from) = open.take() {
                    let to = offset(span.start_offset)?;
                    if text[from..to].contains('\n') {
                        bail!(
                            "{name}: a tag spans lines, so the text cannot be placed under an \
                             indent; place it flush left or keep each tag on one line"
                        );
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Replace every site in `host` (named `host_name`) whose name is a key of
/// `pieces` with that piece, placed at the site's column. The text each piece
/// brings is not rescanned. A piece that would form a tag opener with the text
/// on either side of it is refused: neither piece had that syntax on its own.
fn splice(host_name: &str, host: &str, pieces: &BTreeMap<String, String>) -> Result<String> {
    let toks = lex(host_name, host)?;
    let mut out = String::with_capacity(host.len());
    let mut seams = Vec::new();
    let mut last = 0;
    for site in sites(host, &toks)? {
        let Some(piece) = pieces.get(&site.name) else {
            continue;
        };
        out.push_str(&host[last..site.start]);
        let line_start = out.rfind('\n').map_or(0, |i| i + 1);
        let indent = continuation(&out[line_start..]);
        if !indent.is_empty() {
            check_placeable(&format!("{{{{{}}}}}", site.name), piece)
                .with_context(|| format!("placing it in {host_name}"))?;
        }
        seams.push((out.len(), site.name.clone()));
        out.push_str(&place(piece, &indent));
        seams.push((out.len(), site.name.clone()));
        last = site.end;
    }
    out.push_str(&host[last..]);
    let bytes = out.as_bytes();
    for (at, name) in seams {
        if at > 0 && at < bytes.len() && bytes[at - 1] == b'{' && b"{%#".contains(&bytes[at]) {
            bail!("{host_name}: `{{{{{name}}}}}` and the text beside it form a tag opener");
        }
    }
    Ok(out)
}

/// The assembled template source of `procedure` in `mode` (already checked to
/// exist when the procedure has modes): every piece parsed on its own first, so
/// a syntax error names the piece it is in, then the shared snippets spliced
/// into the mode sections and both into the master.
fn assemble(
    packages: &[Package],
    pkg: &Package,
    procedure: &Procedure,
    mode: &[(String, String)],
) -> Result<String> {
    let env = environment()?;
    let parse = |name: &str, text: &str| -> Result<()> {
        env.template_from_named_str(name, text)
            .map(|_| ())
            .map_err(|e| anyhow!("{name}: {e}"))
    };
    let mut pieces: BTreeMap<String, String> = BTreeMap::new();
    for (token, body) in snippets(packages, pkg)? {
        parse(&format!("shared section {{{{{token}}}}}"), &body)?;
        pieces.insert(token, body);
    }
    let mut mode_pieces = BTreeMap::new();
    for (token, body) in mode {
        let name = format!("mode section {{{{{token}}}}}");
        parse(&name, body)?;
        mode_pieces.insert(token.clone(), splice(&name, body, &pieces)?);
    }
    parse(&procedure.source, &procedure.text)?;
    pieces.extend(mode_pieces);
    splice(&procedure.source, &procedure.text, &pieces)
}

/// Check the names of an assembled template, by token, so a name in a branch
/// that never runs is checked too: no `SHARED_*` or `{prefix}_*` name left
/// unspliced, no `PROJECT_*` name that is not one of `slots`, and no `slot`,
/// the function lowering reserves. Returns the slots the template reads.
fn check_names(
    name: &str,
    text: &str,
    slots: &BTreeSet<String>,
    prefix: Option<&str>,
) -> Result<BTreeSet<String>> {
    let toks = lex(name, text)?;
    let mode_lead = prefix.map(|p| format!("{p}_"));
    for (tok, span) in &toks {
        let Token::Ident(id) = tok else { continue };
        let line = span.start_line;
        if *id == "slot" {
            bail!("{name}, line {line}: `slot` is reserved to the resolver");
        }
        if id.starts_with("SHARED_") || mode_lead.as_deref().is_some_and(|l| id.starts_with(l)) {
            bail!(
                "{name}, line {line}: `{id}` is not expanded: no such section, or not written \
                 exactly as `{{{{{id}}}}}`"
            );
        }
        if id.starts_with("PROJECT_") && !slots.contains(*id) {
            bail!("{name}, line {line}: `{id}` is not a slot of this package");
        }
    }
    let env = environment()?;
    let tmpl = env
        .template_from_named_str(name, text)
        .map_err(|e| anyhow!("{name}: {e}"))?;
    let mut read: BTreeSet<String> = tmpl
        .undeclared_variables(false)
        .into_iter()
        .filter(|v| slots.contains(v))
        .collect();
    for site in sites(text, &toks)? {
        if slots.contains(&site.name) {
            read.insert(site.name);
        }
    }
    Ok(read)
}

/// Lower the bare slot sites of `text`, left to right. An empty value whose
/// site stands alone on its line (ignoring whitespace and `>`) drops the line,
/// and one blank line when blanks then sit on both sides, so a project without
/// the value emits no trace of it. Every other site becomes `slot(NAME, N)`,
/// N indexing the returned indents, which places the value from Rust. Returns
/// the lowered source and the indents.
fn lower(
    name: &str,
    text: &str,
    values: &BTreeMap<String, String>,
) -> Result<(String, Vec<String>)> {
    let toks = lex(name, text)?;
    let mut out = String::with_capacity(text.len());
    let mut indents = Vec::new();
    let mut last = 0;
    for site in sites(text, &toks)? {
        let Some(value) = values.get(&site.name) else {
            continue;
        };
        out.push_str(&text[last..site.start]);
        let line_start = out.rfind('\n').map_or(0, |i| i + 1);
        let lead = &out[line_start..];
        let line_end = text[site.end..]
            .find('\n')
            .map_or(text.len(), |i| site.end + i);
        let alone = lead.chars().all(|c| c.is_whitespace() || c == '>') && line_end == site.end;
        if value.is_empty() && alone {
            out.truncate(line_start);
            let mut cut_end = (line_end + 1).min(text.len());
            let blank_before = line_start == 0 || out.ends_with("\n\n");
            if blank_before && text[cut_end..].starts_with('\n') {
                cut_end += 1;
            }
            last = cut_end;
            continue;
        }
        indents.push(continuation(lead));
        out.push_str(&format!(
            "{{{{ slot({:?}, {}) }}}}",
            site.name,
            indents.len() - 1
        ));
        last = site.end;
    }
    out.push_str(&text[last..]);
    Ok((out, indents))
}

/// Check, lower and render an assembled template. `values` are the slot
/// values by token; `prefix` is the procedure's mode prefix.
fn render(
    name: &str,
    text: &str,
    values: &[(String, String)],
    prefix: Option<&str>,
    project: &str,
) -> Result<String> {
    let values: BTreeMap<String, String> = values.iter().cloned().collect();
    let slots: BTreeSet<String> = values.keys().cloned().collect();
    check_names(name, text, &slots, prefix)?;
    let (lowered, indents) = lower(name, text, &values)?;
    let mut ctx: BTreeMap<String, String> = values.clone();
    ctx.insert("PROJECT".to_string(), project.to_string());
    let mut env = environment()?;
    let values = Arc::new(values);
    env.add_function(
        "slot",
        move |slot: &str, at: usize| -> Result<Value, minijinja::Error> {
            match (values.get(slot), indents.get(at)) {
                (Some(v), Some(indent)) => Ok(Value::from_safe_string(place(v, indent))),
                _ => Err(minijinja::Error::new(
                    ErrorKind::InvalidOperation,
                    format!("no slot `{slot}`"),
                )),
            }
        },
    );
    env.template_from_named_str(name, &lowered)
        .and_then(|t| t.render(Value::from(ctx)))
        .map_err(|e| anyhow!("{name}: {e}"))
}

/// The whole pipeline for one procedure of `pkg`, in `mode` if it has modes:
/// assemble the template, then check, lower and render it for `project`.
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
    let values = project_values(packages, overlays, pkg)?;
    let prefix = procedure.modes.as_ref().map(|m| m.prefix.as_str());
    let doc = assemble(packages, pkg, procedure, &extra)
        .and_then(|text| render(&procedure.source, &text, &values, prefix, project))
        .with_context(|| format!("resolving {}", procedure.source))?;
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

/// Slots of `pkg` that none of its procedures reads in any mode, judged on
/// each assembled template by the engine's own analysis (a bare site, or a
/// name the template reads from its context), not by text search: a slot
/// nothing reads would accept a project's value and silently drop it. A slot
/// read only in a mode section the master never places is unused. The registry
/// runs it on every package it loads, so the name checks of every assembled
/// template run at load too.
pub fn unused_slots(packages: &[Package], pkg: &Package) -> Result<Vec<String>> {
    let declared: BTreeSet<String> = slots(packages, pkg)?
        .keys()
        .map(|name| section_token("PROJECT", name))
        .collect();
    let mut read = BTreeSet::new();
    for p in &pkg.procedures {
        let modes: Vec<Vec<(String, String)>> = match &p.modes {
            None => vec![Vec::new()],
            Some(m) => m.modes.keys().filter_map(|name| m.values(name)).collect(),
        };
        let prefix = p.modes.as_ref().map(|m| m.prefix.as_str());
        for mode in modes {
            let text = assemble(packages, pkg, p, &mode)?;
            read.extend(check_names(&p.source, &text, &declared, prefix)?);
        }
    }
    Ok(pkg
        .slots
        .keys()
        .filter(|slot| !read.contains(&section_token("PROJECT", slot)))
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

    /// Splice the core snippets into `doc`.
    fn expand_shared(doc: &str) -> String {
        let pieces: BTreeMap<String, String> = core_snippets().into_iter().collect();
        splice("test", doc, &pieces).expect("splices")
    }

    /// Render `doc` with slot values `values` for project `p`.
    fn render_with(doc: &str, values: &[(&str, &str)]) -> Result<String> {
        let values: Vec<(String, String)> = values
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        render("test", doc, &values, Some("HUNT"), "p")
    }

    #[test]
    fn substitutes_the_project_name() {
        let out = render_with("model is {{PROJECT}}.", &[]).expect("resolves");
        assert_eq!(out, "model is p.");
    }

    /// #37: a heading tied to a slot renders only when the slot has a value,
    /// and the block tags leave no blank lines behind.
    #[test]
    fn a_conditional_heading_follows_its_slot() {
        let doc = "a\n\n{% if PROJECT_X %}\n## Heading\n\n{{PROJECT_X}}\n\n{% endif %}\nb\n";
        assert_eq!(
            render_with(doc, &[("PROJECT_X", "")]).expect("resolves"),
            "a\n\nb\n"
        );
        assert_eq!(
            render_with(doc, &[("PROJECT_X", "body")]).expect("resolves"),
            "a\n\n## Heading\n\nbody\n\nb\n"
        );
    }

    /// #38: an overlay value is data. Template syntax in it comes out verbatim,
    /// through a bare site and through an expression alike.
    #[test]
    fn slot_values_are_inert() {
        let value = "{{PROJECT}} {{ x }} {% if y %}{# z #}";
        let out = render_with("{{PROJECT_X}}|{{ PROJECT_X }}", &[("PROJECT_X", value)])
            .expect("resolves");
        assert_eq!(out, format!("{value}|{value}"));
    }

    /// #39: a value carrying another slot's site is not expanded, whichever
    /// way the two names sort.
    #[test]
    fn slot_order_cannot_matter() {
        let vals = [
            ("PROJECT_A", "{{PROJECT_B}}"),
            ("PROJECT_B", "{{PROJECT_A}}"),
        ];
        let out = render_with("{{PROJECT_A}} {{PROJECT_B}}", &vals).expect("resolves");
        assert_eq!(out, "{{PROJECT_B}} {{PROJECT_A}}");
    }

    /// A filled value lands at its site's column even inside a conditional.
    #[test]
    fn a_slot_is_placed_inside_a_block() {
        let doc = "{% if PROJECT_X %}\n- {{PROJECT_X}}\n{% endif %}\n";
        let out = render_with(doc, &[("PROJECT_X", "one\ntwo")]).expect("resolves");
        assert_eq!(out, "- one\n  two\n");
    }

    #[test]
    fn names_are_checked_in_branches_that_never_run() {
        for (doc, want) in [
            (
                "{% if false %}{{ PROJECT_TYPO }}{% endif %}",
                "PROJECT_TYPO",
            ),
            (
                "{% if false %}{% set PROJECT_T = PROJECT_T %}{% endif %}",
                "PROJECT_T",
            ),
            ("{{ SHARED_X }}", "SHARED_X"),
            ("{{HUNT_X}}", "HUNT_X"),
            ("{{ slot('PROJECT_X', 0) }}", "reserved"),
        ] {
            let e = render_with(doc, &[("PROJECT_X", "v")]).expect_err(doc);
            assert!(format!("{e:#}").contains(want), "{doc}: {e:#}");
        }
    }

    /// A site is a real interpolation: the same text in a raw block or a
    /// comment is not one, and the empty-line rule does not touch it.
    #[test]
    fn a_site_is_found_by_the_tokenizer() {
        let doc = "{% raw %}\n{{PROJECT_X}}\n{% endraw %}\n";
        let out = render_with(doc, &[("PROJECT_X", "")]).expect("resolves");
        assert_eq!(out, "{{PROJECT_X}}\n");
    }

    /// #40: a slot is read when the template reads it, not when its token
    /// appears as text: in a raw block it is prose.
    #[test]
    fn slot_use_is_judged_by_the_engine() {
        let slots = BTreeSet::from(["PROJECT_X".to_string(), "PROJECT_Y".to_string()]);
        let read = check_names(
            "t",
            "{% raw %}{{PROJECT_X}}{% endraw %}{% if PROJECT_Y %}y{% endif %}",
            &slots,
            None,
        )
        .expect("names check");
        assert_eq!(read, BTreeSet::from(["PROJECT_Y".to_string()]));
    }

    /// Two pieces that are plain text apart must not become a tag together.
    #[test]
    fn a_splice_cannot_open_a_tag() {
        let pieces = BTreeMap::from([("SHARED_OPEN".to_string(), "{".to_string())]);
        assert!(splice("t", "{{SHARED_OPEN}}{PROJECT_X}}", &pieces).is_err());
        assert!(splice("t", "{{SHARED_OPEN}}}", &pieces).is_ok());
    }

    /// A tag broken over lines cannot be indented: the indent would land
    /// inside the tag.
    #[test]
    fn a_tag_spanning_lines_is_not_indented() {
        let pieces = BTreeMap::from([(
            "SHARED_X".to_string(),
            "{% if\n  true %}x{% endif %}".to_string(),
        )]);
        assert!(splice("t", ">    {{SHARED_X}}", &pieces).is_err());
        assert!(splice("t", "{{SHARED_X}}", &pieces).is_ok());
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
    fn an_undefined_name_is_an_error() {
        assert!(render_with("{{MISSING}}", &[]).is_err());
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
        let values = [("PROJECT_X", "")];
        let r = |doc| render_with(doc, &values).expect("resolves");
        assert_eq!(r("a\n\n{{PROJECT_X}}\n\nb"), "a\n\nb");
        assert_eq!(r("- a\n{{PROJECT_X}}\n- b"), "- a\n- b");
        assert_eq!(r("a {{PROJECT_X}}b"), "a b");
    }

    #[test]
    fn a_filled_slot_is_placed_like_a_snippet() {
        let out = render_with("- {{PROJECT_X}}", &[("PROJECT_X", "one\ntwo")]).expect("resolves");
        assert_eq!(out, "- one\n  two");
    }

    #[test]
    fn a_mode_is_required_exactly_where_there_are_modes() {
        assert!(emit_for("hunt", None, "orchestrate").is_err());
        assert!(emit_for("spar", Some("defect"), "orchestrate").is_err());
        assert!(emit_for("hunt", Some("nope"), "orchestrate").is_err());
    }
}
