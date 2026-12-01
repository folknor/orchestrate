# The waves resolution loop

Triage an item list with the user, then work what it keeps down to landed
commits, in waves: parallel fixers over disjoint scopes, a reconciliation where
they collide, one review, one green pass, one commit per wave.

{{SHARED_PREAMBLE}}

{{SHARED_GATE_NOTE}}

## Roles

| Role | Who | Runs |
|---|---|---|
| Orchestrator | Main session | The triage with the user, the formatter, the commits, and the item sources |
| Fixer | One fresh agent per scope, on its tier's model, background | Nothing, or the full gate when it is the wave's only fixer |
| Reconciler | One fresh agent per wave that needs one, background | Nothing. Reads the fixers' reports, the diff and bz, rules, edits, and updates tickets |
| Reviewer | One fresh agent per wave, background | Nothing. Reads the diff and edits |
| Green agent | One fresh agent per wave, background | The full gate, repeatedly, until green |

{{SHARED_ORCHESTRATOR_READS}}

{{SHARED_FORK_BAN}}

Every agent in a wave is fresh. None of them is a fork, and the reviewer least of
all: it is reviewing work the orchestrator commissioned, so a reviewer carrying
the orchestrator's conversation is reviewing its own brief.

## The items come first

{{SHARED_ITEMS_FIRST}}

## Triage, with the user

Before the first wave, the orchestrator and the user sort every item into one of
four buckets. The orchestrator proposes the sort, item by item, with a one-line
reason for each; the user corrects it, and the user's sort is final. The sort is
made on each item's own text, taken on its face. The orchestrator does not read
code to settle a bucket: an item that needs investigation before it can be
placed is placed on its face anyway.

- **New feature.** Working it would make the project claim something new (see A
  finding that widens the project is not fixed). It comes out of its source, is
  written up where the project keeps things it might do later, and is named in
  the session's report.
- **Too deep for a wave.** It needs a spec, or more sustained attention than one
  fixer in a wave gets: a decision before it is an edit, a redesign across
  boundaries, a carve-up that cannot be done well beside other work. It stays at
  its source untouched and is listed in the session's report as a candidate for
  `orchestrate resolve spec` or `orchestrate resolve spar`. The user hands it to
  one of them.
- **A wave item.** Worth doing here. Each is also tagged easy, medium or complex
  (below).
- **Not worth addressing.** Low value, or not worth what it would cost. It
  comes out of its source and is named in the session's report. A findings
  document entry dropped this way owes a comment at the code sites it names
  (notes rule 3, see Discipline), so the next hunt does not report it again.
  Writing that comment is an easy wave item, not the orchestrator's job.

### Complexity, not size

Each wave item is tagged **easy**, **medium** or **complex** by its relative
complexity, taken on its face: how much judgement the fix needs, not how much
work it is. A large mechanical change - a rename across forty files, a value
moved to one owner at every site that spells it - is easy. A three-line fix
that turns on a subtle invariant is complex. The amount of work never moves an
item between tags.

The tags are the orchestrator's own bookkeeping for building scopes, and they
stay with it: never print them to the user - not in the triage proposal, not in
a wave plan, not in a report. The user sees the tiers a wave launches, never
the tag behind an item.

### Two fixer tiers

Fixers come in two tiers, each on a model the user names (see the roster), and a
fixer's scope is built from the tags:

- **Tier A:** one to five easy items, or one to three items mixing easy and
  medium.
- **Tier B:** one complex item, or one complex item plus one or two easy items
  adjacent to it - in its footprint, or touched by the same change.

Those are the standing counts. The user may change them for a session, and only
the user. A wave mixes the tiers freely.

## The wave's size is the user's input

After the triage, ask the user how many fixers a wave launches, propose a number
from what the triage kept, and carry the answer for the session. A session may
change it later only when the user says so. A wave of one fixer is still allowed
below that count for a large change that cuts across the tree (see Selection
rules).

## The roster is the user's input, not the orchestrator's choice

{{SHARED_ROSTER}}

Ask once, at the start, after the triage, and before the first wave. The fixer
role is two roles here, tier A and tier B, and each gets its own answer.

Every role in this loop edits the tree, so one run through `hrafnar` takes a
workspace-write profile and launches as
`echo '<brief>' | hrafnar -p <profile> --harness <harness>`; a read-only profile
is for a reviewer the user wants reporting rather than fixing, which is a
different job from the one step 4 describes. The tree rules every role carries,
however it is launched, are this loop's: disjoint footprints, no formatter, no
test or build run outside the green agent and a single-fixer wave, no commits,
and a failure outside its own files left alone.

{{PROJECT_SETTLE_WITH_USER}}

{{SHARED_HRAFNAR}}

The one part that is not a preference: whatever fills a role, it is a fresh agent
and never a fork, per the rule above.

## The wave

Run at least ten waves in a session, or until every wave item is worked,
whichever comes first. A wave is the unit that commits, so a session's work is a
sequence of green commits rather than one long red tree.

### 1. Launch the fixers

Pick wave items **with disjoint file footprints**, grouped into scopes by the
tier rules, and launch the confirmed number of fixers, one per scope, each on
its tier's model, together, in the background. Disjoint is the whole safety
argument: the agents share one working tree with no isolation, so two fixers in
one file silently drop each other's work.

Each fixer reads its own items at their source. Do not restate an item that has
a source it can read - pass only what the agent cannot see for itself. An item
that came from notes pasted into the conversation has no such source, so its
text goes in the brief, in full:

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

Every fixer is also told the two rules that govern what lands:

{{SHARED_LANDING_RULES}}

{{SHARED_LAUNCH}}

### 2. Update the sources yourself

When every fixer has reported, the orchestrator - not an agent - closes and
narrows the wave's items at their sources. The bz writes wait for step 7.

{{SHARED_ITEM_CLOSING}}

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
commit. When it reports, the orchestrator brings the item sources in line with
its rulings: an item a ruling closed comes out, and one it reopened goes back.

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

{{PROJECT_GATE}}

These are the only test runs in the wave, bar a lone fixer's own gates. The
orchestrator does not re-run the gate to confirm the result, the reviewer does
not run it, and the fixers of a multi-fixer wave do not run it.
A confirming re-run costs minutes and fan noise to learn what the agent just
reported.

### 7. Commit

The orchestrator commits. One commit per wave, substantive message, on the main
branch, with any lockfile that changed, whoever changed it.

Then the bz half of step 2: every ticket the wave closed or narrowed, whether
it was an item's source or cited by one, is updated now - closed, commented on
or rewritten as the landing warrants. Each `bz` write records the cwd's HEAD,
which is now the wave's commit.

{{SHARED_SCOPE_CREEP}}

This is the triage's new-feature bucket. Apply it at triage, and again to any
lateral finding filed mid-session before it joins a wave. An item that reaches
a fixer gets built: the fixer is told to verify the premise, and "this is
genuinely not implemented" verifies.

## The session's report

When the session ends, report to the user:

- The items set aside as too deep for a wave, each with its source and whether
  it looks like `orchestrate resolve spec` or `orchestrate resolve spar` work.
- The new features written up, and where.
- The items dropped as not worth addressing.
- What each wave landed, by commit, and what remains at the sources, including
  every item from pasted notes with its outcome.

## Selection rules

- **Disjoint footprints first.** Everything else about a wave is a preference;
  this one is what keeps the parallelism safe.
- **Do not shy away from complex items.** Tier B exists for them, and an item
  the triage kept is not to be deferred wave after wave for being hard.
- **Prefer finishing items to covering ground.** A closed item is worth more
  than two narrowed ones.
- **A wave of one is a legitimate wave, and some of them have to be.** A large
  change that cuts across crates, packages or modules - a rename through the
  whole tree, a type moved between packages, a consolidation that touches every
  site of a value - will not sit beside other fixers without sharing their
  files, whatever its tag. A loop that only ever runs full waves defers such
  items forever, one reasonable-looking wave at a time, so run one as a wave of
  its own when it comes up. The whole shape still applies: one fixer on its
  tier's model, then the reconciler if it reported a fork, the reviewer, the
  format, the green agent, the commit. It is a narrower wave, not a lighter
  procedure.

## What subagents may not do

Stated to every fixer, every reconciler and every reviewer:

- Never run the formatter.
- Never run a test or a build. The one exception is the fixer of a single-fixer
  wave, which may run the full gate.
- Never commit.
- Never edit a bz ticket. The reconciler is the exception (see step 3).
- Never add, close or reword an item at its source. That is the orchestrator's.
  The green agent, and the fixer of a single-fixer wave, may make whatever edit
  the gate demands in any file, findings documents included - a lint hit, a
  header, a typo. Where the project's formatter does not cover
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
  is a twenty-page essay that buys nothing. The agent reads the entry itself,
  unless it came from pasted notes, which it has no other way to see.
- **Leave the tag out.** A fixer is not told it was sorted easy or complex. The
  tag chose its model; told to the fixer, it becomes a prediction about how
  hard to look.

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
- **Arm the watch before the first wave launches** (see The orchestrator watch
  keeps the session warm), to hold the prompt cache alive across a long
  session.

{{SHARED_BASH_TIMEOUT}}

{{SHARED_WATCH}}

{{SHARED_REPORT_FILE}}

{{SHARED_CONSTRAINTS}}
