# AGENTS.md

## The masters

The workflow documents are procedures in packages; the bundled base package is
`procedures/core/`. Its `package.toml` names each procedure's command, master
and help summary, declares the slots projects may fill, and points the hunt at
its mode directory. Each master is a template: the tool expands the
`{{SHARED_*}}` snippets held in the package's `shared.md`, splices in the
`{{PROJECT_*}}` slot values of the project's overlay over the slot defaults,
substitutes the remaining tokens, and prints the resolved document. The
masters are the product; `src/` is only the machinery that resolves them. The
package format, layering and every validation are in
`reference/packages.md`.

The masters, `shared.md` and the mode files are minijinja templates, so a
conditional (`{% if PROJECT_FOO %}`) can tie text to a slot; overlay values
are data, never parsed. The resolver splices snippets and mode sections into
the master at their exact `{{NAME}}` sites, places slot values the same way,
and renders the result.

| Master | Verb | What it is |
|---|---|---|
| `procedures/core/resolve-waves.md` | `orchestrate resolve waves` | The workhorse. Triages an item list with the user into new features, items too deep for a wave, wave items and items not worth doing; tags each wave item easy, medium or complex on its face and assigns it to one of two fixer tiers by complexity, not size; then works them in waves: parallel fixers over disjoint footprints, a reconciliation where they collide, one review, one green pass, one commit per wave. |
| `procedures/core/resolve-spec.md` | `orchestrate resolve spec` | One deep item at a time, spec first. A scout inventories the item's context, then a fixed sequence of steps per item, verbatim prompts, orchestrator owns every commit. |
| `procedures/core/resolve-spar.md` | `orchestrate resolve spar` | One deep item at a time, sparred. A scout inventories the item's context (bz, standing procedure and decisions, the history, implementations and tests behind the footprint), then a fresh implementer works under `orchestrate spar`, with its own codex partner as the gate on every decision, and lands the item itself: sources, bz, gate and commit. No reviewer; a green agent only where a landed commit's report hedges on the gate. An item too large for one implementer runs as a chain of them over a shared design document. Every few items an accountant checks that each scout lateral ended somewhere, filing the ones nobody did. |
| `procedures/core/resolve-swarm.md` | `orchestrate resolve swarm` | The spar loop with several items in flight at once. A layer, not a procedure of its own: it sends the orchestrator to `orchestrate resolve spar` and states only what sharing the tree changes, winning where the two disagree. Items run at once only over disjoint footprints, up to a number of agents the user sets; every brief lists what the other agents own; agents commit by path and stop uncommitted when the gate is red only in others' files; the orchestrator runs one full gate when the tree settles, commits the waiting items, and lands shared-file hunks last. |
| `procedures/core/hunt.md` | `orchestrate hunt MODE` | The reconnaissance phase that produces the documents `resolve` consumes. Findings only, never fixes. `defect` asks what is wrong, `design` asks what is in the wrong shape or the wrong place, `hygiene` asks what has more than one owner or rests on an assumption about its host, `verification` asks what makes the tests and checks misleading, entangled or needlessly expensive, `performance` asks where the hot path spends its time and what redesign would stop it. |
| `procedures/core/spar.md` | `orchestrate spar` | Solo work on hard items with a codex session as the consensus gate on every substantive decision. |

`hunt` feeds `resolve waves`, whose triage sets the deepest items aside for
`resolve spec` or `resolve spar`. Every `resolve` loop works an item list the
user names explicitly, from any mix of sources - hunt documents, bz, a todo
file, pasted notes - and closes each item at the source it came from.
`resolve spar` hands each item to an implementer working under `spar`, which is
otherwise run directly on hand-picked items. The `resolve` and `hunt` modes are
required: each `resolve` mode is a whole procedure and each `hunt` mode a
different question, so defaulting would hand the caller the wrong workflow to
run a session under. `orchestrate --help` is generated from the procedures'
summaries, so a new procedure appears there by being declared.

The builtins emit no procedure. `orchestrate transcripts
SESSION... [--item ID]... [--grep PATTERN [--tree]] [--show] [--json]`
(`src/transcripts.rs`) lists the subagents Claude Code sessions launched, read
through `hrafnar transcript --agents`, with what each concluded, its model
and finished state from that inventory (null in JSON when unknown), and the
hrafnar runs below them, so `resolve spar`'s accountant can reach the
transcripts behind an item. Where hrafnar launched a session it records which
run started which, and the command walks those records (`hrafnar sessions
--json`) run by run, each run with its recorded brief and outcome; below a
Claude Code session hrafnar did not launch, it walks the runs hrafnar lists as
launched under that session, grouping roots by their recorded caller when
its stream is known and showing the rest at session level.
Item reports show the recorded caller when available.
A session named in a subagent's transcript text is shown with what the records
say of it. `--grep --tree` also searches the sessions those runs ran in, and
`--show` reads one transcript, paged. `--item` selects subagents by launch
description and hrafnar runs by their effective item label, matched exactly,
the runs below a selected one shown as context. Every transcript, of any
harness, is read through `hrafnar transcript` (`src/transcripts/entries.rs`);
the formats are hrafnar's. The inventory can find surviving subagents after
the main transcript is gone.
`orchestrate cost SESSION... [--item ID]... [--json]` (`src/cost.rs`) reports
what a session spent: per transcript stream (the session's own and each
subagent's), recorded responses counted once by message id, token categories
and the gaps over 5 minutes and 1 hour between responses; and, from `hrafnar
sessions --json --claude-session` and each row's `usage_ledger`, the claude
and codex invocations hrafnar recorded under the session, by item and by role
label, each root run grouped under the agent hrafnar recorded as launching
it (the row's `caller`, present only for a launch that gave `--launch-id`,
which is why the procedures' launches pass one). Spend is tokens. Pricing tokens, for any provider, is not ours: we
can't, and won't. The only dollars shown are a cost the provider itself
stated (claude does, codex does not), labelled as stated.
`flush [SECS]` is a wall-clock sleep. `check PACKAGE`
validates a package (tar or directory) as if installed, `install PACKAGE
[--force]` checks and then installs it under the data root, and `list` shows
every loaded package, its layer, path and commands, and the current project's
overlay and the slots it fills (`src/admin.rs`). No procedure may claim a
builtin's name.

Prose that appears in more than one master lives once in
`procedures/core/shared.md`, never duplicated into the masters: each `# name`
section is the snippet `{{SHARED_NAME}}`. Edit it there, and every document
carrying the token gets the change.

The hunt is a mode family: what differs between its modes lives in
`procedures/core/hunt/<mode>.md`, one file per mode, each `# name` section
filling the hunt master's `{{HUNT_NAME}}` (the manifest's `modes` directory and
`mode-prefix`). Adding a file adds the mode; every mode file must fill the same
sections.

What differs between projects lives in overlays. The slots, each with its
default and its doc, are declared in `procedures/core/package.toml`; an
overlay's `values.md` fills them, each `# name` section filling the master's
`{{PROJECT_NAME}}`. Bundled overlays sit at
`procedures/projects/<project>/<name>/` (a `package.toml` of kind `overlay` and
a `values.md`), mirroring the installed layout, so an overlay named for its
project sits at `procedures/projects/<project>/<project>/`. A project with no
overlay, or an overlay without a section, gets the slot's default. A section
with no slot of the base it extends fails at load, and a slot no procedure
uses fails at load. Generic procedure goes in the masters or `shared.md`; only
what is true of one project goes in its overlay.

The mogwai overlay requires scouts and resolve-spar implementers to read the
glossary and north star in full. The natle overlay requires scouts to read
all of `reference/` in full before the rest of the inventory.

The project is `--project NAME` when given (before or after the command), else
the `project` key of the nearest `brokkr.toml` walking up from the working
directory (a file without the key is an error), else the repository name of the
git `origin` remote, else the working directory's own name.

Packages other than the bundled ones are installed under
`$XDG_DATA_HOME/orchestrate/procedures/` (falling back to
`~/.local/share/orchestrate/procedures/`): base packages at `<root>/<name>` or
`<root>/<name>.tar`, overlays at `<root>/projects/<project>/<name>` or `.tar`.
An installed base may add commands or replace a bundled one; an installed
overlay for a project replaces all of that project's bundled overlays.
Everything found there is validated on every run, loudly.

## Mods

`mods/` holds Claude Code mods - plugins of TypeScript function hooks - that
back the masters at the harness level. `reap-subagent-tasks` sends a Claude
subagent back to stop its own background commands when it hands back its report
with any still running, so a late exit cannot wake it after its prompt cache has
lapsed. `orchestrator-watch`, once an orchestrator arms it through its tool,
wakes the main session after 55 minutes without a turn to keep its prompt cache
warm, tells it when a subagent passes 90% of its context window, and drops the
task notifications that only say a subagent is waiting on its own background
work, each of which would otherwise wake it for a turn with nothing to do; one
that arrives while the orchestrator is busy is folded into its next request as
a conversation row, which the mod rewrites to a single line instead.
`stop-polling` refuses any agent's read of a background task's output file,
by Read or by a Bash command naming the path, until that task's completion
notification is in the agent's transcript: an agent that polls instead of
ending its turn re-sends its whole context on every poll and fills it with
waiting lines. It refuses only while `orchestrator-watch` is armed, reading
that mod's flag, so outside an orchestration loop a session can still read a
running command's output to see where it is stuck. Check one with `claude plugin validate mods/<name>`. `brokkr check` lints the mods with oxlint
(`.oxlintrc.json`), format-checks them with oxfmt (`.oxfmtrc.json`), and runs
each tested mod's `*.test.ts` through `claude plugin test`; `brokkr fmt` does not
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
