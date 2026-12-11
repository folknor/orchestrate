# Procedure packages

How orchestrate's procedures are packaged, found, layered and validated. The
code is the authority: `src/package.rs` reads and structurally validates one
package, `src/registry.rs` loads and layers the set, `src/template.rs` resolves
a procedure, `src/admin.rs` implements `check`, `install` and `list`,
`src/xdg.rs` locates the data root, `src/config.rs` and `src/git.rs` name the
project, and `build.rs` embeds the bundled packages.

## What a package is

A package is either an uncompressed tar or an unpacked directory with the same
layout. One reader serves both, and the same entry rules apply to either form.
At its root sits `package.toml`; every other file is one the manifest names,
directly or through a mode directory, or one of the two fixed section files
`shared.md` and `values.md`.

There are two kinds:

- A **base** package carries procedures (masters, optionally with a directory
  of mode files), the slots those procedures expose, and the shared snippets
  they expand.
- An **overlay** carries one project's `values.md`, filling the slots of the one
  base package it extends. It carries no procedures, slots or snippets.

## Entry rules

Enforced on every package read, tar or directory, bundled or not:

- Only regular files and directories. In a tar, a symlink, hard link, device or
  any other entry type is refused. In a directory, entries are inspected without
  following symlinks, so a symlink inside the package is refused.
- Paths must be relative and stay inside the package: an absolute path or any
  `..` component is refused. A leading `./` is normalized away, and a tar's bare
  `./` directory entry is accepted. Other directory entries in a tar are checked
  for the same safety and otherwise ignored.
- Names and paths must be UTF-8.
- Only `.md` and `.toml` files.
- File contents must be UTF-8.
- Caps: `MAX_FILE_BYTES` per file, `MAX_TOTAL_BYTES` across the package, and
  `MAX_FILES` files, all constants in `src/package.rs`.
- A path appearing twice (possible in a tar) is refused.

## Manifest: `package.toml`

The manifest is TOML, and unknown fields are refused at every level.

```toml
format = 1

[package]
name = "core"
kind = "base"            # or "overlay"
version = "0.1.0"        # optional, informational only
uses = ["other-base"]    # optional, bases only

[[procedure]]
command = ["resolve", "waves"]
source = "resolve-waves.md"
summary = "One line, shown in --help."

[[procedure]]
command = ["hunt"]
source = "hunt.md"
summary = "..."
modes = "hunt"           # directory of mode files
mode-prefix = "HUNT"     # token prefix the mode files fill

[slots.gate]
default = ""
doc = "What the slot is for."
```

An overlay's manifest:

```toml
format = 1

[package]
name = "piners"
kind = "overlay"
project = "piners"
extends = "core"
```

Fields:

- `format`: must equal `FORMAT` in `src/package.rs` (currently 1); any other
  value is refused.
- `package.name`: an identifier (lower-case ascii letters, digits and inner
  dashes; no leading or trailing dash). Reserved names, `RESERVED_NAMES` in
  `src/package.rs`, are refused; `projects` is reserved because it is the
  overlay folder of the install layout.
- `package.kind`: `base` or `overlay`.
- `package.version`: optional free text, shown by `list` and `check`, never
  compared.
- `package.uses`: base packages whose shared snippets and slots this package's
  procedures may use. Each entry must be an identifier and must not name the
  package itself. An overlay with any `uses` entry is refused: it carries no
  snippets to expand.
- `package.project` and `package.extends`: required on an overlay, refused on a
  base. Both are identifiers. `extends` is a single package name, not a list:
  an overlay fills the slots of exactly one base.
- `[[procedure]]`: bases only.
  - `command`: one or more identifier words. The first word must not be one of
    `RESERVED_COMMANDS` in `src/package.rs`, the builtins the tool answers
    itself (`flush`, `transcripts`, `cost`, `install`, `check`, `list`, `help`).
  - `source`: path of the master within the package; must end in `.md` and
    exist.
  - `summary`: the help line for the command.
  - `modes` and `mode-prefix`: given together or not at all. `modes` is a
    directory within the package (a trailing `/` is ignored); every file
    directly in it is a mode, named by its stem, which must be an identifier and
    end in `.md`. The directory must hold at least one mode, and every mode file
    must fill exactly the same set of `# name` sections. `mode-prefix` must be
    upper-case ascii letters and underscores, must not be `SHARED` or
    `PROJECT`, and must not start with `SHARED_` or `PROJECT_`.
- `[slots.NAME]`: bases only. `NAME` is an identifier; `default` (may be empty)
  is what a project without a value gets, and `doc` describes the slot. The
  bundled slots are declared in `procedures/core/package.toml`.

Within one package, no command may equal or be a prefix of another (`resolve`
next to `resolve waves` is refused), since the longer would be unreachable or
read as a mode of the shorter.

## Section files

`shared.md`, `values.md` and every mode file are `# name` section files: each
`# ` line starts a section whose body runs to the next one, trimmed of the blank
lines around it. Non-blank text before the first heading, a section name used
twice, and a section name that is not an identifier, are errors.

- `shared.md` (optional, base): each section is the snippet `{{SHARED_NAME}}`.
- `values.md` (required on an overlay, refused on a base): each section fills
  the slot of that name, `{{PROJECT_NAME}}`.
- A mode file: each section fills `{{PREFIX_NAME}}` for the procedure's
  `mode-prefix`.

A section name maps to its token by upper-casing it and turning dashes into
underscores: `# bz-scope` fills `{{PROJECT_BZ_SCOPE}}`.

Any file in the package that the manifest does not account for is refused as
stray.

## Resolution

Masters, `shared.md` sections and mode sections are
[minijinja](https://docs.rs/minijinja) templates, so `{{`, `{%` and `{#` are
syntax in them (a literal is written `{{ "{{" }}` or inside
`{% raw %}...{% endraw %}`). Overlay values are data: they are never parsed,
and template syntax in one comes out verbatim. Block tags alone on their line
leave no trace (`trim_blocks`, `lstrip_blocks`), so a heading tied to a slot is
written

```
{% if PROJECT_FOO %}
## Heading

{{PROJECT_FOO}}
{% endif %}
```

A *site* is the exact text `{{NAME}}`, no spaces, found by the engine's
tokenizer, so the same text inside a raw block, a comment or a string is not
one. Splicing and slot placement act only at sites, and text they insert is
never rescanned.

For one procedure of a base package, in one mode when it has modes, for one
project:

1. The package's scope is itself plus every base it lists in `uses`. Its shared
   snippets and its slots are those declared across the scope; a snippet or a
   slot declared twice across the scope is an error.
2. Every piece (the master, each shared section, each section of the mode) is
   parsed alone, so a syntax error names the piece. Shared snippets are spliced
   at their sites in the mode's sections, then snippets and mode sections at
   their sites in the master, re-indented to the site's position: under a `- `
   bullet, two columns past the dash; inside a blockquote, the `>` prefix
   carried onto every line. One pass; snippets do not nest. A piece with a tag
   spanning lines cannot be placed under an indent, and a piece that forms a
   tag opener with the text beside its site is refused. The result is one
   template.
3. Its names are checked by token, branches that never run included: a
   `SHARED_*` or mode-prefix name left (no such section, or not written as an
   exact site) is an error, so is a `PROJECT_*` name that is not a slot of the
   scope, and so is the name `slot`, which the resolver reserves.
4. Each slot starts at its default and is overridden by the values of every
   overlay of the project that extends a package of the scope. Slot sites are
   taken left to right: an empty value whose site stands alone on its source
   line (ignoring whitespace and `>`) drops the line, plus one blank line when
   blanks sit on both sides; every other site places its value like a snippet.
   Placement follows the source line, not the rendered one: a site after a
   block tag on the same line is not alone on its line.
5. The template is rendered with `PROJECT`, the project name, and every slot by
   its `PROJECT_*` name in its context, so a slot can be tested (`{% if %}`) or
   filtered like any string. An undefined name is an error.

## Project identity

The project a document is resolved for is, in order:

1. `--project NAME`, given before the command or after it (after the mode, for
   a moded procedure); it may also follow `list`. It is refused for `flush`,
   `transcripts`, `cost`, `check` and `install`, refused twice, and refused empty.
2. The `project` string key of the nearest `brokkr.toml` walking up from the
   working directory. A `brokkr.toml` found without that key is an error, not a
   reason to fall through.
3. The repository name of the working directory's git `origin` remote.
4. Otherwise an error naming `--project`.

The name is used as found, and documents show it so. Its overlays are looked
up by the name lower-cased, since an overlay's `project` is a lower-case
identifier while a `brokkr.toml` key or a git remote (`MyRepo`) need not be. A
name that is still not an identifier after that (`my_repo`) can never match an
overlay; it is not refused, since most projects have no overlay and must still
emit.

A project with no overlay gets every slot's default. When the name came from
`--project` and no overlay matches it, emitting and `list` print a one-line
warning to stderr naming the projects that do have overlays, bundled or
installed, so a typo does not pass silently. A name from `brokkr.toml` or git
is not warned about.

## The data root

Installed packages live under
`$XDG_DATA_HOME/orchestrate/procedures/`. An `XDG_DATA_HOME` that is unset,
empty or not absolute is ignored and `$HOME/.local/share` stands in; if `HOME`
is then unset or not absolute, the data root cannot be determined.

```
<root>/<name>.tar  or  <root>/<name>/                         a base package
<root>/projects/<project>/<name>.tar  or  .../<name>/          an overlay
```

- A missing root, or a missing project folder, is simply empty.
- A package's `name` must match its file stem or directory name.
- Anything directly under the root that is neither a directory nor a `.tar`
  file is a stray file and an error; so is a non-directory `projects`, a
  non-directory entry in `projects/`, and anything in a project folder that is
  neither a directory nor a `.tar`.
- An overlay directly under the root, or a base in a project folder, is an
  error.
- An overlay's `project` must match the folder it sits in.
- Only the current project's folder is read, so a broken overlay of another
  project cannot break this one.
- Symlinks at the root and project-folder level are followed, so a package may
  be linked in from a checkout; symlinks inside a package are still refused.

When the data root cannot be determined, help and argument errors still work
against the bundled packages alone, but every verb that touches the root
(emitting, `check`, `install`, `list`) fails.

When an installed base is broken (unreadable, misplaced, failing a load-time
check, or a stray file at the root), the full set fails to load, and only
emitting fails with that error, which names the offending path. Arguments are
parsed against the bundled packages instead, so help (which notes the error on
stderr), `flush`, `transcripts`, `cost`, `check`, `install` and `list` still run;
`list` shows each broken install with its error. `check` and `install` skip
the installed package being replaced by its path's name before reading it, so
installing a fixed version over a broken one, with `--force`, works for bases
and overlays alike. They also validate against only what loads cleanly, so an
unrelated broken install or stray file does not block them: each one left out
is named on stderr, and the candidate fails only on its own conflicts or on
depending on something left out. An explicit `--project` with no overlay is
still warned about when emitting fails this way. A command word that fails to parse while installed
packages are broken reports the load error, since the command may be one a
broken package provides.

## Bundled packages

`build.rs` embeds every file under `procedures/` into the binary, keyed by its
path below `procedures/`, failing the build on anything unreadable, non-UTF-8 in
name, or neither a regular file nor a directory. The binary builds its bundled
set through the same `parse` an installed package goes through:

- Each directory directly under `procedures/` other than `projects/` is one base
  package, which must be named for its directory and must be a base.
- `procedures/projects/<project>/<name>/` is one bundled overlay, mirroring the
  installed layout, so the path repeats the project name when the overlay is
  named for its project. It must be an overlay, named for its directory, for the
  project of its folder.
- A file sitting directly in `procedures/` or anywhere in `procedures/projects/`
  outside that depth fails to load.

## Layering and precedence

Bundled < installed base packages < the project's overlays.

- Bases load bundled first, then every installed base in sorted path order. Two
  loaded packages sharing a name is an error, so an installed base cannot reuse
  a bundled package's name (`core`, say).
- Commands: an installed base may add commands, or replace a bundled command
  with exactly the same words; the replacement takes the bundled command's
  place in help order, and `list` marks the bundled one as replaced. Two
  installed bases claiming one command is an error, and so is any command that
  is a prefix of another from a different package.
- Overlays: if any overlay is installed in the project's folder, the installed
  overlays are used and every bundled overlay of that project is ignored;
  otherwise the bundled ones are used. Each overlay must extend a loaded base,
  each of its sections must name a slot that base declares, and no two overlays
  of the project may set the same slot of the same base.

## Validation

At every load (every invocation, before arguments are parsed; the embedded tree
is parsed once per load):

- Every bundled package parses under the rules above, and every bundled
  overlay, for every project, is checked against the bases (extends a loaded
  base, names only its slots, no slot set twice).
- Every installed base parses, is placed correctly and named for its path.
- Every base's `uses` names a loaded package.
- Every procedure of every base assembles in every mode and passes the name
  checks of resolution step 3, and no base declares a slot that none of those
  assembled templates reads, at a site or as a name it takes from its context
  (by the engine's analysis, not a text search; a read only inside a mode
  section the master never places does not count).
- Command collisions as described under layering.
- Every procedure of every installed base resolves, in every mode, on its slot
  defaults, under the character policy below.
- Every procedure summary passes the character policy.

The character policy holds every resolved document, wherever it is resolved
(load, `check`, `install`, and every emit, so an overlay placed by hand is held
to it too): UTF-8, with newline and tab the only control characters allowed.
Refused are every other control character (CR, ESC, DEL and the C1 controls,
U+009B among them), the bidi embedding, override and isolate controls U+202A
to U+202E and U+2066 to U+2069, the byte order mark U+FEFF, and the line and
paragraph separators U+2028 and U+2029. The rule is on the resolved document,
not on input files: a CRLF that section parsing consumes never reaches the
output, one in a master does and is refused. An overlay may therefore carry a
project's own prose in any language. That the bundled set is plain ascii is
this repository's convention, held by its tests, not a package rule.

When a project's overlays are looked up (emit, `list`): the project name must
be one path component; installed overlays are read, placed and checked against
the bases.

Held by the test suite rather than at load, for the bundled set only: every
bundled procedure resolves in every mode on defaults and through every bundled
overlay, to plain ascii; every `orchestrate ...` code span in an emitted
document parses; retired verb names fail to parse; and the content-policy tests
over the bundled documents.

## `check`, `install`, `list`

- `orchestrate check PACKAGE` reads the tar or directory once and validates it
  as if it were installed: a base is loaded into the registry in place of any
  installed base of its name, getting every load-time check including full
  resolution; an overlay is checked against the loaded bases in place of any
  installed overlay of its name in its project's folder (installed bases and
  sibling overlays that do not load are left out of the check and named on
  stderr rather than failing it), and every procedure of
  the base it extends, or of a base that uses it, must resolve through it in
  every mode. Success prints one line.
- `orchestrate install PACKAGE [--force]` runs the same check on the same bytes
  it then writes, so the package cannot change between the two. A base goes to
  `<root>/<name>`, an overlay to `<root>/projects/<project>/<name>`, as a `.tar`
  when given a tar and a directory when given one. Without `--force` an
  existing install of the name in either form is refused; with it, both forms
  are removed as the new one goes in. Writing happens under a dot-prefixed
  temporary name in the destination directory and is renamed into place.
- `orchestrate list` shows every loaded base with its kind, version, layer and
  origin, its commands and modes and which are replaced, then every installed
  base left out as broken with its error, then the project (or why it cannot be
  determined) and its overlays with each slot it fills and that slot's doc from
  the base, or `no overlay`, or the error when the project's overlays do not
  load. Broken bases are found by admitting installed bases one at a time until
  no more can be, so one that `uses` another loads whatever order they sort in.

There is no `pack` or `uninstall`: `tar cf` and `rm` cover them.
