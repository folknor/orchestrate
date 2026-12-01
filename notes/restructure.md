# Restructure: procedures as packages

The working plan for moving this repo's procedures into packages. Transient:
nothing durable may cite this file. The design as built is documented in
`reference/packages.md` and `AGENTS.md`; this file keeps only what is done,
how it deviated from the plan, and what remains.

## Done

- **S1** identity and XDG helpers: `--project`, then the nearest
  `brokkr.toml`, then the git origin repo name (`src/config.rs`, `src/git.rs`);
  the data root in `src/xdg.rs`.
- **S2** package model and reader (`src/package.rs`, the `tar` crate): one
  reader for tar and directory, entry rules, manifest parsing with unknown
  fields refused.
- **S3** masters, `shared.md` and `hunt/` moved into `procedures/core` with a
  `package.toml`; resolution through `Package`; registry-driven parsing and
  generated help. `## Project variables` is gone.
- **S4** layered registry (`src/registry.rs`), `--project`, test fixtures under
  `target/`.
- **S5** `check`, `install`, `list` (`src/admin.rs`).
- **S6** `projects/*.md` became bundled overlays; `PROJECT_FILES` and
  `PROJECT_SECTIONS` are gone.

### Deviations from the plan

- `extends` is a single base name, not a list: an overlay fills the slots of
  exactly one base.
- `uses` is refused on overlays.
- Bundled overlays sit at `procedures/projects/<project>/<name>/`, mirroring the
  installed layout, so an overlay named for its project doubles the name
  (`procedures/projects/piners/piners/`), rather than
  `procedures/projects/<name>/`.
- `pack` and `uninstall` were dropped, as planned; `tar cf` and `rm` cover them.
- `projects` is a reserved package name.
- The slot-usage check and the overlay checks run at every load. Full
  resolution of every procedure runs at load for installed bases only; for the
  bundled set it stays a test.
- An installed overlay replaces all of the project's bundled overlays, not just
  one of the same name.
- `resolve-spec.md` never carried the shared gate note that the bug list below
  attributed to it.

## Remaining steps

The orchestrator runs `brokkr check` and commits after each step; agents never
run `brokkr`.

- In parallel:
  - **S7** docs: `AGENTS.md`, `reference/packages.md`, `reference/INVENTORY.md`.
  - **S8** overlay content: #13 piners gate command, #20 mogwai overlay, #19
    pbfhogg instances, and #7 comment 1 (piners overlay content).
  - **S9** #19 slots in core masters: formatter, gate-command, measure and
    verify wording, and fix the false preamble claim.
- **S10** (after S9): wording items #21 (`spar.md`), #18 and #12
  (`resolve-spar.md` plus `shared.md` item-closing).

## Known bugs and smells still open

- An unknown project silently gets every slot default; a typo in the project
  name, or in `--project`, emits a plausible document.
- `shared.md`'s preamble says every concrete command, path or convention is a
  project variable, but the masters hard-code
  `reference/technical-implementation-spec.md` (`resolve-spec.md`), `brokkr fmt`
  examples (`resolve-spec.md`, `resolve-spar.md`, `shared.md`'s own gate note),
  and a whole passage on the brokkr lock (`resolve-spec.md` only). `shared.md`'s
  gate note contradicts the preamble directly. S9 addresses this.
- `expand_project`'s empty-value handling only drops a line the token has to
  itself; an empty token sharing a line is replaced inline, so one at the end of
  a line after a space would leave trailing whitespace. Latent.
- A literal `{{` anywhere in prose is a hard error at emit.
- Every invocation loads and validates every installed base before parsing
  arguments, so one broken installed package breaks every verb, `help` and
  `install --force` included; the only recovery is `rm`.
- `Slot.doc` and `Modes.dir` are parsed but nothing reads them (`list` could
  show slot docs).
- A project name derived from `brokkr.toml` or git that is not an identifier
  (upper case, say) can never match an overlay, since an overlay's `project`
  must be one; nothing says so.

## Open items

- #17 and #7 need a user ruling before they can be scheduled (#7 comment 1 is
  already slotted into S8 as piners overlay content).
