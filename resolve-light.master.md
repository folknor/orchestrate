# The light resolution loop

Work the findings documents down to landed commits, in waves: parallel fixers
over disjoint scopes, a reconciliation where they collide, one review, one green
pass, one commit per wave.

{{SHARED_PREAMBLE}}

## Project variables

| Token | Meaning | Example |
|---|---|---|
| `{{FINDING_DOCS}}` | The documents this loop consumes, which a hunt filed | `notes/consolidations.md`, `notes/structural.md`, `notes/hygiene.md`, `notes/verification.md`, `notes/bugs.md` |

{{SHARED_GATE_NOTE}}

## Roles

| Role | Who | Runs |
|---|---|---|
| Orchestrator | Main session | The formatter, the commits, and the notes |
| Fixer | One fresh agent per scope, background | Nothing, or the full gate when it is the wave's only fixer |
| Reconciler | One fresh agent per wave that needs one, background | Nothing. Reads the fixers' reports, the diff and bz, rules, edits, and updates tickets |
| Reviewer | One fresh agent per wave, background | Nothing. Reads the diff and edits |
| Green agent | One fresh agent per wave, background | The full gate, repeatedly, until green |

{{SHARED_FORK_BAN}}

Every agent in a wave is fresh. None of them is a fork, and the reviewer least of
all: it is reviewing work the orchestrator commissioned, so a reviewer carrying
the orchestrator's conversation is reviewing its own brief.

## The documents come first

{{SHARED_DOCS_FIRST}}

## The wave's size is the user's input

After the documents are read, ask the user to confirm two numbers, and carry the
answers for the session:

- **Findings per fixer.** How many findings each fixer is assigned in a wave.
  More than one is legitimate when the findings share a footprint or a theme;
  the fixer still works each one to its own outcome.
- **Fixers per wave.** How many fixers a wave launches.

Propose numbers from what the documents hold, and let the user set them. A
session may change them later only when the user says so. A wave of one fixer
is still allowed below the confirmed count when a large finding calls for it
(see Selection rules).

## The roster is the user's input, not the orchestrator's choice

{{SHARED_ROSTER}}

Ask once, at the start, after the documents are read, and before the first wave.

Every role in this loop edits the tree, so one run through `review` takes a
workspace-write profile and launches as
`echo '<brief>' | review -p <profile> --provider <provider>`; a read-only profile
is for a reviewer the user wants reporting rather than fixing, which is a
different job from the one step 4 describes. The tree rules every role carries,
however it is launched, are this loop's: disjoint footprints, no formatter, no
test or build run outside the green agent and a single-fixer wave, no commits,
and a failure outside its own files left alone.

{{SHARED_REVIEW}}

The one part that is not a preference: whatever fills a role, it is a fresh agent
and never a fork, per the rule above.

## The wave

Run at least ten waves in a session. A wave is the unit that commits, so a
session's work is a sequence of green commits rather than one long red tree.

### 1. Launch the fixers

Pick findings **with disjoint file footprints**, grouped into scopes at the
confirmed findings-per-fixer count, and launch the confirmed number of fixers,
one per scope, per the roster, together, in the background. Disjoint is the whole
safety argument: the agents share one working tree with no isolation, so two
fixers in one file silently drop each other's work.

Each fixer reads its own entry from the document. Do not restate the entry in the
brief - pass only what the agent cannot see for itself:

- Which files are owned by other fixers in this wave.
- That the tree is red from parallel work, and that this is expected.
- Whatever cross-wave context bears on its scope: what landed in an earlier wave
  that it may build on and must not break.

Tell each fixer how to validate, because the default a capable agent reaches for
- run the suite, get it green - is the wrong move in a wave and an expensive one:

- **No tests and no builds.** The tree is red from wave-mates, so a run proves
  nothing about the fixer's own change, and it contends with every other fixer
  for the machine. The green agent's gate at step 6 is the wave's only test run.
- **A failure outside its own files is not its failure.** It is a wave-mate's
  work in flight. Leave it alone: do not fix it, do not work around it, and do
  not read it as evidence that its own change is wrong. Mention it in the report
  if it looks real, and carry on.

**The exception is a wave with a single fixer.** With no wave-mates, the tree is
the fixer's alone, so it may run the project's full unscoped gate as often as it
needs, and nothing narrower, and should report the gate green. Formatting and
commits are still the orchestrator's.

{{SHARED_LAUNCH}}

### 2. Update the documents yourself

When every fixer has reported, the orchestrator - not an agent - edits the
findings documents ({{FINDING_DOCS}}):

{{SHARED_DOC_UPKEEP}}

This is the orchestrator's job because it is the only party that saw every
fixer's report, and because an agent editing the documents while a sibling agent
is still reading them is the same collision the disjoint-footprint rule exists to
prevent.

### 3. Launch the reconciler, when the wave needs one

Not every wave does. Launch one when the fixers' reports show either of two
things: a fork, whether a fixer met it or its entry carried it, or a new owner,
helper or channel introduced by more than one fixer. Otherwise skip to the
reviewer. This is routing, read off the reports rather than off the code, so it
is the orchestrator's call and needs no agent.

One fresh reconciler, per the roster, over the wave as a whole. It is the only
agent in the wave that sees every fixer's work at once, and it exists because
parallel fixers each solve their own scope in isolation:

- **It reconciles what the fixers invented in parallel.** Two fixers that each
  needed a home for a value, a helper for a policy, or a channel for a kind of
  output will each have made one, and the wave has recreated the very finding it
  set out to close: one rule, several implementations. The reconciler merges
  them into one owner and moves every site onto it.
- **It settles the forks.** The forks the fixers reported, and the ones the
  entries themselves carry - copies that had already diverged and need a ruling
  on which spelling wins, a hunt that recorded two readings side by side, a
  proposed enforcement rule waiting on a yes or no. See Adjudication.
- **It brings bz in.** It searches bz for open and closed tickets that bear on
  the wave's forks and on what the fixers introduced, lets them inform its
  rulings, updates the relevant ones as its rulings warrant, and lists every
  relevant ticket in its report so the orchestrator has the context. It files no
  new tickets. Its writes pass `--no-commit`: the wave's commit does not exist
  yet.

The need is sharpest after a hygiene hunt. Its entries gather every site of one
value, channel or policy across the codebase, and it records disagreements
rather than resolving them, because deciding is the judgement a hunt forbids.
Both are deferred to this step.

Its brief carries, in the orchestrator's own words and never as a pasted copy of
a fixer's report, what each fixer introduced - every new owner, helper or
channel, by path - and every fork a fixer reported, enumerated. It reads the
diff itself.

It edits whatever the reconciliation needs, in any file, and it runs alone, so
there is no footprint left to collide with. It does not build, test, format or
commit. When it reports, the orchestrator brings the findings documents in line
with its rulings: an entry a ruling closed comes out, and one it reopened goes
back.

### 4. Launch the reviewer

One fresh reviewer, per the roster, over the whole changeset the wave produced.
It reviews critically and fixes what it finds.

The brief tells it to critically review all unstaged changes, full stop. Do not
list who worked on what, which areas to look at hardest, which findings the
wave closed, or what the reconciler ruled. A list steers the reviewer toward
what is named, and it skips what is not: a reviewer handed a map reviews the
map, not the diff. The only thing the brief may add is the rules in What
subagents may not do.

The reviewer does not build or test. A suspected compile break or failing test
goes in its report for the green agent. Reviewing means reading; re-verifying is
the gate's job, and the gate runs next.

### 5. Format

The orchestrator runs the project's formatter. Not an agent, and not as part of
any other step.

**Tell every fixer explicitly not to format.** This is not a tidiness convention
they can be trusted to infer, and it is the one prohibition with a failure mode
they cannot see: a formatter runs over the whole tree, so a fixer that reaches
for it reflows files belonging to every other fixer in the wave. Those agents
then re-read their own work and find changes they did not make, in code they did
own - which reads as a collision, or as their edit having been reverted, and the
recovery is usually worse than the reflow.

The formatter is safe here, at step 5, precisely because every fixer, the
reconciler if one ran, and the reviewer have reported, and the green agent has not yet
started.

### 6. Launch the green agent

One fresh green agent, per the roster. Its brief carries whatever the reviewer
reported as a suspected break.

The green agent loops: run the project's full unscoped gate, fix everything it
reports, and run the full gate again, until green. It never runs a scoped or
filtered test command. Between gate runs it only reads and edits.

These are the only test runs in the wave, bar a lone fixer's own gates. The
orchestrator does not re-run the gate to confirm the result, the reviewer does
not run it, and the fixers of a multi-fixer wave do not run it.
A confirming re-run costs minutes and fan noise to learn what the agent just
reported.

### 7. Commit

The orchestrator commits. One commit per wave, substantive message, on the main
branch.

Then, for every finding the wave closed or narrowed that cites a bz ticket, the
orchestrator updates that ticket - closed, commented on or rewritten as the
landing warrants. Each `bz` write records the cwd's HEAD, which is now the
wave's commit.

{{SHARED_SCOPE_CREEP}}

Do this while picking the wave, at step 1, and do the removal at step 2 with the
rest of the document editing. An entry that reaches a fixer gets built: the
fixer is told to verify the premise, and "this is genuinely not implemented"
verifies.

## Selection rules

- **Disjoint footprints first.** Everything else about a wave is a preference;
  this one is what keeps the parallelism safe.
- **Do not shy away from complex findings.** Stay away from ones that look
  worthless or low-value on their face, and do not dig to find out - a finding
  that needs investigation before you can tell whether it is worth doing is one
  you take or leave on its face.
- **Prefer finishing entries to covering ground.** A closed entry is worth more
  than two narrowed ones.
- **A wave of one is a legitimate wave, and some of them have to be.** The large
  carve-ups - a god object split apart, a package divided - do not fit beside
  nine small fixes, and a loop that only ever runs full waves defers them
  forever, one reasonable-looking wave at a time. So run a wave that is a single
  fixer on a single large finding when one comes up, and run one deliberately if
  several sessions have passed without one. The whole shape still applies: one
  fixer, then the reconciler if it reported a fork, the reviewer, the format, the green agent, the commit. It is a
  narrower wave, not a lighter procedure.

## What subagents may not do

Stated to every fixer, every reconciler and every reviewer:

- Never run the formatter.
- Never run a test or a build. The one exception is the fixer of a single-fixer
  wave, which may run the full gate.
- Never commit.
- Never edit a bz ticket. The reconciler is the exception (see step 3).
- Never add, close or reword a finding in the findings documents. That is the
  orchestrator's. The green agent, and the fixer of a single-fixer wave, may make
  whatever edit the gate demands in any file, findings documents included - a
  lint hit, a header, a typo. Where the project's formatter does not cover
  them, a lint failure there is only ever cleared by hand.

{{SHARED_STALE_DIAGNOSTICS}}

That is why the fixers are told the tree is red: they are working beside other
agents, and a red tree is the expected state of a wave in flight rather than
something to chase.

## What every fixer is told

{{SHARED_PREMISE}}

## Writing the briefs

- **Scope the investigation, not the report.**
- **Invite lateral findings up front**, and file them at step 2.
- **Name the question, not the method.**
- {{SHARED_INSTRUCTION_FILES}}
- **Pass what they cannot see, and nothing else.** A brief that restates the
  entry, the rules the agent already inherits, and the procedure for finding out
  is a twenty-page essay that buys nothing. The agent reads the entry itself.

## Adjudication

A fork is settled by the reconciler at step 3, never by the user and never by
the orchestrator.

Hand it the options as an enumerated list, `1..N`, already weighed, plus an
explicit `N+1`: free rein to combine them, to pick something unlisted, or to fix
a critical failure itself. Its ruling lands as edits in the tree, which the
reviewer, the format and the green agent then carry into the wave's commit like
any other change.

The enumeration is what makes this delegable. A fork handed over as prose becomes
a request for an opinion; handed over as options with the reasoning already done,
it is a decision someone can actually take.

## Discipline

{{SHARED_FINDING_DISCIPLINE}}
- **Keep a rolling `orchestrate flush 3300` in the background** to hold the
  prompt cache alive across a long session, and restart it when it exits. Every
  flush call sets the same `run_in_background: true` and `timeout: 18000000` as
  a `review` call, because the harness default would kill a `flush 3300` before
  it exits.

{{SHARED_BASH_TIMEOUT}}

{{SHARED_REPORT_FILE}}

{{SHARED_CONSTRAINTS}}
