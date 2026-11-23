# AGENTS.md

## The masters

The workflow documents live at the repo root. Each is a template: the tool
strips its `## Project variables` section, expands the `{{SHARED_*}}` snippets
held in `shared.md`, splices in the `{{PROJECT_*}}` sections of the project's
`projects/<name>.md`, substitutes the tokens, and prints the resolved
document. The masters are the product; `src/` is only the machinery that
resolves them.

| Master | Verb | What it is |
|---|---|---|
| `resolve-waves.master.md` | `orchestrate resolve waves` | The workhorse. Triages an item list with the user into new features, items too deep for a wave, wave items and items not worth doing; tags each wave item easy, medium or complex on its face and assigns it to one of two fixer tiers by complexity, not size; then works them in waves: parallel fixers over disjoint footprints, a reconciliation where they collide, one review, one green pass, one commit per wave. |
| `orchestrate.master.md` | `orchestrate resolve spec` | One deep item at a time, spec first. A scout inventories the item's context, then a fixed sequence of steps per item, verbatim prompts, orchestrator owns every commit. |
| `resolve-spar.master.md` | `orchestrate resolve spar` | One deep item at a time, sparred. A scout inventories the item's context (bz, standing procedure and decisions, the history, implementations and tests behind the footprint), then a fresh implementer works under `orchestrate spar`, with its own codex partner as the gate on every decision, and lands the item itself: sources, bz, gate and commit. No reviewer; a green agent only where a landed commit's report hedges on the gate. An item too large for one implementer runs as a chain of them over a shared design document. Every few items an accountant checks that each scout lateral ended somewhere, filing the ones nobody did. |
| `resolve-swarm.master.md` | `orchestrate resolve swarm` | The spar loop with several items in flight at once. A layer, not a procedure of its own: it sends the orchestrator to `orchestrate resolve spar` and states only what sharing the tree changes, winning where the two disagree. Items run at once only over disjoint footprints, up to a number of agents the user sets; every brief lists what the other agents own; agents commit by path and stop uncommitted when the gate is red only in others' files; the orchestrator runs one full gate when the tree settles, commits the waiting items, and lands shared-file hunks last. |
| `hunt.master.md` | `orchestrate hunt MODE` | The reconnaissance phase that produces the documents `resolve` consumes. Findings only, never fixes. `defect` asks what is wrong, `design` asks what is in the wrong shape or the wrong place, `hygiene` asks what has more than one owner or rests on an assumption about its host, `verification` asks what makes the tests and checks misleading, entangled or needlessly expensive, `performance` asks where the hot path spends its time and what redesign would stop it. |
| `spar.master.md` | `orchestrate spar` | Solo work on hard items with a codex session as the consensus gate on every substantive decision. |

`hunt` feeds `resolve waves`, whose triage sets the deepest items aside for
`resolve spec` or `resolve spar`. Every `resolve` loop works an item list the
user names explicitly, from any mix of sources - hunt documents, bz, a todo
file, pasted notes - and closes each item at the source it came from.
`resolve spar` hands each item to an implementer working under `spar`, which is
otherwise run directly on hand-picked items. The `resolve` and `hunt` modes are required: each `resolve` mode is a
whole procedure and each `hunt` mode a different question, so defaulting would
hand the caller the wrong workflow to run a session under.

One verb emits nothing: `orchestrate transcripts SESSION [ITEM...] [--grep
PATTERN]` (`src/transcripts.rs`) lists the subagents a Claude Code session
launched, read from the harness's own `subagents/` directory, with the hrafnar
sessions each ran, so `resolve spar`'s accountant can reach the transcripts
behind an item. The harness's file layout is undocumented, so the command fails
on a meta file missing a field it reads rather than guess.

Prose that appears in more than one master lives once in `shared.md`, never
duplicated into the masters: each `# name` section is the snippet
`{{SHARED_NAME}}`. Edit it there, and every document carrying the token gets the
change.

What differs between hunt modes lives in `hunt/<mode>.md`, one file per mode,
each `# name` section filling the hunt master's `{{HUNT_NAME}}`. Adding a file
adds the mode; every mode file must fill the same sections.

What differs between projects lives in `projects/<name>.md`, named for the
project `brokkr.toml` declares: each `# name` section fills the master's
`{{PROJECT_NAME}}` slot, and a project without a file, or without a section,
gets the slot's default from `PROJECT_SECTIONS` in `src/template.rs`. A section
with no slot, or a slot no master uses, fails the gate. Generic procedure goes
in the masters or `shared.md`; only what is true of one project goes in its
file.

## Mods

`mods/` holds Claude Code mods - plugins of TypeScript function hooks - that
back the masters at the harness level. `reap-subagent-tasks` sends a Claude
subagent back to stop its own background commands when it hands back its report
with any still running, so a late exit cannot wake it after its prompt cache has
lapsed. `orchestrator-watch`, once an orchestrator arms it through its tool,
wakes the main session after 55 minutes without a turn to keep its prompt cache
warm, and tells it when a subagent passes 90% of its context window. Check one with `claude plugin validate mods/<name>`. `brokkr check` lints the mods with oxlint
(`.oxlintrc.json`), format-checks them with oxfmt (`.oxfmtrc.json`), and runs
`orchestrator-watch`'s `*.test.ts` through `claude plugin test`; `brokkr fmt` does not
run oxfmt, so fix formatting with `oxfmt mods`. `brokkr install`
publishes each mod to `~/.claude/skills/<name>/`, which Claude loads as a
skills-directory plugin; each mod is an `[[install]]` copy step in `brokkr.toml`.

## Rules

### General rules

- Don't use gremlins! Em-dash, en-dash, strange quotes, whatever - they're all verboten.
- Don't remind the user of the rules. They wrote them, so they know them.
- The user can exempt you from any rule at any time.

**Exit-code convention.** Failure paths use `bail!` (anyhow renders the error and exits 1 with a message).

### Bash rules

- Never read or write from `/tmp`. All data lives in the project.
- Never run raw `cargo`, `curl`, `pkill`. Use `brokkr`.

## Commands

Use `brokkr` (not `cargo`) for check/test.

- `brokkr check` - gremlins + clippy + all tests. Output is never capped: every diagnostic prints every time, and errors in files with unstaged changes are listed first.
- `brokkr test <NAME>` - release-mode focused single-test runner. `<NAME>` is a case-sensitive substring filter. Streams the test's own stdout/stderr live.
  - `-N, --repeat <N>` - run the test N times (flaky-test hunting).
  - `--raw` - bypass output filtering.
  - `--debug` - build/run in dev profile (faster compile, when release-LTO time dominates).

Single-crate workspace, so `-p` is unnecessary.

## Document folders

The standing layout, across every project. Three live folders plus one retired,
split by durability first, subject second.

| Folder | Contents | Rule |
|---|---|---|
| `reference/` | Durable in-repo reference for anyone working on or with the code - how the thing is built and why: `architecture.md`, `technical-implementation-spec.md`, `performance.md` (the durable record of measured numbers over time), invariants, protocol contracts | Citable from source as a source of truth. What it says must be true. |
| `docs/` | Durable in-repo documentation of how the thing is used - guides, CLI reference, the consumer-facing API surface. Sometimes exposed as a hand-edited VitePress gh-pages site | Same must-be-true rule. |
| `notes/` | Transient - work items (`todo.md`), future plans, hypotheticals, bug reports, research, analysis. Things that will die | No truth guarantee. Nothing durable cites it. |
| `plans/` | Retired | Plan documents are transient: they go in `notes/`. |

`reference/` and `docs/` are both durable and both binding. The difference is
subject, not audience: `reference/` covers how the thing is built and why - what
you need in order to change it safely - while `docs/` covers how it is used. A
developer or library consumer reads both. Where a project publishes a site,
`docs/` is what gets published; the folder means the same thing either way.
`notes/` is neither durable nor binding, which is the whole point of keeping it
separate: a document that may be wrong must not sit where a document that must
be right is expected.

The dependency direction is therefore one-way. `notes/` may cite `docs/` and
`reference/`; nothing durable may cite `notes/` - not a code comment, not
`docs/`, not `reference/`. A code comment must carry its full context, because
it outlives the note.

**Root-level convention files are exempt.** `AGENTS.md`, `CLAUDE.md`,
`README.md`, `LICENSE`, `CHANGELOG.md` and their kin are found by tooling and by
convention at the repository root, and stay there. These folders govern
documents we chose where to put, not files whose location is dictated.

In `notes/`, `docs/` and `reference/` alike, avoid citing source line numbers -
they drift fast.
