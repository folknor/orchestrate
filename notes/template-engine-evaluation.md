# Template engine evaluation: minijinja, oxiplate, jutsu

Outcome: minijinja was adopted. The resolver as built differs from the
recommendation below: snippets and mode sections are spliced at sites found by
minijinja's tokenizer, and slot values are placed by a resolver function rather
than an `indent` filter. `reference/packages.md` ("Resolution") is the design;
this file is the record of the evaluation only.

Trigger: bz orchestrate#37. When an optional slot is empty, the heading above it
stays in the output. The fix chosen is a general template engine that can wrap
the heading and the slot in a conditional. The three candidates are cloned
under `research/`. Maturity (age, adoption) is not a criterion. Maintenance
status is.

## Verdict

**Adopt minijinja.** It is the only candidate that meets all of the hard
requirements: it renders at runtime, it can list a template's variables
statically, it has includes and macros, and it does not HTML-escape markdown.
Oxiplate is compile-time only and cannot work with runtime packages at all.
Jutsu's pure-Rust evaluator does have a real runtime mode, but it rejects
includes and macros, renders an undefined name as an empty string, and has no
API for listing variables.

## What the resolver does today (what any replacement must keep)

- `{{SHARED_*}}`, `{{HUNT_*}}`, `{{PROJECT_*}}` and `{{PROJECT}}` are plain
  string splices done in this order: shared, then project, then substitute
  (`src/template.rs`).
- **Splicing is indent-aware.** This is easy to miss, and it is the part a
  template engine will not do for us. A snippet stored flush left gets
  re-indented to wherever its token sits. After a `- ` bullet its continuation
  lines are indented by two columns. Inside a `>    ` blockquote the prefix is
  carried onto every line, and blank lines get the prefix trimmed to `>`.
  Real cases include `hunt/hygiene.md` and `verification.md` (`>    {{SHARED_HOST_FOOTPRINT}}`),
  `resolve-waves.md` and others (`- {{SHARED_INSTRUCTION_FILES}}`), and
  `resolve-spar.md` (`  {{SHARED_STALE_DIAGNOSTICS}}`). Tests pin this
  behaviour: `shared_snippet_indents_under_a_bullet` and
  `a_snippet_in_a_brief_stays_quoted`.
- An empty slot whose token stands alone on its line removes that line and
  one neighbouring blank line. This is the special case #37 runs into.
- Slots are also used inline: `resolve-spec.md` has
  `...technical-implementation-spec.md{{PROJECT_SPEC_EXTRA_READS}}. T`.
- Snippets carry tokens of their own (`shared.md` carries `{{PROJECT_BZ_SCOPE}}`
  and `{{PROJECT_SCOUT}}`), and hunt mode files carry `{{SHARED_*}}`. The
  nesting is one level deep.
- Load-time checks: `unused_slots` (a slot no procedure reads) and the
  registry's overlay-section-without-slot check. The first check is a
  substring search for the token after shared expansion. Any `{{` left after
  substitution is an error.
- Nothing in `procedures/` uses `{%` or `{#`. No master mentions a literal
  `{{` in prose today, and it could not, because `substitute` would reject it.

## Per question

### Runtime rendering

| | Runtime templates? |
|---|---|
| minijinja | Yes, and it is the main mode: `Environment::add_template_owned(name, source)`, `template_from_named_str`, or `set_loader(closure)`. Templates from a tar or a directory can be read into strings and registered. |
| oxiplate | **No. It is compile-time only.** It is a proc-macro derive (`oxiplate-derive`, `syn`/`quote`). Templates are inline or files read at build time. The public surface has no render-a-string function, so it has no runtime mode, vestigial or otherwise. It cannot serve installed packages. Disqualified. |
| jutsu | Partly. `jutsu_core::rust_eval::render(source, vars, autoescape)` really does work at runtime without CPython. However it is a subset evaluator, and its own module doc says it *declines* `include`, `import`, `extends`, `macro`, call blocks, `with` and `set` blocks. It only works as a library with `default-features = false`, because the default feature pulls in pyo3. The main engine (the Python-wrapped one) does not apply to us. |

### Static knowledge of referenced variables

- **minijinja**: `Template::undeclared_variables(nested)` walks the AST
  (`compiler/meta.rs`). It ignores control flow, so a variable referenced only
  inside `{% if %}` is still reported, which is the behaviour we want. Two
  caveats. First, it does **not** follow `include`, `import` or `extends`, so
  our check would have to union the variables across the master and every
  template it includes. That is easy if include targets are literal names; we
  should require literal names. Second, it reports globals and functions too
  (`namespace`, for example), so we filter by prefix or by known names. If an
  unparsable template is passed in, it returns an empty set rather than an
  error, so parse first (`add_template` fails loudly) and then analyse.
- **oxiplate**: not applicable, because it is compile-time only.
- **jutsu**: there is no API for this. We would have to walk `parser::Av`
  ourselves. Undefined names evaluate to an empty string without any error
  (module doc: "undefined name -> empty string"), so the runtime cannot catch
  a typo either. Both of our validations would have to be written from
  scratch against an internal AST.

### Snippets that contain tokens (shared and hunt layering)

- **minijinja**: there are three approaches.
  1. Register each `shared.md` section as a named template such as
     `shared/preamble` and use `{% include "shared/preamble" %}`. Included
     templates see the caller's context, so `{{ PROJECT_SCOUT }}` inside a
     snippet resolves.
  2. Render each snippet first and pass the result in as a variable. This is
     closest to today's flow.
  3. Use macros, which are heavier than we need.

  The catch with all three is indentation: `include` and plain `{{ x }}` do
  not re-indent. minijinja's `indent` filter accepts a string prefix and a
  `blank=` flag (`filters.rs`), so `{{ SHARED_HOST_FOOTPRINT | indent(">    ",
  blank=true) }}` works. It puts the full `>    ` on blank lines rather than
  `>`, so the emitted output changes trivially. The bullet case becomes
  `indent(2)`. That makes indentation the author's job at every call site,
  where today it is automatic. Alternatively we can keep our `splice` as a
  pre-pass for snippets and use the engine only for project values and
  conditionals. I recommend the second option.
- **oxiplate**: it has `include`, but only at compile time.
- **jutsu**: `include` and `macro` are declined in pure Rust, so layering
  would remain our own string pre-pass.

### Escaping, literal `{{`, whitespace

- **minijinja**: the default auto-escape callback chooses by file extension:
  html, htm and xml get HTML escaping, json and yaml get JSON (behind a
  feature), and everything else gets none. If we name templates `*.md`, or set
  `set_auto_escape_callback(|_| AutoEscape::None)`, nothing is escaped.
  Literal `{{` in prose is written as `{% raw %}...{% endraw %}` or as
  `{{ "{{" }}`. Delimiters can be changed with `set_syntax` (not behind a
  feature in this version), but that is not needed. Whitespace: by default
  block tags leave their newline behind, so a markdown heading inside
  `{% if %}` will leave blank lines. `trim_blocks(true)` plus
  `lstrip_blocks(true)` fixes this, so a tag alone on its own line disappears
  completely. `keep_trailing_newline` also exists. Set all three. Fine control
  is available with `-` and `+` modifiers.
- **oxiplate**: built-in escapers are on by default, and escaping is a central
  feature. That does not matter here.
- **jutsu**: escaping is a boolean argument to `render`, so it can be turned
  off. `render` uses `lexer::Config::default()`, so trim and lstrip are not
  reachable through the public entry point without changing the crate.

### Error quality for package authors

- **minijinja**: `Error` has `name()` (the template name), `line()` and
  `range()` (a byte span). `display_debug_info()` shows the surrounding source
  with a marker, using the default `debug` feature. `UndefinedBehavior::Strict`
  turns an unknown variable into a render error that carries a location.
  Name templates by their package path, for example
  `core/procedures/hunt.md`, and an error points straight at the file.
- **oxiplate**: errors are compile-time diagnostics with excellent spans,
  which is its stated focus. Package authors would never see them.
- **jutsu**: `RenderErr::{Parse, Runtime, Unsupported}(String)`. These are
  flattened messages with no structured line, column or template name. The
  lexer tracks line numbers, but the pure-Rust entry point flattens them to
  text.

### Maintenance, dependencies, MSRV, license

| | Recent activity (as of 2026-12-11) | Dependencies | MSRV | License |
|---|---|---|---|---|
| minijinja 3.1.0 | 190 commits in 90 days, last on 2026-12-02 | No required dependencies. The default features (builtins, debug, macros, multi_template, adjacent_loop_items, std_collections) pull in no crates. serde is optional; if we enable it, it is already in our tree. | 1.70 | Apache-2.0 |
| oxiplate 0.20.6 | 315 commits in 90 days, last on 2026-12-08, regular releases | proc-macro stack (`syn` 3, `quote`) | 1.85.1; developed on nightly | MIT OR Apache-2.0 |
| jutsu-core 3.1.2 | 110 commits in 90 days, last on 2026-12-09, mostly by one author. The roadmap is aimed at Python and WASM parity, not at Rust as a library. | None with `default-features = false`; pyo3 0.23 by default | Not declared | BSD-3-Clause |

All three are actively maintained. Our MSRV is 1.99 and our edition is 2024,
so none of them is a constraint. All the licenses are permissive.

### Migration pain

- **minijinja**: low. `{{SHARED_PREAMBLE}}` is already a valid Jinja
  expression: an identifier with no spaces. Every existing master and
  out-of-tree package therefore parses unchanged as a minijinja template, and
  renders the same if the same names are supplied as variables. Out-of-tree
  packages keep working without edits. Only templates that want the new
  behaviour change. For #37 that looks like this:

  ```
  {% if PROJECT_FOO %}
  ## Heading
  {{ PROJECT_FOO }}
  {% endif %}
  ```

  The real work is all on our side:
  1. Indentation. Either keep `splice` as a pre-pass or add `indent` filters
     at the bullet and blockquote sites. This is the largest decision.
  2. The empty-slot line removal. With `trim_blocks` it becomes unnecessary
     where authors use `{% if %}`, but bare `{{PROJECT_X}}` on its own line
     will leave a blank line when the value is empty. Either keep the
     line-dropping rule for standalone tokens or accept the change in the
     emitted output.
  3. `unused_slots` becomes `undeclared_variables` unioned over the
     templates.
  4. The leftover-`{{` check is replaced by `UndefinedBehavior::Strict`.
  5. A newly reachable risk: any prose that happens to contain `{%` or `{#`
     becomes syntax. Today there is none in the bundled packages. Out-of-tree
     packages need checking, and they will fail loudly at load, which is the
     right failure mode.
- **oxiplate**: not possible without dropping runtime packages.
- **jutsu**: syntax compatibility is the same as minijinja's, but we would
  keep our own layering and indentation, write our own variable walker, and
  lose undefined-variable errors. Little would be gained over what we have
  now.

## Main risk of adopting minijinja

**Content in snippets and slots stops being inert text.** A `{% include %}`
evaluates the snippet as a template. Rendering a value is safe (`{{ x }}`
outputs the string verbatim, without re-evaluating it), but any design that
renders a snippet or an overlay value *as a template* turns every `{` sequence
in third-party prose into syntax. For example, an overlay describing Jinja or
Handlebars would break. The same choice sets how much of the indent and
empty-line behaviour we keep. The rule should be decided up front: masters,
`shared.md` and mode files are templates, while overlay values are data. Pin
that rule with a test that feeds `{{ x }}` and `{% if %}` through an overlay
value and expects them back verbatim.

## Other findings

- minijinja's `undeclared_variables` returns an empty set rather than an
  error on a parse failure. Always parse (register) before analysing, or the
  unused-slot check passes without detecting anything.
- jutsu's pure-Rust `render` treats undefined names as empty strings and
  exposes no strict mode. As an engine for a validating resolver, that alone
  rules it out.
