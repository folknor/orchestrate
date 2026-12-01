# Restructure: procedures as packages

The working plan for moving this repo's procedures into packages. Transient:
nothing durable may cite this file.

## 1. Inventory of today

Verified against the tree at the start of the restructure.

### Embedding

- `src/main.rs` `include_str!`s six masters from the repo root:
  `orchestrate.master.md` (serves `resolve spec`; the file name does not match
  its verb), `resolve-waves.master.md`, `resolve-spar.master.md`,
  `resolve-swarm.master.md`, `hunt.master.md`, `spar.master.md`.
- `src/template.rs` `include_str!`s `shared.md`.
- `build.rs` writes `embedded.rs` with two tables keyed by file stem, sorted:
  `PROJECT_FILES` (`projects/*.md`: dellingr, elivagar, pbfhogg, piners) and
  `HUNT_FILES` (`hunt/*.md`: defect, design, hygiene, performance,
  verification). Non-`.md` files are silently skipped, and a missing or
  unreadable directory silently yields an empty table.

### Resolution pipeline

In order, per emit:

1. Strip `## Project variables` (heading through the line before the next
   `## `). Only `orchestrate.master.md` has one.
2. Expand `{{SHARED_*}}` from `shared.md`'s `# name` sections, re-indented to
   the token's position: under a `- ` bullet, two columns past the dash; inside a
   blockquote, the `>` prefix carried onto every line. One pass, no nesting.
3. Expand `{{PROJECT_*}}` from the project file over the slot defaults. An
   empty value whose token stands alone on its line (ignoring whitespace and
   `>`) drops the line, plus one blank line when blanks sit on both sides;
   otherwise it is replaced inline. Filled values splice like shared snippets.
4. Substitute `{{PROJECT}}` (the project name; the only entry in the standing
   map).
5. Bail on any leftover `{{`.

Hunt mode values arrive as extra `{{HUNT_*}}` entries in the map, each first
run through shared and project expansion.

### Slots

`PROJECT_SECTIONS` in `src/template.rs`: `scout`, `bz-scope`, `gate`,
`implementer`, `measure`, `settle-with-user`, `spec-extra-reads`,
`user-only-ex`. Only `user-only-ex` has a non-empty default. A project file
section with no slot is an error; a project with no file gets every default.

### Checks

- At runtime: section parsing (stray text before the first heading, duplicate
  names), unknown slot in a project file, leftover token at emit.
- Test-only: every master resolves for every project file and every hunt mode;
  emits are ascii with no ESC; every slot is used by some master; hunt modes
  fill the same keys; content-policy tests (hrafnar list, bash timeout rule,
  current hrafnar syntax, no Claude model names, report-file rule, swarm points
  at the spar loop, hygiene and verification carry the host footprint); every
  `orchestrate ...` span in an emit parses; retired names (`bugs`, `resolve
  full`, `resolve light`, `resolve serial`) fail to parse.
- Note: the single-project content tests emit for project `orchestrate`, which
  has no project file, so they only ever see defaults.

### Project identity and CLI

- Project name comes from the nearest `brokkr.toml` walking up, string key
  `project`. No fallback, no flag; a missing file or key is an error.
- Verbs are parsed by hand in `parse`: `resolve MODE`, `hunt MODE`, `spar`,
  plus the builtins `flush [SECS]` and `transcripts`. The help text is a
  hand-written string, with only the hunt mode list generated.

## 2. Design

Decided with the user.

### Where procedures live

About 96% of procedures live in this repo and are bundled into the binary,
project overlays included. XDG is for the rare external package.

### Package format

- A package is an uncompressed tar, or an unpacked directory of the same
  layout. One reader serves both.
- Entries: regular files and directories only; no absolute paths, no `..`, no
  symlinks; only `.md` and `.toml`; UTF-8; a size cap.

### Manifest `package.toml`

- `format = 1`.
- `[package]`: `name`, `kind = base | overlay`, `version` (informational),
  `uses` (base packages whose shared snippets it may use); overlays also carry
  `project` and `extends`.
- `[[procedure]]`: `command` (words; must not shadow a builtin: `flush`,
  `transcripts`, `install`, `check`, `list`, `help`), `source`, `summary`,
  optional `modes` dir plus `mode-prefix`. Hunt becomes a generic mode family
  that keeps `{{HUNT_*}}` and the same-keys rule.
- `[slots.<name>]`: `default`, `doc`.
- Overlays carry `values.md` in today's `# slot` format.
- `## Project variables` goes away; slot docs live in the manifest.

### Source tree

- `procedures/core/`: masters renamed after their verb (e.g.
  `resolve-spec.md`), `shared.md`, the `hunt/` modes, `package.toml`.
- `procedures/projects/<name>/`: overlays (dellingr, elivagar, pbfhogg, piners,
  later mogwai).
- `build.rs` embeds every file under `procedures/` with `rerun-if-changed`; the
  binary builds its bundled set through the same reader user packages use.

### Layering

- Bundled < XDG-installed < project overlay.
- An installed base package may add commands or replace a bundled command
  (`list` shows it). Two installed packages claiming one command is an error.
- Overlays fill slots only, and only slots declared by the packages they
  extend. An unknown slot, or two overlays setting one slot, is an error.
- An installed overlay for a project replaces the bundled one.

### XDG layout

- Root: `${XDG_DATA_HOME:-$HOME/.local/share}/orchestrate/procedures/`; an
  empty variable counts as unset.
- Base packages at `<root>/<name>.tar` or `<root>/<name>/`; overlays at
  `<root>/projects/<project>/<name>(.tar)`.
- The package name must match its path, an overlay's `project` must match its
  folder, and stray files are errors. Everything loaded is validated, loudly.

### Project identity

`--project NAME`, else the nearest `brokkr.toml` `project` (a file present
without the key stays an error), else the git origin repo name (logic copied
from `/home/folk/Programs/bz/src/git.rs`: remote parsing, git env scrubbing,
`LC_ALL=C`), else an error naming `--project`.

### CLI

- `orchestrate [--project NAME] <command...> [mode]`.
- `install <archive|dir>`: check, then atomic copy; refuses to overwrite
  without `--force`.
- `check <archive|dir>`: the gate external repos use.
- `list`: packages, layer, path, commands, the active overlay and the slots it
  fills, or "no overlay".
- No `pack` or `uninstall`: `tar cf` and `rm` cover them.
- Help is generated from procedure summaries.

### Checks

- Structural checks run at check, install and load: sections, unknown and
  unused slots, mode keys, every procedure x mode resolves, ascii and no ESC,
  `orchestrate` spans parse, builtin collision.
- Content-policy and retired-name tests stay as tests over bundled packages
  only.
- `.expect` on user-reachable input becomes `Result`.

## 3. Steps

The orchestrator runs `brokkr check` and commits after each step; agents never
run `brokkr`.

- **S1** (parallel with S2): identity and XDG helpers - `src/config.rs`,
  `src/git.rs`, `src/xdg.rs`, the `src/main.rs` call site.
- **S2** (parallel with S1): package model and reader - `src/package.rs`,
  `Cargo.toml`, the `tar` crate.
- **S3** (after S2): move masters, `shared.md` and `hunt/` into
  `procedures/core` with a `package.toml`; resolve through `Package`;
  registry-driven parsing and help. Emits byte-identical to a pre-step
  snapshot.
- **S4** (after S1 and S3): layered registry, `--project`, test data root under
  `target/`.
- **S5** (after S4): `install`, `check`, `list`.
- **S6** (after S5): `projects/*.md` into `procedures/projects/<name>/` as
  bundled overlays; drop `PROJECT_FILES`. Byte-identical emits.
- Then in parallel:
  - **S7** docs: `AGENTS.md`, `reference/INVENTORY.md`.
  - **S8** overlay content: #13 piners gate command, #20 mogwai overlay, #19
    pbfhogg instances, and #7 comment 1 (piners overlay content).
  - **S9** #19 slots in core masters: formatter, gate-command, measure and
    verify wording, and fix the false preamble claim.
- **S10** (after S9): wording items #21 (`spar.md`), #18 and #12
  (`resolve-spar.md` plus `shared.md` item-closing).

## 4. Known bugs and smells

- An unknown project silently gets every slot default; a typo in the project
  name emits a plausible document.
- `shared.md`'s preamble says every concrete command, path or convention is a
  project variable, but the masters hard-code
  `reference/technical-implementation-spec.md` (`orchestrate.master.md`),
  `brokkr fmt` examples (`orchestrate.master.md`, `resolve-spar.master.md`,
  `shared.md`'s own gate-note), and a whole passage on the brokkr lock
  (`orchestrate.master.md` only). `shared.md`'s gate-note contradicts the
  preamble directly: it says the formatter and gate are named in prose, not as
  tokens.
- `.expect` in `shared()` and `hunt_mode()` in `src/template.rs`.
- `expand_project`'s empty-value handling only drops a line the token has to
  itself; a token sharing a line with other text and set empty is replaced
  inline, so a token at the end of a line after a space would leave trailing
  whitespace. No master triggers this today (the only inline slot,
  `spec-extra-reads`, is followed by `. T`); the smell is latent.
- The slot-usage check is test-only, though `AGENTS.md` says a slot no master
  uses fails the gate (true only because the gate runs the tests).
- `orchestrate.master.md`'s name does not match its verb, and its `## Project
  variables` table lists 3 of 8 slots (`spec-extra-reads`, `gate`,
  `user-only-ex`) and gives the retired `brokkr corpus --all` as the gate
  example.
- `reference/INVENTORY.md` still has a verb table listing `resolve full`,
  `resolve light` and `bugs.master.md`. It is a dated ruling log, so the older
  table is history, but the newest verb table lacks `swarm` and `hunt`, and the
  file reads as a log in a folder whose contents must be true.
- `build.rs` silently ignores non-`.md` files and treats a missing directory
  as empty.
- A literal `{{` anywhere in prose is a hard error at emit.
- Help text is hand-maintained outside the generated hunt mode list, so a new
  verb can be parsed but missing from `--help`.

## 5. Open items

- #17 and #7 need a user ruling before they can be scheduled (#7 comment 1 is
  already slotted into S8 as piners overlay content).
