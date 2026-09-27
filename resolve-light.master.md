# The light resolution loop

Work the findings documents down to landed commits, in waves: parallel fixers
over disjoint scopes, one review, one green pass, one commit per wave.

{{SHARED_PREAMBLE}}

## Project variables

| Token | Meaning | Example |
|---|---|---|
| `{{FINDING_DOCS}}` | The documents this loop consumes, which a hunt filed | `notes/consolidations.md`, `notes/structural.md`, `notes/hygiene.md`, `notes/bugs.md` |

{{SHARED_GATE_NOTE}}

## Roles

| Role | Who | Runs |
|---|---|---|
| Orchestrator | Main session | The formatter, the commits, and the notes |
| Fixer | One fresh subagent per scope, background | Narrow scoped tests only, or the full gate when it is the wave's only fixer |
| Reviewer | One fresh subagent per wave, background | Anything except the full gate |
| Green agent | One fresh subagent per wave, background | The full gate, once per wave |
| Adjudicator | One fresh subagent per fork, background | Anything, including commits |

{{SHARED_FORK_BAN}}

Every agent in a wave is fresh. None of them is a fork, and the reviewer least of
all: it is reviewing work the orchestrator commissioned, so a reviewer carrying
the orchestrator's conversation is reviewing its own brief.

## The documents come first

Before anything else, ask the user which findings documents this session works
- a set such as {{FINDING_DOCS}}, or a glob like `notes/bugs-*.md`. Offer that
set as a suggestion to confirm, never as an assumption. Then read every named
document in full, before asking any other question. The questions that follow -
the roster, the findings per fixer, the fixers per wave - are only answerable
well by someone who knows what the documents hold, and the user's answers are
only worth weighing against that same knowledge.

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

Which agent fills each role - the fixers, the reviewer, the green agent, the
adjudicator - is named by the user, and the orchestrator asks before the first
wave rather than picking. The four roles are independent: a session may run
strong fixers under a cheaper reviewer, or the reverse, and the right answer
changes with what the document holds.

Ask once, at the start, after the documents are read, and carry the answer for the session. A roster the user
set in an earlier session is a starting suggestion to confirm, never a standing
default the orchestrator may assume - and a role left unnamed is asked about, not
filled in.

**A role may be filled by codex through `review` rather than by a Claude
subagent.** Every role in this loop edits the tree, so a codex-filled one takes
a workspace-write profile, named by the user along with the role from what
`review config` lists, and launches as
`echo '<brief>' | review -p <profile> --provider codex`; a read-only profile is
for a reviewer the user wants reporting rather than fixing, which is a different
job from the one step 3 describes.
Mixing is normal - codex fixers under a Claude reviewer, or the reverse - and the
wave's shape does not change either way.

Two things follow from a codex-filled role, and both are about what stops
applying rather than what starts. The Claude-specific rules below - the false
completion, and `SendMessage` - do not reach it: a codex run is a separate
operating-system process, its exit is a true signal, and it has no channel to
another agent. What does still apply is everything about the tree, because the
tree does not care who is writing to it: disjoint footprints, no formatter, no
full gate outside a single-fixer wave, no commits, and a failure outside its own files left alone.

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

- **Narrow, scoped commands, and rarely.** A single module- or package-scoped
  test run is the ceiling, and most changes do not need even that. The full gate
  belongs to the green agent at step 5.
- **A failure outside its own files is not its failure.** It is a wave-mate's
  work in flight. Leave it alone: do not fix it, do not work around it, and do
  not read it as evidence that its own change is wrong. Mention it in the report
  if it looks real, and carry on.

**The exception is a wave with a single fixer.** With no wave-mates, the tree is
the fixer's alone, so it may run the project's full unscoped gate as often as it
needs and should report the gate green. Formatting and commits are still the
orchestrator's.

{{SHARED_LAUNCH}}

### 2. Update the documents yourself

When every fixer has reported, the orchestrator - not an agent - edits the
findings documents ({{FINDING_DOCS}}):

- Remove entries that are fully closed.
- Rewrite a narrowed entry to state only the residue, not the original claim with
  a note appended.
- File the lateral findings the fixers surfaced as new entries.

This is the orchestrator's job because it is the only party that saw every
fixer's report, and because an agent editing the documents while a sibling agent
is still reading them is the same collision the disjoint-footprint rule exists to
prevent.

### 3. Launch the reviewer

One fresh reviewer, per the roster, over the whole changeset the wave produced.
It reviews critically and fixes what it finds, and it adjudicates any enumerated
fork the fixers surfaced (see Adjudication).

### 4. Format

The orchestrator runs the project's formatter. Not an agent, and not as part of
any other step.

**Tell every fixer explicitly not to format.** This is not a tidiness convention
they can be trusted to infer, and it is the one prohibition with a failure mode
they cannot see: a formatter runs over the whole tree, so a fixer that reaches
for it reflows files belonging to every other fixer in the wave. Those agents
then re-read their own work and find changes they did not make, in code they did
own - which reads as a collision, or as their edit having been reverted, and the
recovery is usually worse than the reflow.

The formatter is safe here, at step 4, precisely because every fixer has
reported and the reviewer has not yet started.

### 5. Launch the green agent

One fresh green agent, per the roster, which runs the project's full unscoped
gate **once** and fixes the fallout to green.

This is the only full gate in the wave, bar a lone fixer's own runs. The
orchestrator does not re-run it to confirm the result, the reviewer does not run
it, and the fixers of a multi-fixer wave do not run it.
A confirming re-run costs minutes and fan noise to learn what the agent just
reported.

### 6. Commit

The orchestrator commits. One commit per wave, substantive message, on the main
branch.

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
  fixer, then the reviewer, the format, the green agent, the commit. It is a
  narrower wave, not a lighter procedure.

## What subagents may not do

Stated to every fixer and every reviewer:

- Never run the formatter.
- Never run the full gate. A narrow scoped test run is allowed, and should be
  rare. The one exception is the fixer of a single-fixer wave, which may run it.
- Never commit.
- Never edit the findings documents.

{{SHARED_STALE_DIAGNOSTICS}}

That is why the fixers are told the tree is red: they are working beside other
agents, and a red tree is the expected state of a wave in flight rather than
something to chase.

## What every fixer is told

**Verify the premise before executing it.** Every finding is a claim made at some
past moment, and the tree has moved since. Establish that the thing described
still exists, still has the shape described, and still has the consequence
claimed, before doing what the entry proposes. Report what was actually found,
with counts and paths, rather than restating the entry back.

Findings go stale in four recurring ways, and every one of them has been hit:

- **The work already happened.** Some or all of what it proposes landed under
  another entry, so the carve or the move is partly or wholly done.
- **The mechanism belongs to a dependency, not to us.** An optional value, a
  sentinel, or an absence that reads as our design is the upstream type's, and no
  local change removes it.
- **The stated blocker is not the real one.** The fork the entry says must be
  settled first dissolves on inspection, and a different, usually smaller,
  question is the actual one.
- **A supporting fact is simply wrong.** A named dependency, count, or call site
  does not check out - sometimes in the direction that strengthens the entry's
  conclusion rather than weakening it.

**A well-argued refusal is a complete outcome, not a failure to deliver.** If the
proposal does not pay, or would make a type enforce something untrue, say so with
the evidence and leave the reasoning at the code sites the entry names - that is
what stops it being hunted again. Refusing and landing one smaller thing that
closes a real hazard is a better wave than executing a stale proposal in full. Do
not, however, reach for refusal to avoid hard work: the bar is evidence, not
difficulty.

**Prefer the repeated rule to the field count.** When a finding is a
decomposition, the payoff is usually one rule implemented once per component,
rather than the size of the struct that went away. A sub-state that is merely a
struct the same scattered code reaches through is worse than the loose fields
were, because it adds a hop and claims an ownership that is not there.

## Writing the briefs

- **Scope the investigation, not the report.**
- **Invite lateral findings up front**, and file them at step 2.
- **Name the question, not the method.**
- {{SHARED_INSTRUCTION_FILES}}
- **Pass what they cannot see, and nothing else.** A brief that restates the
  entry, the rules the agent already inherits, and the procedure for finding out
  is a twenty-page essay that buys nothing. The agent reads the entry itself.

## Adjudication

A fork is settled by the adjudicator named in the roster, never by the user and
never by the orchestrator.

Hand it the options as an enumerated list, `1..N`, already weighed, plus an
explicit `N+1`: free rein to combine them, to pick something unlisted, to fix a
critical failure itself, or to hand back with a restart instruction. The
adjudicator may run any command, make any edit, and commit as it sees fit.

The enumeration is what makes this delegable. A fork handed over as prose becomes
a request for an opinion; handed over as options with the reasoning already done,
it is a decision someone can actually take.

## Discipline

- **Notes rule 3.** A finding adjudicated against or verified incorrect gets a
  comment at the code sites it names *before* its entry is removed, so it is not
  hunted again.
- **Durable text never cites a findings-document entry ID.** Not a code comment,
  not `reference/`, not `docs/`. The entry is deleted when it closes and the ID
  is never reused, so a citation outlives its referent. Carry the context inline.
- **Keep a rolling `orchestrate flush 3300` in the background** to hold the
  prompt cache alive across a long session, and restart it when it exits.

{{SHARED_NO_AGENT_MESSAGING}}

{{SHARED_FALSE_COMPLETION}}

In this loop a false completion is expensive rather than merely wasteful, because
every wave has agents editing the tree. Acting on one means messaging an agent
mid-turn, or reading a half-applied change and filing it as a fixer's result.
Wait for the report.

{{SHARED_CONSTRAINTS}}
