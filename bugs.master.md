# The bug-hunt orchestration workflow

The standing procedure for working a bug report down to landed commits. This is
the spec loop's smaller sibling: there is no spec, because the report already is
one. A bug report states what is wrong and where, so the expensive
spec-write-critique-consolidate front half collapses into a single verify-and-fix
pass, and the depth moves to the back half, where it buys more.

{{SHARED_PREAMBLE}}

## Project variables

| Token | Meaning | Example |
|---|---|---|
| `{{BUG_SOURCE}}` | Where bug reports live | `notes/bugs-*.md` |

{{SHARED_GATE_NOTE}}

## Roles

| Role | Writes |
|---|---|
| Orchestrator | Full: the main session |
| Fix pass | The tree, never commits |
| Cold review | A Claude reviewer, its own report file; otherwise nothing |
| Fix-and-commit | Full, commits |
| Close | Full, carte blanche |
| Adjudicator | Full, carte blanche |

- **Orchestrator.** The main session. Scopes rounds, writes briefs, passes work
  between stages. Does not write production code. Validates on a trigger, not on
  a schedule (see Orchestrator discipline).
- **Fix pass.** Verifies and fixes findings. Never commits.
- **Cold review.** Reviews the unstaged result cold. Never edits anything but a
  Claude reviewer's own report file.
- **Fix-and-commit.** Fixes what the cold review found, then commits.
- **Close.** Reviews the document's whole commit arc and fixes what it finds.
  Commits its own work.
- **Adjudicator.** Rules on forks the orchestrator cannot settle mechanically.
  Never escalates to the human.

### The roster

{{SHARED_ROSTER}}

Settle it once the document is picked and its shape read, before the first
round. Where the fix pass runs through `review`, `<fix-profile>` is its
workspace-write profile; where the cold review does, `<review-profile>` is its
read-only one.

{{SHARED_REVIEW}}
`--stagger` is irrelevant at one provider.

## The unit of work is the document, not the round

Pick one report in `{{BUG_SOURCE}}`. Round it repeatedly until it has zero open
entries. Only then does it get its close pass. "Done with a document" means the
document is exhausted, not that a round finished.

One document at a time, sequentially. **Never two documents in flight at once:**
agents share one working tree with no worktree isolation, so parallel documents
silently drop each other's work.

Get the document's shape cheaply first - `grep -n '^## ' <doc>` - rather than
reading a 25k-line report the orchestrator has to carry for the rest of the loop.
Scope from the shape; read the whole thing only if scoping genuinely requires it.

Round sizing: a single round covers everything, unless the finding count is large
(roughly more than eight), in which case split into rounds of six to seven
findings grouped into coherent clusters, so the agent is not context-switching
across the codebase inside one round.

## The round

### 1. Fix pass

A harness fix pass is a background subagent. One run through `review`:

{{SHARED_LAUNCH}}

    echo '<brief>' | review -p <fix-profile> --provider <provider>

Either way, the brief contains:

- Which document, and which findings this round (or "every finding").
- **Verify before you fix.** The report states its own confidence and can be
  wrong. If a finding does not reproduce, say so and leave the code alone rather
  than fixing a phantom.
- Mandatory reads: the contract and reference documents this round rides on,
  named explicitly, then whichever others it judges relevant. Say the current
  version may differ from what the report assumed.
- Machinery from earlier rounds it may build on and must not break (see
  Carry-forward).
- **The failure pattern:** the cold reviewer has found N real problems per round,
  and the recurring shape is a fix that opens a new hole one layer up. Check what
  each fix does to its consumer, not only to the unit test in front of it.
- Doc upkeep: remove resolved findings entirely rather than annotating them as
  done, but do not compress or summarize anything left behind, since a later
  round needs the full detail.
- Any pinned snapshot of a sibling repo that must not be edited.
- **Do not commit.** A later stage owns the commit.

### 2. Orchestrator gate

Run the project's full, unscoped green-tree gate yourself. The fix pass often
runs only a scoped build (`-p <crate>`), which misses cross-crate breakage, and
feature unification makes a scoped run non-equivalent to the real thing. Note the
test count - it is the input to a later trigger.

This gate is not a re-verification of a completion claim; it is the one place the
loop catches breakage the fix pass structurally could not see. It stays.

### 3. Cold review

Over the uncommitted diff. Its report lands at `notes/cold-review.md`, where
stage 4 reads it.

A Claude cold reviewer - a harness subagent, or Claude through `review` - writes
that file itself (see A Claude agent writes its own report to disk), and is a
background agent handed this one-line prompt:

> Please read <contract docs>, plus any other reference docs you judge relevant.
> Then please critically review all unstaged changes. Write your findings to
> notes/cold-review.md and edit nothing else. When it is written, reply with
> nothing but: Report written to notes/cold-review.md.

Any other cold reviewer runs read-only through `review`, and the orchestrator
writes its report verbatim to `notes/cold-review.md` when it exits:

{{SHARED_LAUNCH}}

    echo 'Please read <contract docs>, plus any other reference docs you judge relevant. Then please critically review all unstaged changes. Do not edit anything.' | review -p <review-profile> --provider <provider>

**Keep it minimal. This prompt is deliberately impoverished and must stay that
way.** Do not enumerate the findings, do not describe what the fix pass claims it
did, do not prescribe a checklist, do not prime it in any way. It can read the
diff. Its entire value is that it arrives cold: every sentence of context you add
is a prior you have installed in the one reviewer in the loop that does not share
yours. The contract documents are mandatory every time; add whichever others the
changed code rides on.

### 4. Fix-and-commit

The fix-and-commit role, launched in the background. The brief contains:

- Which document and round, and what landed before it.
- What the fix pass claims it did, **flagged as a claim**.
- The cold review's report, by path: `notes/cold-review.md`. Point at it and say
  every finding in it is in scope, rather than restating it. Say also to leave
  that file out of the commit: it is a working file, and the orchestrator deletes
  it once this stage has landed.
- Which fix-pass refusals look sound and should not be overturned without a
  reason.
- Any observation of the orchestrator's own (for example, a test count that did
  not move).
- Add the tests the reviewer says are missing.
- Keep the docs honest: if the work shows that something the fix pass removed is
  not actually resolved, restore it.
- Sanctioned to edit the settled-decisions text in `AGENTS.md` (or its
  equivalent) if the fixes make it inaccurate.
- Verify with the project's formatter, then a FULL UNSCOPED green-tree gate.
- ONE commit covering the fix pass's unstaged work plus its own, markdown
  included. Substantive engineering message. Commit on the main branch. Do not
  push.
- If a finding does not survive contact with the code, say so and leave that code
  alone. Flag anything else surprising, even outside scope.

### 5. Repeat

Repeat 1 through 4 while rounds remain. When the document is genuinely empty, go
to the close pass.

## The close pass

When a document is exhausted, the close role reviews the whole commit arc for
that document, launched in the background, with carte blanche to run anything,
edit anything, and commit anything.

Give it a floor: if part of the document's history was already reviewed, scope to
`<sha>..HEAD`. Never re-review reviewed work.

The brief contains:

- The commits in scope, one line each on what they did.
- **How the work was produced**, so it knows where to look hardest: fix pass,
  then cold review, then fix-and-commit. Name the per-round finding counts and
  the recurring pattern. Say explicitly that the second half of each
  fix-and-commit commit was never cold-reviewed, and that is where to look.
- Known residuals, deliberately left, which it may accept, close, or overrule.
- The contracts this arc rides on first, then the documents it edited, with a
  note on which have had many hands in them and should be checked for
  self-consistency rather than only local correctness.
- Loop conventions to preserve.
- **What to weigh, in order:** correctness, then whether durable prose matches the
  code, then whether new tests pin what matters rather than what was easy to
  write.
- Authority is total: any command, any edit, any number of commits, nothing needs
  approval. The one exception is bz, which it does not touch.
- The two unwaivable constraints.
- Ask for: what it found, what it fixed, what it chose to leave, and whether it
  considers the arc sound.

## Forks

When the loop hits a decision it cannot resolve mechanically, the adjudicator
rules on it, launched in the background - **never the user.**

The brief contains:

- The loop, where we are, and what landed.
- The fork, framed as enumerated options 1..N that the orchestrator has already
  weighed, with the cost of each.
- **An explicit option N+1: free reign.** It may combine options, pick something
  none of them names, or fix a deeper problem itself and hand back with
  instructions to restart the loop at a specific stage. State that this is real
  and not a formality. The enumerated list is your best framing, never a closed
  ballot.
- Authority is total, same as the close pass. Say explicitly that it may run any
  command and make any edit.
- **Bring bz in.** Search bz for open and closed tickets that bear on the fork,
  let them inform the ruling, update the relevant ones as the ruling warrants,
  and list every relevant ticket in the report so the orchestrator has the
  context. File no new tickets. A bz write records the commit that carries the
  ruling when there is one, and passes `--no-commit` otherwise.
- The two unwaivable constraints.

Do not manufacture forks. Most findings have one evident answer; send those
straight to stage 4.

{{SHARED_SCOPE_CREEP}}

Do this at round scoping, before the fix pass sees the entry. Once it is in a
round's brief the fix pass will verify it - and it verifies that the thing
described is really absent, which a feature request passes.

## Standing rules

- **Build, don't defer.** When a fork is build-vs-defer, build. Do not instruct
  agents to defer.
- **The ledger must be honest.** A report that closes with a known gap unrecorded
  defeats the exercise. If an agent flags something and leaves it unfiled, file it
  yourself before the next round.
- **Closure by verification is not closure.** "Not a current defect" is weaker
  than "fixed". Demand the invariant be enforced - an assert, a type, a guard - or
  the item stays open.
- **Audit new tests for bite.** A test that passes against the bug it was written
  for is worse than no test: it is a false negative with a green checkmark. This
  has fired twice in one session; one case used the same fake id on both sides of
  an equivalence, so the assertion could not fail. The check is mechanical -
  revert the production change, confirm the test fails, restore.
- **Seams beat review.** Three consecutive rounds fixed one component blind, and
  each fix caused the next round's defect. One test seam ended it and immediately
  found a pre-existing bug. When a path keeps producing defects that review-only
  can catch, stop fixing and build the seam.
- **Audit the seam itself.** A double that diverges from real behavior makes every
  test built on it confidently wrong. One was handing back shapes the production
  stack cannot produce; fixing that exposed two live defects.
- **The best move is auditing your own claim.** "Do the other call sites really
  route the way I just said?" has outperformed reading the diff for mistakes.
- **Retained findings stay uncompressed.** Compression has cost real detail -
  file anchors, confidence labels, traced reasoning. If a later round needs a
  compressed finding's detail, recover it from git at the commit before the
  compression.
- **Reports hold current gaps, not history.** Resolved findings are removed, not
  annotated as done.
- **Only the orchestrator and the adjudicator touch bz.** Every other brief
  says so: an agent reports a cross-repo finding, and the orchestrator files it.
- **Cross-repo findings** are filed in bz by the orchestrator, with `bz new -p` the
  project that owns the proper fix, as standalone writeups for a reader who has
  not seen the loop: the symptom on this side, what the other side would have to
  ship to fix it properly, what was done here instead, and what remains wrong or
  merely disclosed. Search bz for an existing ticket before filing a duplicate.
  They are for later adjudication from a higher vantage point.
- **A finding that cites a bz ticket** has that ticket updated by the
  orchestrator once the commit that closes or narrows the finding has landed -
  closed, commented on or rewritten as the landing warrants.
- **Never edit a pinned sibling snapshot.** When the correct fix lives there,
  implement the best local mitigation that fails loud or refuses, rather than
  silently diverging.
- {{SHARED_INSTRUCTION_FILES}}
  This is about the prompt only - it does not touch the fix-and-commit agent's
  sanction to edit the settled-decisions text in `AGENTS.md`.
- **Markdown never commits alone.** It rides with the code change it describes.

{{SHARED_BASH_TIMEOUT}}

{{SHARED_REPORT_FILE}}

{{SHARED_FALSE_COMPLETION}}

Exposure follows the roster: every role a harness subagent fills is exposed, and
no role a `review` run fills is. It binds hardest on the roles that edit. A false
wake from a harness fix pass sends the orchestrator into a stage-2 gate against a
half-applied tree, which reports breakage that does not exist. One from stage 4,
the close pass, or the adjudicator lands it inside a live turn that is rewriting
the tree and about to write git history.

This section precedes Orchestrator discipline deliberately: everything below
turns on trusting an agent's report, and a report you have not yet confirmed is
real is not one.

## Orchestrator discipline

- **Mid-flight diagnostics are never findings.**
  {{SHARED_STALE_DIAGNOSTICS}}

- **Do not re-run the green-tree gate after an agent reports green.** It ran eight
  times across three documents and caught nothing. Spot-check only on a trigger:

  - the agent verified with a scoped run rather than the full one,
  - the test count moved the wrong way, or did not move at all,
  - the report hedges on verification,
  - a stage says it could not finish validating.

  This does not touch the stage-2 gate, which is not a completion claim.

- **Carry forward what agents cannot see.** Each brief must include the machinery
  earlier rounds put in place, the concrete couplings (a budget that changed, a
  predicate that must agree with a count), and prior decisions already ruled on,
  so they are not silently relitigated. Maintain this as a standing section in the
  project's own notes - it is state, and it is why briefs get longer as an arc
  progresses, not shorter.

- **Name disclosed boundaries as decisions, not oversights**, and say the agent
  may argue against them but should not quietly reopen them.

- **Fence out-of-scope territory explicitly** when a fix would reach into a
  document scheduled later, so rounds do not collide.

- **When the user says part of the work is theirs**, cut scope to what remains and
  say what is being dropped. Do not process around it.

- **Task list:** one task per document, marked in progress when its first round
  launches, completed when its close pass lands.

- **Subagents are background, never nested, never forks.** Launch every one in
  the background, no exceptions; state the no-nested-subagents rule in every
  subagent prompt, so no Agent runs that the orchestrator did not launch and does
  not track. Never use worktrees. The orchestrator validates between subagents.

- {{SHARED_FORK_BAN}}
  Stage 4's agent would otherwise arrive already knowing what the cold review
  said and what the fix pass claimed, instead of the flagged-as-claim version the
  brief hands it.

- **On repeated agent API failures,** resume via SendMessage - context stays
  intact. If it keeps failing, finish the work in the main conversation.

## Carry-forward

A project running this loop keeps a Carry-forward section in its own notes,
listing the machinery agents may build on and must not break, as of the last
close pass. It is not part of this document, because its contents are entirely
project state: the invariants a previous arc established, the guards that must
stay, the derived constants and where they came from.

The rule that IS part of this document: every brief carries the relevant slice of
it forward, because no agent in the loop can see any round but its own.

{{SHARED_CONSTRAINTS}}
