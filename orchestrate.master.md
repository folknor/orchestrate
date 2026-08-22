# The spec-loop orchestration workflow

The standing procedure for working an item down to a landed commit. A future
orchestrator session reads this document at invocation and runs it identically.
The artifacts carry the intelligence; the prompts are minimal by design - there
is no hidden instruction shaping any stage's output, so every stage is auditable
after the fact.

The procedure is project-agnostic. Every concrete command, path, or convention
it names - the item source, the formatter, the green-tree gate - is a project
variable, substituted per repository. The workflow itself does not change
between projects; only these values do.

## Project variables

| Token | Meaning | Example |
|---|---|---|
| `{{ITEM_SOURCE}}` | Where work items live and are addressed | `TODO.md`, `item N in docs/todo.md` |
| `{{SPEC_EXTRA_READS}}` | Extra docs the step-1 spec author must read | `reference/testing.md`, `investigations/INV###` (may be empty) |
| `{{EXTRA_GATES}}` | Any project-specific step-7 gates | `brokkr service-test <s>` / `sync-bench`; `pnpm run lint:regression`; TV-parity (may be empty) |
| `{{HOST_BLOCK}}` | The `.review.toml` host block that must define the profiles | `[plantasjen.codex.*]` |
| `{{USER_ONLY_EX}}` | Examples of a blocker only the user can produce | "TV fieldwork", "a credential, a partner test file, a ruling" |

The tokens above are hardcoded per project. The six tokens below are instead
**autodetected** from the nearest `.review.toml`: the current host's `codex`
profiles are read, the `read-only` one supplies the critique tier and the
`workspace-write` one the implement tier (identified by sandbox, not by name,
since names drift `deep`/`build` vs `read`/`write`).

| Token | Meaning | Example |
|---|---|---|
| `{{CRITIQUE_PROFILE}}` | Profile name of the read-only critique tier | `deep` |
| `{{CRITIQUE_MODEL}}` | Its model | `gpt-5.6-sol` |
| `{{CRITIQUE_EFFORT}}` | Its reasoning effort | `xhigh` |
| `{{IMPLEMENT_PROFILE}}` | Profile name of the workspace-write implement tier | `build` |
| `{{IMPLEMENT_MODEL}}` | Its model | `gpt-5.6-terra` |
| `{{IMPLEMENT_EFFORT}}` | Its reasoning effort | `medium` |

The project's **formatter** and **green-tree gate** are named in prose, not as
tokens - the orchestrator runs whatever the project uses (e.g. `brokkr fmt` /
`brokkr check`, or `pnpm run check` / `pnpm test`).

## Roles

- **Orchestrator: You, the main session.** Owns the budget ledger, the
  spec documents, the git history, and all validation. Never delegates the
  commit.
- **Claude agents (Agent tool)** author and repair: they write the spec,
  co-review it, and review-and-fix the implementation.
- **Codex {{CRITIQUE_EFFORT}}** (`review bare --profile {{CRITIQUE_PROFILE}}`) is the deepest reasoner in the
  system. That depth is spent where an error is cheapest to catch: critiquing the
  spec document, before any code exists. The `{{CRITIQUE_PROFILE}}` profile is read-only
  sandboxed - a spec critic that can edit the tree is a bug.
- **Codex {{IMPLEMENT_EFFORT}}** (`review goal --profile {{IMPLEMENT_PROFILE}}`) implements. This is not a cost
  compromise - it is the falsifiability test of
  `reference/technical-implementation-spec.md` itself. The contract promises "two
  implementers working from it independently produce the same artifact" and "no
  step is left to discover during implementation." If the spec is real, a
  {{IMPLEMENT_EFFORT}}-effort implementer just lays bricks. Needing a brilliant implementer
  means the spec failed, not the implementer.

### Codex invocation

The `review` tool fans a prompt out to a fresh codex session, one archetype and
profile per role; the config is `.review.toml` at the repo root. Launch in the
background, one Bash call - the prompt piped in on stdin, `echo ... | review`
being the one sanctioned exception to the repo's no-pipes rule - nothing before
or after it:

- Critique: `echo '<prompt>' | review bare --profile {{CRITIQUE_PROFILE}}` ({{CRITIQUE_MODEL}} at {{CRITIQUE_EFFORT}},
  read-only sandbox; `bare` prepends no priming, so the prompt is the whole
  instruction).
- Implement: `echo '<prompt>' | review goal --profile {{IMPLEMENT_PROFILE}}` ({{IMPLEMENT_MODEL}} at
  {{IMPLEMENT_EFFORT}}, workspace-write sandbox; the `goal` archetype prepends the `/goal`
  prefix).

The prompt is one line, no linebreaks, plain ascii, no escapes or quoting tricks,
single-quoted after `echo`; substitute X and Y with plain paths.

**Two axes, deliberately orthogonal, and both halves are required.** The
ARCHETYPE is the role's priming prompt: `bare` primes nothing at all (which is
what this workflow requires - no hidden instruction shapes any stage's output, so
a persona archetype would break the premise), `goal` primes exactly `/goal ` and
nothing else. The PROFILE is the tier - model, reasoning effort, sandbox - and
both are named for what they are, not the job, since any archetype takes any
profile. `review goal` without `--profile {{IMPLEMENT_PROFILE}}` runs the default model with no
workspace-write sandbox and cannot edit a file. Profiles resolve per host from
`[<host>.<provider>.<profile>]`, so one not defined for the host running the loop
silently supplies nothing; confirm `.review.toml` carries `{{HOST_BLOCK}}` for
this host before relying on it. `--dry-run` prints the assembled prompt without
sending - the cheap way to confirm both halves resolved. The default provider is
codex (`[_defaults].providers`), so no `--provider` flag is needed; the loop
depends on that resolving to exactly codex, because step 2's second reviewer must
be one codex session, not a fan-out.

`.review.toml` also defines persona archetypes for ad-hoc review (`bugs`,
`security`, and project-specific others). They prime a persona and have no place
in this loop. The tiers are read-only-critique and workspace-write-implement BY
DESIGN: staffing a hard landing at a stronger implementer means ADDING a
workspace-write profile at a higher effort to `.review.toml` - an
orchestrator-owned config edit - never pointing `goal` at `{{CRITIQUE_PROFILE}}`.

The sandbox is network-isolated: no outbound connections, no git fetch, no cargo
download. The load-bearing consequence bites the implement run - codex cannot add
a crate that is not already present in `Cargo.lock` and the local cargo registry
cache, cannot fetch it offline, so the build fails. The same applies to any other
network operation (remote fetch, git push, external API call). If a spec brick
requires a brand-new external dependency, the orchestrator must add it - via a
Claude side-step (Sonnet in the main session) - BEFORE the step-4 codex implement
run.

`review` keeps the raw stream inside its own process and prints a clean digest at
exit: a provider header, the `session` id, the process `exit` code, `captured`
(whether the final agent message was retrieved - `true` means it survived even a
mid-run codex error, `false` means the run ended without one), the `turns` count,
the token `usage` broken into input / cached / output / reasoning, and then the
final agent message in full. The full digest for a run (transcript, token usage,
response) is retrievable afterward with `review sessions <ID>`, and a suspicious
or dead run also lands a forensic bundle listed by `review incidents`. There is
nothing to peek at and nothing to flood context mid-run: a run is opaque until it
exits, and its exit IS the signal.

We never resume a codex thread whose goal is unmet. A run that ends with its goal
unmet - a gate honestly reported unpassed, bricks left unbuilt, victory wrongly
declared - is replaced by a FRESH `review goal --profile {{IMPLEMENT_PROFILE}}` run pointed at
what remains, never a `--session` resume of that thread. The one resume that does
happen is `review`'s own crash recovery: a codex run that dies WITHOUT ever
producing a final answer is auto-resumed once, immediately, while the cache is
still warm - a crash recovery, not a goal-unmet continuation. Past that single
resume, fresh-from-spec is the methodology: the spec is the only communication
channel, so a second implementer reads it exactly as the first did. A resumed
session has the first implementer's dead ends in context, which is precisely the
state the method excludes.

The `/goal ` prefix (added by the `goal` archetype) is mechanical, not
motivational: whenever the agent yields - a status report, a question, a
premature wrap-up - the harness auto-replies "that is not what the user said,
continue work" and the agent resumes. It structurally cannot hand back control
until it declares the goal achieved. Consequences the orchestrator must hold:

- A question asked mid-run is answered by nobody. Every ambiguity in Y is
  resolved by the implementer alone, from the spec. An underspecified spec does
  not draw a clarifying question; it draws hours of confidently building the
  wrong thing. This is why steps 2-3 exist.
- The run ends when the agent declares the goal done, and not before. Long is
  normal, hours are normal, "still going" is the expected state and never by
  itself evidence of a problem. The orchestrator NEVER kills a run - not for
  slowness, not for apparent thrash, not for budget. (Orchestrators reliably talk
  themselves into "this one is clearly stuck"; that judgment is not available to
  you.) A run six hours in is indistinguishable from one about to finish, so
  never judge a stall by elapsed time.
- A `/goal ` run burns whatever budget it takes, without asking. That is the deal
  made at launch.

## Preparation

Before running the loop, read `.claude/settings.local.json`. In dontAsk mode a
denied command is not a refusal of the action but of its exact spelling: the
allowlist enumerates the accepted forms, and `bash script.sh`, `script.sh`,
`./script.sh`, and `/home/user/project/script.sh` are NOT the same entry to the
harness. So when a command is denied, the first move is to read that file and
match the permitted permutation rather than improvise a new one - the user
sometimes forgets to allowlist the permutation you reached for, and reading the
allowlist up front shows how the commands the loop needs are meant to be invoked.

## Input

A goal, owned by the user. Before launching anything - before step 1 of the first
item - state the goal back to the user in one or two sentences and get explicit
confirmation that this is the goal. Do not infer it: the user hands over TODO
files, design docs, and specs as supporting context, and none of them is the goal
by default - a document the user called "the end goal" is; a file given "because
it has relevant information in it" is not. Misalignment here is the most expensive
mistake available to the orchestrator: every step after it builds the wrong thing
with full discipline.

From the confirmed goal the orchestrator derives the work items - what the goal
still lacks - processed serially, one commit each, tree green at every boundary
between them. The loop ends when the goal is met; report it met and stop
deriving. Adjacent work the goal does not require is never started uninvited.

Nothing defers. An item either lands with its gates met, or fails a gate and is
reverted - there is no third state where work parks half-done for later. Every
review finding is fixed (step 5), every stale document reconciled (step 6). A
defect discovered while landing an item is not chased inside that item: it becomes
an item in `{{ITEM_SOURCE}}` immediately, evidence captured while fresh (file:line
and the trigger, per that source's convention), ordered ahead of any item that
depends on it, and enters the loop as its own item. The single exception to
"nothing parks": an artifact produced by AIMING error - a step 1 launched against
the wrong item - is parked in the tree with a pointer at its `{{ITEM_SOURCE}}`
entry rather than thrown away; that item later resumes from step 2. Produced work
is never discarded.

## Per item

Run the seven steps in order (step 3 closes with a spec-commit, 3b). Never skip a
step, never reorder, never merge two steps into one launch. Use the prompts below
verbatim - substitute X and Y, change nothing else, add nothing. Do not enrich a
prompt with context from the conversation, `{{ITEM_SOURCE}}`, or a previous
step's output; the documents carry all context by design. One step's artifact
must exist and be complete before the next step launches. If a step fails, rerun
that step - do not improvise a recovery that bypasses it.

Each file-touching prompt below carries `Do not commit.` That guard is
load-bearing, not boilerplate: the orchestrator owns every commit - the step-3b
spec commit and the step-7 landing, and no other - so an agent that commits its
own work lands it before review-and-fix (step 5) has run and outside the
orchestrator's git control. The failure mode is model-shaped - a codex agent does
not commit unless asked, but a Claude agent will commit, push, and touch git at
the first opportunity - and step 4 (like 1, 3, 5 and 6) may be run by either, so
every file-touching prompt carries the guard to stay model-agnostic. Keep it
verbatim. If an agent commits anyway it has skipped steps 5 through 7: soft-reset
the tree back to uncommitted with a mixed `git reset HEAD~1` before the loop
resumes, then continue from step 5.

Every prompt to a Claude Agent (any type) also ends with `Do not launch any
sub-agents.` This guard is load-bearing too: the loop runs exactly one Agent at a
time. An Agent that spawns its own sub-agents puts a second Agent in flight,
which the orchestrator neither launched nor tracks - its work lands in the tree
outside the step that was supposed to produce it. Codex prompts omit this guard (codex is a separate process, not a Claude Agent); step
2's prompt is the one Claude-Agent prompt also handed to codex, which harmlessly
ignores it.

**Never tell an agent to read the agent instruction files.** `AGENTS.md`,
`CLAUDE.md`, and their equivalents are harness config, and the agent that is
governed by one already has it loaded. Naming it is at best a wasted paragraph
and at worst destructive: `CLAUDE.md` is Claude-specific, so pointing a codex
implementer at it feeds that agent a set of rules written for a different
harness. Do name a contract document - `reference/technical-implementation-spec.md`
and its kin - when the step rides on it; those are contracts, not harness
config, and are not loaded for free.

### 1. Spec

Launch one Agent(opus), background:

> Read X and reference/technical-implementation-spec.md{{SPEC_EXTRA_READS}} and
> write a new implementation spec document. Do not commit. Do not launch any
> sub-agents.

where X is a reference to where the item lives, not the item's text - e.g. "item
N in `{{ITEM_SOURCE}}`", in whatever form the document named at invocation makes
addressable. The agent reads the item at the source. Nothing more.

### 2. Critique - two reviewers, both, every time

Launch simultaneously, both background:

- Agent(opus)
- codex `{{CRITIQUE_MODEL}}` at `{{CRITIQUE_EFFORT}}` (`review bare --profile {{CRITIQUE_PROFILE}}`)

Both get the same prompt:

> Please critically review Y and report back your findings. Do not launch any
> sub-agents.

where Y is the spec document from step 1. The Opus reviewer shares the author's
priors and catches Claude-shaped gaps; the {{CRITIQUE_EFFORT}} codex reviewer brings deeper
reasoning and foreign priors and catches what both would miss. Neither
substitutes for the other.

### 3. Consolidate

Hard barrier: wait until **both** reviews are in. The orchestrator writes each
report verbatim to a file beside the spec document (R1, R2), then launches one
Agent(opus), background:

> Read Y, and the two review reports at R1 and R2. Validate each finding,
> consolidate the two reports, and fold every valid finding regardless of
> severity into Y. Note the findings you rejected and why. Do not commit. Do not
> launch any sub-agents.

The orchestrator does not do this itself: validating findings means reading code,
and code readings must not accumulate in the orchestrator's context - it has to
survive the whole loop. The orchestrator deletes R1 and R2 once the consolidated
Y is in.

### 3b. Commit the spec

Once the consolidated Y is in and R1/R2 are deleted, the orchestrator commits the
spec document as a standalone commit BEFORE step 4 launches. This is the single
sanctioned markdown-only commit - it overrides the repo's "never commit markdown
alone" rule by explicit user decision - and it exists for exactly one reason: an
untracked spec is unrecoverable if an implementer deletes it, and a step-4 codex
run has done exactly that (following a spec whose own Landing section told it to
delete itself and reconcile docs). A committed spec is a `git restore` away
instead. The spec is git-tracked for the lifetime of the item and removed at
landing.

    <formatter>      # the project's formatter (e.g. brokkr fmt); no-op for a
                     # pure-markdown change, run for consistency
    git add <spec>
    git commit       # subject e.g. "spec: <item> implementation spec"

The commit is spec-only; there is no code to stage yet. Step 7's landing commit
then `git rm`s the spec inside the same commit that lands the code, so the spec's
whole git lifetime is the one item's implementation window. Corollary for spec
authoring (step 1): a spec must NOT instruct the implementer to reconcile
documents, delete the spec, commit, or perform any other step-6/step-7 action -
those are orchestrator-owned. 3b makes an implementer that ignores this
recoverable; it does not license the instruction.

### 4. Implement

Launch `review goal --profile {{IMPLEMENT_PROFILE}}`, background, with the prompt piped on stdin
(the `goal` archetype adds `/goal`):

> Please implement Y from beginning to end. If you hit a gate, please try
> honestly to overcome it. Do not commit.

When the run ends, read the digest - do not take "done" on faith. If `captured:
false` or `exit` is nonzero, the run ended without a final report (crashed,
killed, or yielded out); if `captured: true` but the message says the goal is
unmet (a gate honestly reported unpassed, bricks left unbuilt, victory wrongly
declared), it is likewise not done. In either case launch a FRESH `review goal
--profile {{IMPLEMENT_PROFILE}}` run whose prompt names what remains. Never `--session`. Repeat
until the implementation is whole, then go to step 5.

### 5. Review and fix

Launch one Agent(opus), background:

> Read Y. The uncommitted changes in this tree are an implementation of it.
> Critically review the implementation against the spec and fix what you find -
> bugs, gaps, smells, and nits alike, not just the serious ones. Where the
> implementation deviates from the spec deliberately and the deviation is sound,
> keep it and note it. Report every finding with its severity and the fix you
> applied. Do not commit. Do not launch any sub-agents.

Design notes on this prompt:

- The contract is the spec, not taste. A fix is "the implementation deviates from
  Y," never "I would have designed Y differently." Step 5 does not relitigate the
  design steps 1-3 settled.
- But the spec can be wrong too. The implementer may have hit a real obstacle the
  spec missed and honestly overcome it by deviating. A sound deliberate deviation
  is kept and reported, not reverted to match a broken spec.
- Fix means fix, not rewrite. Surgical repair of findings; wholesale rework would
  throw away the {{IMPLEMENT_EFFORT}}-implementer test result.
- All severities are fixed, not just reported. There is no human between step 5
  and the commit, so an unfixed nit is not deferred to review - it is landed
  debt. Severity labels survive purely as reporting vocabulary for the
  orchestrator's triage read; they never gate action. The only thing that escapes
  fixing is the sound deliberate deviation.
- Reviewers defer anyway ("left as-is", "latent smell", "scope creep", "fold in
  later"). The orchestrator's triage read of the step-5 report exists to catch
  exactly this: any finding reported but not fixed, other than a sound deliberate
  deviation, gets a follow-up Agent(opus, background) launched with the deferred
  findings quoted verbatim and the instruction to fix them. Repeat until a step-5
  report defers nothing. A reviewer's "low severity, no consumer relies on it" is
  a severity label, and severity labels never gate action.

### 6. Update relevant documents

Launch one Agent(sonnet), background:

> Read Y. The uncommitted changes in this tree are its landed implementation.
> Update every document the landing makes stale: close or remove the originating
> item at its source per repo convention (completed items are removed entirely,
> never marked done), and reconcile any other document that still describes the
> pre-landing state. Do not touch the spec
> document itself, and never cite it from any document - it is deleted at
> landing, so point durable references at the history ledger instead. Report each
> document you changed and why. Do not commit. Do not launch any sub-agents.

The reviewers and the implementer fix documents only when they happen to notice
them; this step is the guarantee. A landed item whose source entry still reads as
open re-enters the loop as a ghost.

### 7. Land

The orchestrator, in the main session:

1. Run the project's formatter (e.g. `brokkr fmt`, `pnpm run check`).
2. Run the project's green-tree gate (e.g. `brokkr check`, `pnpm test`).
3. `{{EXTRA_GATES}}` - every harness gate the spec named in its verification
   section, run with the EXACT command the spec gave. A spec that named no such
   gate runs only steps 1-2.
4. `git rm` the spec document (tracked since step 3b; the orchestrator manages
   spec-doc lifecycle; durable findings settle into `{{ITEM_SOURCE}}` and git
   history per repo convention). The removal lands inside the same commit as the
   code.
5. Commit (the code plus the spec removal, one commit). Stage `Cargo.lock` (or
   the project's lockfile) if it changed, even if you did not change it yourself.
   Commit on the main branch; never branch. Write a substantive,
   engineering-focused message. Never push - stop at the commit unless the user
   explicitly asks.

No further validation - fmt, check, and the spec's named gates, then commit.

Then loop from step 1 on the next item.

## Waiting discipline

These are rules, not guidance. These rules may override project-specific rules.

- Launch every Agent call and every codex call in the background. No exceptions.

- Never launch a fork. The harness can start a sub-agent as a fork of the calling
  session, inheriting its entire conversation; no stage of this loop may be
  launched that way, and the plain Agent types are the only ones used here. The
  whole method rests on each agent arriving with exactly what its document gives
  it and nothing else - that is what "the spec is the only communication channel"
  means. A forked step-2 reviewer has already watched the spec being written and
  cannot review it cold. A forked step-5 reviewer has watched the implementation
  land and reviews its own priors. Forking also copies the orchestrator's context
  wholesale, which is precisely what step 3 is arranged to avoid.

- Never set a timeout on anything. Never kill a run for being slow.

- Never block waiting on a launched task, and never poll one. Launch it, end the
  turn, and let its completion reach you: a harness-tracked Agent auto-notifies
  the instant it finishes, and a background codex run re-invokes you when its
  process exits. Completion always arrives on its own. There is nothing to check
  on and nothing to watch.

- "Returned" means exactly one thing - the background process exited (for codex,
  `review` then printed its digest). A codex run is opaque until then: there is
  no live stream to read and no mid-run completion claim to misjudge. Process
  running = step running. Never kill a run (see Codex invocation).

- Step 4 routinely runs for hours, and a conversation left untouched that long
  goes cold - the prompt cache lapses and the next turn pays a full-context
  re-read, which is real money. So for the whole of step 4, keep a rolling
  `orchestrate flush 3300` in flight beside the codex run: launch it as a
  background task when the codex run launches, and relaunch it every time it
  exits, until the codex run itself returns. Its exit re-invokes you inside the
  cache window, which is its entire job. It is NOT a check on the codex run -
  that run notifies you on its own - so a flush exit never licenses a judgment
  about the run's health.

- On every wake, a flush exit included, write something visible in the session -
  one short line is enough ("step 4 still running, 40 min in"). Never wake
  silently: the user reads the session to see the loop is alive, and a silent
  wake is indistinguishable from a dead one.

- The orchestrator runs the loop to the end on its own. How long a step takes is
  not the orchestrator's problem to solve. If you believe something is genuinely
  wrong - stuck, thrashing, anything - you do not act on that belief: write what
  you see in the session, bring the user in, and let the user decide. The longest
  recorded step 4 to date was 2 hours and 40 minutes.

## Codex gotchas

Fair warning: While the Claude harness allows a Claude agent to run a command and
then simply wait for it to complete, Codex behaves differently in its harness.

Codex starts commands and then checks their state and output every 1-2 seconds.

This leads it to sometimes report a "stale" brokkr lock, for example, but this is
always Codex misinterpreting the lock. There is no stale brokkr lock.

There is in fact not a problem at all. This is brokkr working as intended. This
is the brokkr lock working as it should work. The host has many projects being
developed at the same time, and the brokkr lock is system-wide and prevents
churn in a shared CARGO_TARGET_DIR.

brokkr is used in a lot of projects to benchmark, which needs the hosts CPU, RAM,
and other resources exclusively. This is why even `brokkr check` is gated behind
the lock.

## Escalation: A stuck loop

If at any point you find yourself in need of the users adjudication or help to
perform a task or for the users assistance in any way, you must stop all work
and escalate.

Escalating never pauses the loop. The user may not be there to read the report
for hours. You keep reporting and keep advancing whatever can advance. Never
idle waiting for the user to answer an escalation - the loop stops only when the
work is done or the user says stop.

An item can block on something only the user can produce ({{USER_ONLY_EX}}).
That wait begins ONLY at a clean checkpoint: bring the item to a green boundary
first - land what is landable as a committed, gate-passing unit; revert what is
not - so the tree is clean before the loop goes quiet. The user may be back in
eighteen hours; idling a dirty tree across that gap turns the resume into a
full-context cold re-read costing hundreds of thousands of tokens for nothing.

Once clean: surface the exact ask (what to produce, how, what arrives where),
then wait on a rolling `orchestrate flush 3300` - nothing else is in flight to
wake you, so that sleep is what keeps the loop alive and the conversation warm
across the gap. Relaunch it on each exit and resume the moment the dependency
lands. Never sleep longer than 3300 seconds in one go: the cache window is an
hour, and a beat outside it defeats the purpose of beating at all.

Escalation is a report, never an action.

## Telemetry

`review` prints a digest at exit: the provider header, the `session` id, the
process `exit` code, `captured`, the `turns` count, the token `usage` (input /
cached / output / reasoning), and the final agent message in full. The full
digest for a run is retrievable afterward with `review sessions <ID>`, and dead
or suspicious runs also land a forensic bundle listed by `review incidents`. Read
the final message in full when a run ends - never a truncated excerpt. The
closing report is where deferred work, honest gate failures, and wrongly-declared
victories surface; a capped read is how they get missed. Each codex call's `usage`
folds into the per-item cost ledger alongside the Agent calls, so each landed item
gets a true cost figure - `review` does not itself sum tokens across calls, so
take the figure from the run's own report.
