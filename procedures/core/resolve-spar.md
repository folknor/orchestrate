# The spar resolution loop

Work an item list down to landed commits, one item at a time: a scout
inventories what bears on the item, then a single implementer works it under the
spar procedure, with a codex partner as the consensus gate on every substantive
decision, and lands it in one commit.

{{SHARED_PREAMBLE}}

{{SHARED_GATE_NOTE}}

## Where this loop sits

`orchestrate resolve waves` triages an item list and sets aside what is too deep
for a wave. This loop and `orchestrate resolve spec` take those items, and they
differ in where the depth goes. The spec loop puts it into a written spec that
two critics attack before any code exists. This loop puts it into the
implementer's own decisions: it may not act on a substantive one until that
decision has survived an argument with codex, so nothing stands behind it - no
reviewer, no reconciler, no adjudicator. Nothing runs beside it either, so the
tree is never red from someone else's work, and the implementer runs the gate
itself. A green agent comes in only where an implementer committed without
leaving the full gate as its final word (step 4).

That makes it the loop for deep issues in existing code: the large carve-ups,
the rewrites, and the items whose fix is a decision before it is an edit.

## Roles

| Role | Who | Runs |
|---|---|---|
| Orchestrator | Main session | The orchestrator watch and the scope-creep removals. Picks the items, writes the briefs, confirms each landing |
| Scout | One fresh agent per item, background | Nothing. Reads the tree, its history and bz, and writes its own report |
| Implementer | One fresh agent per pick, whatever items it groups, background | Anything `orchestrate spar` allows, and owns the item's source edits, its bz writes and its commit |
| Link implementer | One fresh agent per mechanical link of a chain, or per pick of items easy and mechanical on their face, background | Anything it needs to build its work. Owns a link's edits and the design document's plan, or its mechanical items' edits, bz writes and commit |
| Spar partner | A codex session the implementer launches and argues with | Nothing. Reads the tree and argues |
| Green agent | One fresh agent per item that needs one, background | The full gate, repeatedly, until green, and the commit of what it fixed |
| Accountant | One fresh agent per accounting window, background | `orchestrate transcripts <session>` and reads. Judges every scout lateral and files the ones nobody filed, deletes the scout reports it has accounted for, and writes its own report |

The spar partner is the implementer's, not the orchestrator's. The orchestrator
never launches it, never messages it and never reads its sessions. Its worth is
that it arrives cold to every argument, and an orchestrator steering it would
spend the gate without passing through it.

{{SHARED_ORCHESTRATOR_READS}}

{{SHARED_FORK_BAN}}

## The items come first

{{SHARED_ITEMS_FIRST}}

## The roster is the user's input, not the orchestrator's choice

{{SHARED_ROSTER}}

Ask once, at the start, after the items are read, and before the first item.
These roles carry a note on what the answer covers:

- **The scout only reads and reports.** Run through `hrafnar`, it takes a
  read-only profile and launches as
  `echo '<brief>' | hrafnar -p <profile> --harness <harness>`.
- **The implementer edits the tree and launches its own partner.** Run through
  `hrafnar`, it takes a workspace-write profile and launches as
  `echo '<brief>' | hrafnar -p <profile> --harness <harness>`.
- **The spar partner is codex, and only its profile is the user's to pick.** The
  spar procedure exists to put a different model against the one doing the
  work, so the provider is fixed. The profile is a read-only one from what
  `hrafnar list` lists. The implementer runs in the background and has no way
  to ask the user, so the orchestrator settles the partner's profile with the
  user here, alongside the implementer's, and passes it in every brief.
- **The link implementer builds what is already settled** - a chain's design,
  or an item easy and mechanical on its face (step 1). It is its own role: it
  carries out decisions more than it makes them, so the user may name a
  different model for it than for the implementer. It is settled here with the
  rest, whatever the list looks like, since a chain or a mechanical item can
  arrive mid-session and the session does not stop to ask. Run through `hrafnar`, it
  takes a workspace-write profile and launches as
  `echo '<brief>' | hrafnar -p <profile> --harness <harness>`.
- **The green agent runs the gate and edits the tree.** Run through `hrafnar`,
  it takes a workspace-write profile and launches as
  `echo '<brief>' | hrafnar -p <profile> --harness <harness>`.
- **The accountant reads scout reports, transcripts and history, and files.**
  It writes to `notes/` and deletes the scout reports it has accounted for, so
  run through `hrafnar` it takes a workspace-write profile and launches as
  `echo '<brief>' | hrafnar -p <profile> --harness <harness>`. It reads the
  session's subagent transcripts through `orchestrate transcripts <session>`, which only
  a provider on the same host as the session can reach.

{{PROJECT_SETTLE_WITH_USER}}

{{SHARED_HRAFNAR}}

## Items per implementer is the orchestrator's grouping

There is no fixed count of items per implementer. At each pick the orchestrator
groups items however it sees fit, for a spar implementer and a link implementer
alike: several mechanical items - stale notes lines, small code fixes - to one
link implementer, decision items that share a footprint or one decision that
settles several of them to one spar implementer, and a large item alone. The
grouping is judged on the items' faces, like every pick. Whatever the grouping,
the implementer works every item it is handed to its own outcome, and items
still run one implementer at a time in the tree.

## The accounting window is the user's input

After the items are read, ask the user how many completed items each accountant
covers (see The accounting), propose a number from what the list holds - fewer
when the items are large - and carry the answer for the session. A chain counts
as one item. A session may change it later only when the user says so.

## The item

An item is the entry, or the entries, one implementer is handed. Items run one
after another, never two at once: the implementer has the tree to itself, and
that is what lets it run the gate and lets the loop drop every stage that exists
to cope with parallel work.

Every brief below names an item by its source - a document and heading, a bz
ID - and the agent reads it there. An item from notes pasted into the
conversation has no source the agent can read, so its text goes in the brief in
full.

### 1. Pick

Pick the next item per Selection rules, grouped as the orchestrator sees fit
(see Items per implementer is the orchestrator's grouping), and screen it for
scope creep (see below).

An item the orchestrator judges, on its face, easy and mechanical - its fix
stated or obvious, no decision in it - skips steps 2 and 3 and goes straight to
a fresh link implementer, per the roster, with no scout. A link implementer may
take a batch of such items at once. Its brief carries each item by its source, What a link implementer is told, and What the implementer
owns, both verbatim; there is no design document, so the item's own text is
what it builds against, and the decisions it may make or hand back are the
item's. It lands the item as an implementer would, and step 4 confirms it the
same way. If it hands a decision back, the item returns to step 2 and runs the
ordinary way, with its report in the implementer's brief. The judgement is on
the face, like every pick: an item that would take reading the code to call
easy is not one.

### 2. Launch the scout

{{SHARED_SCOUT}}

In this loop the scout's report is what step 3 points the implementer at, and
its brief carries one thing more:

- **The rulings ledger**, by path (see The rulings ledger). The scout reads it
  and carries into its report the landed commits and rulings that bear on the
  item. It can read the history, but it cannot tell which of it is this
  session's, or what was ruled along the way.

Where the scout runs through `hrafnar`:

{{SHARED_LAUNCH}}

### 3. Launch the implementer

One fresh implementer, per the roster, in the background. Its brief tells it to
run `orchestrate spar` and work under the document that prints. That procedure
is its whole method - the free rein, the codex gate, the standing rules - and
the brief carries exactly these parts:

- **The item**, named by its source. It reads the item itself; do not restate
  one it can read.
- **The scout's report**, by path, an inventory to verify like any other claim.
- **The spar partner's profile**, as settled with the user.
- **Its place in a chain**, if the item is one (see A chain, for an item too
  large for one implementer).
- **Where an earlier implementer stopped**, if this is a relaunch (step 4): what
  its report says, as the report says it.
- **What the implementer is told** and **What the implementer owns**, below,
  verbatim.

Nothing else goes in. The orchestrator writes no sentence of its own about the
item - not its premise, its cause or its history, and not how to verify,
measure or fix it. Whatever bears on the item reaches the implementer through
the scout's report, the user's rulings included, by way of the ledger.

Where the implementer runs through `hrafnar`:

{{SHARED_LAUNCH}}

Hand it no second item mid-run. The spar procedure allows for items arriving
underway, but every pick here gets a fresh implementer, whatever items it
groups, and one that has already argued its way through a pick carries those
positions into the next.

### 4. Confirm the landing

An implementer whose report makes its item a chain, and every link after it,
is not confirmed here: the chain runs on to its green agent per A chain, and
only that agent's commit is confirmed like an item's.

When the implementer reports, confirm that its commit is on the main branch and
that the report states {{PROJECT_FULL_GATE}} green after its last
edit of any kind. The implementer ran that gate alone in the tree, so the
orchestrator does not re-run it. The scout's report stays where it is: the
accountant reads it and deletes it (see The accounting).

An item whose report has no commit is not done. Launch a fresh implementer on
the same item, with what the report says about where it stopped in the brief.
The scout's report stays for it; there is no second scout. Where the stopped
implementer left changes in the tree, the brief says they are its draft: the
fresh implementer judges them like any other evidence and keeps or reverts
each, rather than committing them as found.

An implementer that stopped on a drift verdict under the spar procedure has
stopped, not landed, whatever it left in the tree. Its item is handled like any
other with no commit: a fresh implementer on the same item, with the report's
account of the request, the argument and where it left the request in the
brief. Where that account says the request itself is in question rather than
the work, the orchestrator takes it to the user before relaunching, and the
ruling goes in the ledger.

An item whose commit is in but whose report hedges on the gate - a scoped check
as its final word, or a full run followed by a later edit, however small - goes
to a fresh green agent, per the roster, rather than to a fresh implementer: the
gate is the only open question, and a cold implementer would spend hours
re-establishing a commit that is almost certainly sound. Its brief names the
commit and what the report says about the gate. It loops: run {{PROJECT_FULL_GATE}}, fix everything it reports, and run the
full gate again, until green, never a scoped or filtered command. Then, if it
changed anything, it runs {{PROJECT_FORMATTER}} and lands its fixes in one commit of their own,
on the main branch, with any lockfile that changed. A gate failure whose fix
would reach into the item's design is not its to make: it stops uncommitted and
reports, and the item goes to a fresh implementer with that report in the
brief, and its leftover changes as a draft, as above.

Append to the rulings ledger what the report says landed, by commit, what it
reinterpreted, and what it ruled. Then queue what the report surfaced (see
Residuals and laterals join the queue), and launch an accountant if the window
is full (see The accounting).

### 5. Next

Back to step 1. The session runs until the list is worked or the user stops it.
When it ends, run the closing accounting (see The accounting), then report what
each item landed, by commit, and what remains, item by item - an item from
pasted notes included, since its outcome lives nowhere else. Then delete the
rulings ledger and the accountant reports.

## Every launch is described by its item

The harness records each agent's launch description, and the accountant finds
an item's agents by it, so the description is fixed. Every launch in this loop
uses one of these, with the item ID written exactly as the queue names it, a
merged item's `+` included:

- `Scout <ID>`
- `Implement <ID>`, for an implementer and a relaunch alike
- `Link <n> of <ID>`, for a link implementer, and `Implement <ID>` for a
  mechanical item's
- `Green <ID>`
- `Account <ID> <ID> ...`, naming every item whose scout report it was handed
  for

An item from pasted notes has no ID, so the orchestrator gives it one at step 1,
short and unique in the session, and uses it for its launches and its scout
report's name. A launch described any other way is invisible to the
accountant.

## The accounting

Scout reports are the broadest reading this loop does, and the laterals in them
are worth nothing unless each one ends somewhere. The scout reads mechanically,
so no lateral is trusted on its face, and judging them is a cold job apart from
the item's. The implementer, whose context is spent on the item, owes none of
them an account. The orchestrator does not read scout reports, so the job is a
separate agent's.

**The queue is the scout reports on disk.** Step 4 leaves them in place. An
accountant takes every scout report present whose item the ledger records as
landed, by commit, and deletes each one it has fully accounted for. A report
whose item has no commit yet stays, for the relaunched implementer and a later
accountant; so does one it could not finish. Two accountants therefore never
share a report, and none needs telling what an earlier one covered. Only one
runs at a time: the next launches only after the previous one has reported.

**The window.** One accountant per window of completed items, at the size the
user settled (see The accounting window is the user's input). A chain is
completed when its green agent commits. Launch it at step 4 once
the window fills, in the background; the loop goes on picking items while it
works, since its writes are filings in `notes/` and deletions of reports no
running agent reads.

**Its brief carries:**

- **The session ID** of the orchestrator's own Claude Code session: the
  directory named after it in the output path the harness returns for every
  background launch. With it, `orchestrate transcripts <session> <ID>` lists
  every agent launched for an item, and the codex sessions each ran, and
  `--grep` searches their transcripts.
- **The scout reports' location** and **the rulings ledger**, by path.
- **Every earlier accountant's report** in the session, by path, oldest first.
- **The path for its own report**, in the same location, named `account-<n>.md`
  by its place in the session's accountings, with the report instruction (see
  A Claude agent writes its own report to disk). Accountant reports are never
  deleted mid-session: each later accountant reads them all. They go with the
  rulings ledger when the session ends.
- **What the accountant is told**, below, verbatim.

### What the accountant is told

Read the earlier accountants' reports first. What they filed is already filed:
a lateral that repeats one of their filings is accounted for as already filed,
where, not filed again, and the same holds between the reports in your own
window.

For every scout report in the location whose item the ledger records as
landed, account for each lateral finding it numbers. Each ends as exactly one
of: absorbed by the item's commit, mistaken, not a defect, already filed (where),
or filed now. Judge it against the item's commit, the sources and HEAD, not the
commit alone, since later items may have moved the code. Whether the commit
absorbed it is yours to establish. Take the implementer's report as true of
what it did and why; go to the commit's diff, and past that its transcript,
only where the report leaves a lateral open. Search the transcripts, and the spar partner's sessions through
`hrafnar sessions <ID>`, rather than reading them whole; they are too large.

Check too that each item closed at its source - its entry removed, or rewritten
to its residue - and that every ticket its scout listed was updated as the
closing rules require.

It files; it does not fix. A lateral nobody filed is filed now, per the closing
rules, in the findings document in `notes/` whose subject fits, after searching
for an existing entry. It edits nothing else, commits nothing, and deletes each
scout report once every lateral in it has an outcome. Its report lists, per
item, each lateral by number with its outcome and where it was filed, then the
items whose closing was incomplete, then every entry it filed.

**Its report goes in the ledger.** One line per item - accounted, with counts by
outcome - and every entry it filed is queued like any lateral (see Residuals and
laterals join the queue). Its `notes/` edits ride in the next implementer's
commit, like the scope-creep removals.

**The closing accounting.** When the session ends, an accountant runs over every
report still on disk, whatever the window holds. Its filings have no implementer
to ride with, and neither have the orchestrator's own filings since the last
implementer's commit, so its brief also tells it to run {{PROJECT_FORMATTER}} and
{{PROJECT_FULL_GATE}}, and to commit every one of them in one commit of their own, on the main
branch, even when it filed nothing itself. The closing report names anything
still uncommitted after that commit, and why. A
report left behind because its item has no commit is listed in the closing
report as unaccounted.

## Residuals and laterals join the queue

The session's list is not fixed at the start. Every sensible residual and
lateral the session surfaces is queued in this loop, behind the items already
on it, and worked like them:

- **A residual** is what remains of an item that narrowed rather than closed:
  the rewritten entry, the commented ticket.
- **A lateral** is a finding the work met outside its item, which the agent that
  met it filed per the closing rules.

Either one reaches the queue as the entry its agent filed or rewrote, so it has
a source to be read at and closed at like any other item. A report that names a
residual or a lateral it did not file has the orchestrator file it, per the
closing rules, from the report's own words, before queueing it. An entry the
orchestrator files in `notes/` rides in the next implementer's commit, which
takes the whole tree, like the scope-creep removals. One filed after the last
implementer's commit rides in the closing accountant's commit instead (see The
accounting).

Sensible is judged on the entry's face, as Selection rules judge every item,
and the scope-creep screen applies to it at step 1 like any other. Left out:
an entry filed in another project's bz, which that project's own loop works,
and one a report states was refused or adjudicated against. A queued entry
goes in the rulings ledger with the report that surfaced it, so a session that
restarts keeps its queue.

Queued entries come from every report the loop receives - implementers, link
implementers, green agents and accountants alike - and from a scout's lateral
findings once the implementer or an accountant has filed them. The session runs until the queue is worked or
the user stops it, and its closing report lists what was queued and from where.

## The rulings ledger

The orchestrator keeps one file for the session, in the same kind of location
as the scout's report - ignored by git and skipped by the project's checks -
listing every item landed so far: its commit, what it reinterpreted, and the
rulings it made that later items should not quietly reopen, and every ruling
the user makes during the session, as the user gave it. It lives on disk
rather than in the orchestrator's conversation so that a session that restarts
does not lose it. The orchestrator writes it; every scout reads it, and forwards
what bears on its own item.

## A chain, for an item too large for one implementer

Some items cannot land from one implementer - a consolidation across a whole
subsystem, a rewrite with a long tail. Such an item runs as a chain of links
sharing one design document. The implementer decides that its item is a chain,
under its spar gate like any other substantive decision, and says so in its
report; the session does not stop to ask. The chain runs without the user from
first link to last, and the session takes no other item until it ends: a link
may leave its work uncommitted, and the next item's implementer commits the
whole tree.

- **The first link designs.** Its implementer, the item's ordinary one, spars
  the design and writes `notes/<item>-design.md`: the settled rulings, and a
  link plan, each link with its size, whose last link, N+1, is the green
  agent. It builds its own share of the work.
- **Later links are mechanical.** Each is one fresh link implementer, per the
  roster: no scout, no review, no spar. Its brief carries the design document
  by path, the link it builds, and What a link implementer is told, below,
  verbatim. Whether it commits, and whether it leaves the tree green, is its own
  call; its report says which, and what it built.
- **Unfinished work goes back into the plan.** A link that cannot finish its
  share writes the leftover into the design document as work for a later link,
  the next planned one or a new one, with its size. The plan's count is revised
  as the chain runs rather than discovered at the end, so the last link never
  becomes where every earlier one parked what it did not finish.
- **A decision a link hands back goes to a spar implementer.** Where a link
  finds a ruling of the design wrong against the code, or meets a decision the
  design did not foresee and judges it not one to settle alone, or where the
  chain is not converging - a leftover no
  smaller or better defined than the work it came from, or a plan that grew two
  links in a row - the next link is a fresh implementer under `orchestrate
  spar`, not a link implementer. It settles the question, amends the design
  document, and builds its share; mechanical links resume after it.
- **Link N+1 is the green agent, and it closes the chain.** It loops
  {{PROJECT_FULL_GATE}} until green, fixing whatever it reports, deletes the
  design document, runs {{PROJECT_FORMATTER}}, and commits whatever is uncommitted, on the
  main branch, with any lockfile that changed. Then it closes the item at its
  source. A gate failure whose fix reaches into the design is not its to make:
  it stops uncommitted, and the next link is a spar implementer with its report
  in the brief, then a fresh green agent.

Every link's report goes into the rulings ledger like an item's.

### What a link implementer is told

It builds the link the design document names, as the design settles it. A
decision the design did not account for is its to judge, either way. It may
make it, in keeping with the design's rulings, and write it into the design
document beside them, with its reason, so later links build on it rather than
re-deciding it. Or it may judge the decision too large or too uncertain to
settle alone - one it would want argued before acting on - and hand it back:
it stops, writes the open decision into the design document with what it knows
of it, and says so in its report. Handing one back is not a failure; it is
what sends the decision to a spar implementer, and either answer is a sound
one. It does not overturn a ruling: a link that finds one wrong against the
code hands it back the same way. Whenever it stops, what it built before
stopping is written into the plan. It updates the plan with what its link built and any leftover,
by the rule above. It may commit its work, and run the gate, as it judges; it
is alone in the tree. Its report says what it built, the decisions it made,
the decision it handed back if any, whether it committed, the gate state it left, and what it put back into the
plan.

{{SHARED_SCOPE_CREEP}}

Do this while picking, at step 1, and make the removal then, before the scout
launches. The edit rides in the next implementer's commit, which takes the whole
tree. An item that reaches an implementer gets built: the implementer is told to
verify the premise, and "this is genuinely not implemented" verifies.

## Selection rules

- **Do not shy away from complex items.** This loop exists for them. Stay away
  from ones that look worthless or low-value on their face, and do not dig to
  find out - an item that needs investigation before you can tell whether it is
  worth doing is one you take or leave on its face.
- **Prefer finishing items to covering ground.** A closed item is worth more
  than two narrowed ones.
- **Take a prerequisite first.** Where one item's fix is the ground another
  stands on - the owner a consolidation moves sites onto, the boundary a split
  draws - it goes first, so the later implementer builds on it rather than
  around it.

## What the implementer is told

{{SHARED_PREMISE}}

Two rules govern what lands:

{{SHARED_LANDING_RULES}}

{{PROJECT_IMPLEMENTER}}

{{PROJECT_MEASURE}}

## What the implementer owns

The implementer is alone in the tree, so everything that lands the item is its
own. Stated in every brief:

**The item's source.** When the work is done:

{{SHARED_ITEM_CLOSING}}

The spar procedure lets it reinterpret an item, and an item is closed or
rewritten against what was actually done and why, not against the claim it
originally made.

{{SHARED_FINDING_DISCIPLINE}}

**The commit.** It runs {{PROJECT_FORMATTER}}, then {{PROJECT_FULL_GATE}}, and
nothing narrower as the final word, until green. The final gate runs after the last edit of any kind - a comment or a
document touched after a green run means running it again.

{{PROJECT_GATE}}

Then one commit for the item, on the main branch, with a substantive message:
the code, the source edits, any contract document it corrected under the spar
procedure, any lockfile that changed, whoever changed it, and whatever else is
in the tree, the orchestrator's scope-creep removals and filings included. A red tree is
never committed: if it cannot get the gate green, it stops uncommitted and says
where it stands. A drift verdict under the spar procedure ends the work the same
way: it stops uncommitted, and its report is the one that procedure asks for -
what the request was, where the argument went, and where it left the request.

**bz.** It starts from the tickets the scout inventoried, and searches bz again
before filing anything. Its bz writes follow the closing rules above, after the
commit.

Its report names the commit, states the gate result, and lists every item it
closed, narrowed, filed or refused, every bz ticket it touched, and the ID of
every spar session it ran. It ends with the rulings it made that later items should not
quietly reopen, for the ledger.

## Writing the briefs

- **Scope the investigation, not the report.**
- **Invite lateral findings up front.** The scout reports them, the
  implementer files them itself, and the accountant checks that it did.
- **Name the question, not the method.** The spar procedure is the
  implementer's method; the inventory questions are the scout's.
- {{SHARED_INSTRUCTION_FILES}}
- **Pass what it cannot see, and nothing else.** The scout and the implementer
  read the item, and the implementer the spar procedure, for themselves.
- **Keep the orchestrator's view out of both briefs.** The scout is told what to
  inventory, not what to expect to find, and the implementer is told what the
  session ruled, not what the orchestrator suspects.

## Discipline

- **The orchestrator arms the watch before the first scout launches** (see
  The orchestrator watch keeps the session warm). An item under the spar
  procedure can run for hours.
- **Mid-flight diagnostics are never findings.**
  {{SHARED_STALE_DIAGNOSTICS}}

{{SHARED_BASH_TIMEOUT}}

{{SHARED_WATCH}}

{{SHARED_REPORT_FILE}}

{{SHARED_CONSTRAINTS}}
