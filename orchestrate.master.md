# The spec-loop orchestration workflow

The standing procedure for working an item down to a landed commit. A future
orchestrator session reads this document at invocation and runs it identically.
The artifacts carry the intelligence; the prompts are minimal by design - there
is no hidden instruction shaping any stage's output, so every stage is auditable
after the fact.

{{SHARED_PREAMBLE}}

## Project variables

| Token | Meaning | Example |
|---|---|---|
| `{{ITEM_SOURCE}}` | Where work items live and are addressed | `TODO.md`, `item N in docs/todo.md` |
| `{{SPEC_EXTRA_READS}}` | Extra docs the step-1 spec author must read | `reference/testing.md`, `investigations/INV###` (may be empty) |
| `{{EXTRA_GATES}}` | Any project-specific step-7 gates | `brokkr service-test <s>` / `sync-bench`; `pnpm run lint:regression`; TV-parity (may be empty) |
| `{{USER_ONLY_EX}}` | Examples of a blocker only the user can produce | "TV fieldwork", "a credential, a partner test file, a ruling" |

{{SHARED_GATE_NOTE}}

## Roles

| Role | Step | Writes |
|---|---|---|
| Orchestrator | all | The commits and bz tickets, and nothing else |
| Ticket scout | 0 | A Claude scout, its own report file; otherwise nothing |
| Spec author | 1 | The spec document |
| Critics, two of them | 2 | A Claude critic, its own report file; otherwise nothing |
| Consolidator | 3 | The spec document |
| Implementer | 4 | The tree |
| Reviewer-fixer | 5 | The tree |
| Doc reconciler | 6 | Documents |

- **Orchestrator: You, the main session.** Owns the budget ledger, the
  spec documents, the git history, and all validation. Never delegates the
  commit.
- **Critics.** The deepest reasoning in the loop is spent here, where an error
  is cheapest to catch: critiquing the spec document, before any code exists.
  There are two because they must not share priors. A critic on the author's
  own model catches author-shaped gaps; a critic on a different model catches
  what both would miss. Neither substitutes for the other, so the two are never
  the same model. A critic is read-only but for a Claude critic's own report
  file - a spec critic that can edit the tree is a bug.
- **Implementer.** Its model is not a cost compromise - it is the
  falsifiability test of `reference/technical-implementation-spec.md` itself.
  The contract promises "two implementers working from it independently produce
  the same artifact" and "no step is left to discover during implementation." If
  the spec is real, a modest implementer just lays bricks. Needing a brilliant
  implementer means the spec failed, not the implementer.

### The roster

{{SHARED_ROSTER}}

Settle it once the goal is confirmed (see Input). Every critic's profile, where
it runs through `review`, is read-only; every other role's is workspace-write.

### Launching through `review`

{{SHARED_REVIEW}}

{{SHARED_LAUNCH}}

    echo '<prompt>' | review -p <profile> --provider <provider>

The prompt is one line, no linebreaks, plain ascii, no escapes or quoting tricks,
single-quoted after `echo`; substitute X, Y and R with plain paths. It is the whole
instruction: nothing is prepended, which is what this workflow requires - no
hidden instruction shapes any stage's output.

The profile is the tier - model, reasoning effort, sandbox. The critics are
read-only and the implementer is workspace-write BY DESIGN: staffing a hard
landing at a stronger implementer means the user naming a stronger
workspace-write profile - adding one if none is listed, which is the user's edit
to their `review` config - never pointing the implementer at a read-only
profile, which cannot edit a file.

A codex sandbox is network-isolated: no outbound connections, no git fetch, no
cargo download. The load-bearing consequence bites a codex implementer - it
cannot add a crate that is not already present in `Cargo.lock` and the local
cargo registry cache, cannot fetch it offline, so the build fails. The same
applies to any other network operation (remote fetch, git push, external API
call). If a spec brick requires a brand-new external dependency, the orchestrator
adds it itself, in the main session, BEFORE the step-4 run.

`review` keeps the raw stream inside its own process and prints its output at
exit, ending with the final agent message in full; `review --help` says what
each field means. A run's artifacts (transcript, digest, response) are
retrievable afterward with `review sessions <ID>`, and a suspicious or dead run
also lands a forensic bundle listed by `review incidents`. There is nothing to
peek at and nothing to flood context mid-run: a run is opaque until it exits,
and its exit IS the signal.

### The implementer runs unattended

Every step-4 run is non-interactive, whoever fills the role. Consequences the
orchestrator must hold:

- A question asked mid-run is answered by nobody. Every ambiguity in Y is
  resolved by the implementer alone, from the spec. An underspecified spec does
  not draw a clarifying question; it draws hours of confidently building the
  wrong thing. This is why steps 2-3 exist.
- A run ends when the agent ends its turn, and that is not the same as the goal
  being met. It may stop early - a status report, a question, a premature
  wrap-up. Step 4 therefore re-fires until the implementation is whole.
- Long is normal, hours are normal, "still going" is the expected state and
  never by itself evidence of a problem. The orchestrator NEVER kills a run -
  not for slowness, not for apparent thrash, not for budget. (Orchestrators
  reliably talk themselves into "this one is clearly stuck"; that judgment is not
  available to you.) A run six hours in is indistinguishable from one about to
  finish, so never judge a stall by elapsed time.

We never continue an implementer whose goal is unmet. Its replacement is a FRESH
run pointed at what remains - never `review message` to that session, never a
message to a running or finished Agent. The one continuation that does happen is
`review`'s own crash recovery: a codex run that dies WITHOUT ever producing a
final answer is auto-resumed once, immediately, while the cache is still warm - a
crash recovery, not a goal-unmet continuation. Past that, fresh-from-spec is the
methodology: the spec is the only communication channel, so a second implementer
reads it exactly as the first did. A continued session has the first
implementer's dead ends in context, which is precisely the state the method
excludes.

## Optional modifiers

Deltas from the base procedure, each off by default. The orchestrator asks the
user which apply before step 0 of the first item (see Input), never assumes one,
and never switches one on or off mid-session unless the user says so. The base
procedure is otherwise unchanged, and where a modifier in force contradicts it,
the modifier wins.

Each modifier adds a role to the roster, and the user names its model when
settling the roster, like every other role's.

1. **A fallback implementer takes over a failed step 4.** If a step-4 run fails,
   the next run is the fallback implementer named in the roster. A failure means the `review` command literally reports
   an error - for example a codex run tripping its provider's security checks
   by mistaking the project for malware. An implementer that stops short of the
   full spec has not failed: re-fire the approved roster as step 4 already
   says.
2. **An adjudicator rules, never the user.** When the loop hits a fork it cannot
   resolve mechanically - step 4 failing even at the fallback implementer, a
   step-5 failure, an ambiguous keep or revert - the adjudicator named in the
   roster rules on it. The
   orchestrator frames the fork as an enumerated choice, options 1 to N it has
   already weighed, and every such prompt MUST also hand the adjudicator an
   explicit option N+1: free rein to proceed however it sees fit. That option is
   not a formality. It authorizes the adjudicator to combine the enumerated
   options, pick something none of them named, or fix a critical failure point
   itself and hand back with an instruction to restart the loop at a named
   step. The enumerated options are the orchestrator's best framing, never a
   closed ballot. The prompt also gives the adjudicator explicit permission to
   run any command, make any edit, and commit as it sees fit.
3. **The spec author spars the design.** The step-1 prompt is replaced by:

   > Read X, the bz ticket report at T, and
   > reference/technical-implementation-spec.md{{SPEC_EXTRA_READS}}. Let the
   > tickets inform the design if appropriate. If they give you reason to doubt
   > X should be built as described, write no spec and report why. Otherwise,
   > work in two stages. First, decide the design. X can be built in more than
   > one shape, so lay out the candidate shapes, then run orchestrate spar and
   > argue them with review -p P --provider codex until one shape is chosen.
   > The spar is for choosing the design, and it ends when the design is
   > chosen. Second, write the spec. This stage is mechanical and needs no
   > partner: write a new implementation spec document recording the chosen
   > design, the shapes rejected and why, and the ordered bricks that move the
   > codebase to it. Do not commit. Do not launch any sub-agents other than
   > your sparring partner.

   P is the sparring partner's profile, from the roster. The two stages are
   the point of the modifier. The design is the part of step 1 with more than
   one right answer - which shape of code meets X - and that is what gets
   argued. The spec is then a transcription of the chosen shape into ordered
   bricks, and there is nothing in it to spar. The narrowed sub-agent guard is
   the one departure from the guard every other prompt carries.
4. **A second review-and-fix round.** Once step 5's report defers nothing,
   step 5 runs again with the same prompt and the same deferral triage, filled
   by the second reviewer-fixer named in the roster - the same model as the
   first or another. Step 6 waits for it.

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

A goal, owned by the user. Before launching anything - before step 0 of the first
item - state the goal back to the user in one or two sentences and get explicit
confirmation that this is the goal. Do not infer it: the user hands over TODO
files, design docs, and specs as supporting context, and none of them is the goal
by default - a document the user called "the end goal" is; a file given "because
it has relevant information in it" is not. Misalignment here is the most expensive
mistake available to the orchestrator: every step after it builds the wrong thing
with full discipline.

With the goal confirmed, settle the roster (see Roles), still before step 0. In
the same exchange, ask the user which of the optional modifiers apply (see
Optional modifiers), naming each one. None is in force until the user says so.

From the confirmed goal the orchestrator derives the work items - what the goal
still lacks - processed serially, one commit each, tree green at every boundary
between them. The loop ends when the goal is met; report it met and stop
deriving. Adjacent work the goal does not require is never started uninvited.

Nothing defers within the item. An item either lands with its gates met, or fails
a gate and is reverted - there is no third state where work parks half-done for
later. Every finding about the item's own work is fixed: a step-5 report that
leaves one unfixed draws a fresh reviewer-fixer on exactly those findings (see
step 5). Every stale document is reconciled (step 6). A lateral finding, one
unrelated to the item, is the opposite: it is not worked inside the item and does
not become an item in the loop on its own account. The orchestrator files it in
bz with its evidence (file:line and the trigger), and filing is the whole of its
handling. An orchestrator that thinks a lateral finding should be worked anyway
takes that to the adjudicator if modifier 2 is in force, otherwise to the user.
The single exception to
"nothing parks": an artifact produced by AIMING error - a step 1 launched against
the wrong item - is parked in the tree with a pointer at its `{{ITEM_SOURCE}}`
entry rather than thrown away; that item later resumes from step 2. Produced work
is never discarded.

## Per item

Run the steps in order (step 3 closes with a spec-commit, 3b). Never skip a
step, never reorder, never merge two steps into one launch. Use the prompts below
verbatim - substitute X, Y and R, change nothing else, add nothing. Do not enrich a
prompt with context from the conversation, `{{ITEM_SOURCE}}`, or a previous
step's output; the documents carry all context by design. One step's artifact
must exist and be complete before the next step launches. If a step fails, rerun
that step - do not improvise a recovery that bypasses it.

One item is one spec, one loop and one commit. A spec that divides its work into
phases or several "Landing N" sections is still one item: one step-4
implementation (re-fired until whole), one step-5 review, one step-7 commit. The
orchestrator never splits an item mid-loop into several commits or several items.

Each file-touching prompt below carries `Do not commit.` That guard is
load-bearing, not boilerplate: the orchestrator owns every commit - the step-3b
spec commit and the step-7 landing, and no other - so an agent that commits its
own work lands it before review-and-fix (step 5) has run and outside the
orchestrator's git control. The failure mode is model-shaped - a codex agent does
not commit unless asked, but a Claude agent will commit, push, and touch git at
the first opportunity - and every step may be run by any model, so every
file-touching prompt carries the guard to stay model-agnostic. Keep it
verbatim. If an agent commits anyway it has skipped steps 5 through 7: soft-reset
the tree back to uncommitted with a mixed `git reset HEAD~1` before the loop
resumes, then continue from step 5.

Every prompt below also ends with `Do not launch any sub-agents.` This guard is
load-bearing too: a step's work is exactly the agents the orchestrator launched
for it. A Claude agent that spawns its own sub-agents puts another agent in
flight, which the orchestrator neither launched nor tracks - its work lands in
the tree outside the step that was supposed to produce it. The guard is there
for Claude agents, and since any step may be filled by one, every prompt carries
it; a model with no sub-agents to launch harmlessly ignores it.

{{SHARED_INSTRUCTION_FILES}}
For the spec loop that means `reference/technical-implementation-spec.md` and
its kin, which are contracts rather than harness config and are not loaded for
free.

### 0. Scout

Launch the ticket scout, background:

> Search bz for open and closed tickets related to X, other than X itself, and
> write what you find,
> with each ticket's number and why it relates, to T. Do not edit any other file
> or any bz tickets. When T is written, reply with nothing but: Report written
> to T. Do not launch any sub-agents.

where X is a reference to where the item lives, not the item's text - e.g. "item
N in `{{ITEM_SOURCE}}`", in whatever form the document named at invocation makes
addressable. The agent reads the item at the source. Nothing more. T is the
scout's report file, beside where the spec will go. A Claude scout writes T
itself (see A Claude agent writes its own report to disk); for any other scout,
drop the reply line from the prompt and the orchestrator writes its report
verbatim to T.

### 1. Spec

Once T is on disk and whole, launch the spec author, background:

> Read X, the bz ticket report at T, and
> reference/technical-implementation-spec.md{{SPEC_EXTRA_READS}}. Let the
> tickets inform the design if appropriate. If they give you reason to doubt X
> should be built as described, write no spec and report why. Otherwise write a
> new implementation spec document. Do not commit. Do not launch any sub-agents.

An author that writes no spec has raised a fork: the orchestrator takes its
reasoning to the adjudicator if modifier 2 is in force, otherwise to the user
(see Escalation), and reruns step 1 once the ruling is in. The orchestrator
reads T whenever it sees fit; T stays untracked until step 8, which acts on it
and then deletes it.

### 2. Critique - two reviewers, both, every time

Launch both critics simultaneously, both background. A Claude critic gets:

> Please critically review Y and write your findings to R. Do not edit any other
> file. When R is written, reply with nothing but: Report written to R. Do not
> launch any sub-agents.

and writes R itself (see A Claude agent writes its own report to disk). Any
other critic gets:

> Please critically review Y and report back your findings. Do not launch any
> sub-agents.

and the orchestrator writes its report verbatim to R. Y is the spec document
from step 1; R is that critic's report file, R1 or R2, beside Y. The two critics
are on different models, per the roster (see Roles): neither substitutes for the
other.

### 3. Consolidate

Hard barrier: wait until **both** reviews are in, and R1 and R2 are both on disk
and whole. A Claude critic's file that is missing or truncated means a fresh
critic, never a repair. Then the orchestrator launches the consolidator,
background:

> Read Y, and the two review reports at R1 and R2. Validate each finding,
> consolidate the two reports, and fold every valid finding regardless of
> severity into Y. Note the findings you rejected and why. Do not commit. Do not
> launch any sub-agents.

The orchestrator does not do this itself: validating findings means reading code,
and code readings must not accumulate in the orchestrator's context - it has to
survive the whole loop. The orchestrator deletes R1 and R2 once the consolidated
Y is in.

The consolidated Y must be whole. If the consolidator's report or Y itself says
any part is incomplete, leaves a decision open, or defers a choice to the user,
step 3 has failed: rerun it with a fresh consolidator, and never commit that Y at
3b. A deferred choice is not an escalation. The project's rules and documents
almost always settle it, and settling it is the consolidator's job. Only a choice
that nothing in the project decides is a user-only blocker (see Escalation).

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
documents, delete the spec, commit, or perform any other step-6 to step-8 action -
those are orchestrator-owned. 3b makes an implementer that ignores this
recoverable; it does not license the instruction.

### 4. Implement

Launch the implementer, background:

> Please implement Y from beginning to end. If you hit a gate, please try
> honestly to overcome it. Do not commit. Do not launch any sub-agents.

When the run ends, do not take "done" on faith. Where `review` printed a digest,
read it: if `captured: false` or `exit` is nonzero, the run ended without a final
report (crashed, killed, or stopped mid-turn). Whatever filled the role, if the
report says the goal is unmet (a gate honestly reported unpassed, bricks left
unbuilt, victory wrongly declared), or reads as a status update rather than a
finish, it is likewise not done. In any of these cases launch a FRESH
implementer run whose prompt names what remains - never a continuation (see The
implementer runs unattended). Repeat until the implementation is whole, then go
to step 5.

### 5. Review and fix

Launch the reviewer-fixer, background:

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
  throw away the step-4 implementer test result.
- All severities are fixed, not just reported. There is no human between step 5
  and the commit, so an unfixed nit is not deferred to review - it is landed
  debt. Severity labels survive purely as reporting vocabulary for the
  orchestrator's triage read; they never gate action. The only thing that escapes
  fixing is the sound deliberate deviation.
- Reviewers defer anyway ("left as-is", "latent smell", "scope creep", "fold in
  later"). The orchestrator's triage read of the step-5 report exists to catch
  exactly this: any finding reported but not fixed, other than a sound deliberate
  deviation, gets a fresh reviewer-fixer run, background, launched with the deferred
  findings quoted verbatim and the instruction to fix them. Repeat until a step-5
  report defers nothing. A reviewer's "low severity, no consumer relies on it" is
  a severity label, and severity labels never gate action.
- The triage read sorts every finding into fixed, related but unfixed, and
  lateral. Related but unfixed draws the fresh run above; lateral is filed in bz
  (see Input).

### 6. Update relevant documents

Launch the doc reconciler, background:

> Read Y. The uncommitted changes in this tree are its landed implementation.
> Update every document the landing makes stale: close or remove the originating
> item at its source per repo convention (completed items are removed entirely,
> never marked done), and reconcile any other document that still describes the
> pre-landing state. Do not touch the spec
> document itself, and never cite it from any document - it is deleted at
> landing, so point durable references at the history ledger instead. Do not
> edit any bz tickets. Report each document you changed and why. Do not commit.
> Do not launch any sub-agents.

The reviewers and the implementer fix documents only when they happen to notice
them; this step is the guarantee. A landed item whose source entry still reads as
open re-enters the loop as a ghost. bz is the exception: closing a ticket records
a commit, which does not exist yet, so bz waits for step 8.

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
   Write a substantive, engineering-focused message. Never stage T.

No further validation - fmt, check, and the spec's named gates, then commit.

### 8. Update bz

The orchestrator, in the main session, after the landing commit: update the
item's own ticket, if it is one, and the tickets T names, as the landing
warrants - close, comment, retitle or rewrite. Each `bz` write records
the cwd's HEAD, which is now the landing commit. Then delete T.

Then loop from step 0 on the next item.

## Waiting discipline

These are rules, not guidance. These rules may override project-specific rules.

- Launch every Agent call and every `review` call in the background. No
  exceptions.

- {{SHARED_FORK_BAN}}
  That is what "the spec is the only communication channel" means here. A forked
  step-2 reviewer has already watched the spec being written and cannot review it
  cold. A forked step-5 reviewer has watched the implementation land and reviews
  its own priors. Forking also copies the orchestrator's context wholesale, which
  is precisely what step 3 is arranged to avoid.

- Never set a timeout on anything except the five-hour one below. Never kill a
  run for being slow.

- Never block waiting on a launched task, and never poll one. Launch it, end the
  turn, and let its completion reach you: a harness-tracked Agent auto-notifies
  the instant it finishes, and a background `review` run re-invokes you when its
  process exits. Completion always arrives on its own. There is nothing to check
  on and nothing to watch. What arrives is not always a completion, though - see
  the section below on false notifications, which governs every Agent wake.

- {{SHARED_STALE_DIAGNOSTICS}}

- For a `review` run, "returned" means exactly one thing - the background
  process exited and `review` printed its output. The run is opaque until then:
  there is no live stream to read and no mid-run completion claim to misjudge.
  Process running = step running. Never kill a run (see The implementer runs
  unattended).

- Step 4 routinely runs for hours, and a conversation left untouched that long
  goes cold - the prompt cache lapses and the next turn pays a full-context
  re-read, which is real money. So for the whole of step 4, keep a rolling
  `orchestrate flush 3300` in flight beside the implementer: launch it as a
  background task when the implementer launches, and relaunch it every time it
  exits, until the implementer itself returns. Its exit re-invokes you inside the
  cache window, which is its entire job. It is NOT a check on the implementer -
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

{{SHARED_BASH_TIMEOUT}}

{{SHARED_REPORT_FILE}}

{{SHARED_FALSE_COMPLETION}}

Exposure follows the roster: every step a harness subagent fills is exposed, and
no step a `review` run fills is. It binds hardest at 4, 5 and 6, where the agent is
editing the tree the orchestrator is about to gate, and at 3, where a false wake
invites the orchestrator to read a spec still being consolidated.

## Codex gotchas

This applies whenever codex fills a role. While the Claude harness allows a
Claude agent to run a command and then simply wait for it to complete, Codex
behaves differently in its harness.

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

`review` prints its output at exit, ending with the final agent message in full;
for the providers that print a digest, `review --help` explains its fields,
`usage` among them. A run's artifacts are
retrievable afterward with `review sessions <ID>`, and dead or suspicious runs
also land a forensic bundle listed by `review incidents`. Read the final message
in full when a run ends - never a truncated excerpt. The
closing report is where deferred work, honest gate failures, and wrongly-declared
victories surface; a capped read is how they get missed. Each `review` call's
`usage` folds into the per-item cost ledger alongside the Agent calls, so each
landed item gets a true cost figure - `review` does not itself sum tokens across calls, so
take the figure from the run's own report.

{{SHARED_CONSTRAINTS}}
