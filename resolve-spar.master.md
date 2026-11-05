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
| Orchestrator | Main session | The rolling `orchestrate flush 3300` and the scope-creep removals. Picks the items, writes the briefs, confirms each landing |
| Scout | One fresh agent per item, background | Nothing. Reads the tree, its history and bz, and writes its own report |
| Implementer | One fresh agent per item, background | Anything `orchestrate spar` allows, and owns the item's source edits, its bz writes and its commit |
| Spar partner | A codex session the implementer launches and argues with | Nothing. Reads the tree and argues |
| Green agent | One fresh agent per item that needs one, background | The full gate, repeatedly, until green, and the commit of what it fixed |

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
Four roles carry a note on what the answer covers:

- **The scout only reads and reports.** Run through `review`, it takes a
  read-only profile and launches as
  `echo '<brief>' | review -p <profile> --provider <provider>`.
- **The implementer edits the tree and launches its own partner.** Run through
  `review`, it takes a workspace-write profile and launches as
  `echo '<brief>' | review -p <profile> --provider <provider>`.
- **The spar partner is codex, and only its profile is the user's to pick.** The
  spar procedure exists to put a different model against the one doing the
  work, so the provider is fixed. The profile is a read-only one from what
  `review config` lists. The implementer runs in the background and has no way
  to ask the user, so the orchestrator settles the partner's profile with the
  user here, alongside the implementer's, and passes it in every brief.
- **The green agent runs the gate and edits the tree.** Run through `review`,
  it takes a workspace-write profile and launches as
  `echo '<brief>' | review -p <profile> --provider <provider>`.

{{PROJECT_SETTLE_WITH_USER}}

{{SHARED_REVIEW}}

## Items per implementer is the user's input

After the items are read, ask the user how many each implementer is handed,
propose a number from what the list holds, and carry the answer for the session.
A session may change it later only when the user says so. More than one is
legitimate when the items are one piece of work - a shared footprint, or one
decision that settles several of them - and the implementer still works each to
its own outcome.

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

Pick the next item per Selection rules, at the confirmed count, and screen it
for scope creep (see below).

### 2. Launch the scout

{{SHARED_SCOUT}}

In this loop the scout's report is what step 3 points the implementer at, and
its brief carries one thing more:

- **The rulings ledger**, by path (see The rulings ledger). The scout reads it
  and carries into its report the landed commits and rulings that bear on the
  item. It can read the history, but it cannot tell which of it is this
  session's, or what was ruled along the way.

Where the scout runs through `review`:

{{SHARED_LAUNCH}}

Start the rolling flush (see Discipline) as the scout launches, if one is not
already running, and keep it going until the implementer reports.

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

Where the implementer runs through `review`:

{{SHARED_LAUNCH}}

Hand it no second item mid-run. The spar procedure allows for items arriving
underway, but every item here gets a fresh implementer, and one that has already
argued its way through an item carries those positions into the next.

### 4. Confirm the landing

When the implementer reports, confirm that its commit is on the main branch and
that the report states the project's full unscoped gate green after its last
edit of any kind. The implementer ran that gate alone in the tree, so the
orchestrator does not re-run it. Then delete the scout's report.

An item whose report has no commit is not done. Launch a fresh implementer on
the same item, with what the report says about where it stopped in the brief.
The scout's report stays for it; there is no second scout.

An item whose commit is in but whose report hedges on the gate - a scoped check
as its final word, or a full run followed by a later edit, however small - goes
to a fresh green agent, per the roster, rather than to a fresh implementer: the
gate is the only open question, and a cold implementer would spend hours
re-establishing a commit that is almost certainly sound. Its brief names the
commit and what the report says about the gate. It loops: run the project's
full unscoped gate, fix everything it reports, and run the full gate again,
until green, never a scoped or filtered command. Then, if it changed anything,
it runs the project's formatter and lands its fixes in one commit of their own,
on the main branch, with any lockfile that changed. A gate failure whose fix
would reach into the item's design is not its to make: it stops uncommitted and
reports, and the item goes to a fresh implementer with that report in the
brief.

Append to the rulings ledger what the report says landed, by commit, what it
reinterpreted, and what it ruled.

### 5. Next

Back to step 1. The session runs until the list is worked or the user stops it.
When it ends, report what each item landed, by commit, and what remains, item
by item - an item from pasted notes included, since its outcome lives nowhere
else. Then delete the rulings ledger.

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

Some items cannot land as one commit from one implementer - a consolidation
across a whole subsystem, a rewrite with a long tail. Such an item runs as a
chain of implementers sharing one design document. The user decides that an
item is a chain, at step 1 or when an implementer's report proposes it; an
implementer never starts one on its own.

- **The first link designs.** Its implementer spars the design and writes
  `notes/<item>-design.md`: the settled rulings, and a slice plan in which
  every slice lands green on its own, each with its size. It lands the core
  slice, with the design document in the commit.
- **Each later link is an ordinary pass through steps 2 to 4,** with its own
  scout and its own fresh implementer, whose brief names the slice and the
  design document. It lands its slice green and brings the plan up to date.
- **Deferrals are accounted for as they happen.** A slice that pushes work to a
  later slice records it in that slice's plan, with its size, so the plan's
  count is revised as the chain runs rather than discovered at the end. Without
  this the last planned slice quietly becomes where every earlier one parks
  what it did not finish, and the plan is wrong long before anyone can see it.
- **A split is reported, not judged.** A slice that splits says in its report
  whether the leftover is smaller and better defined than what it started
  with. The orchestrator passes that to the user, who decides whether the chain
  continues.
- **The last link closes the chain.** It deletes the design document and closes
  the item at its source.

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

**The commit.** It runs the project's formatter (e.g. `brokkr fmt`), then the
project's full unscoped gate, and nothing narrower as the final word, until
green. The final gate runs after the last edit of any kind - a comment or a
document touched after a green run means running it again.

{{PROJECT_GATE}}

Then one commit for the item, on the main branch, with a substantive message:
the code, the source edits, any contract document it corrected under the spar
procedure, any lockfile that changed, whoever changed it, and whatever else is
in the tree, the orchestrator's scope-creep removals included. A red tree is
never committed: if it cannot get the gate green, it stops uncommitted and says
where it stands.

**bz.** It starts from the tickets the scout inventoried, and searches bz again
before filing anything. Its bz writes follow the closing rules above, after the
commit.

Its report names the commit, states the gate result, and lists every item it
closed, narrowed, filed or refused, and every bz ticket it touched. It ends with
the rulings it made that later items should not quietly reopen, for the ledger.

## Writing the briefs

- **Scope the investigation, not the report.**
- **Invite lateral findings up front.** The scout reports them, and the
  implementer files them itself.
- **Name the question, not the method.** The spar procedure is the
  implementer's method; the inventory questions are the scout's.
- {{SHARED_INSTRUCTION_FILES}}
- **Pass what it cannot see, and nothing else.** The scout and the implementer
  read the item, and the implementer the spar procedure, for themselves.
- **Keep the orchestrator's view out of both briefs.** The scout is told what to
  inventory, not what to expect to find, and the implementer is told what the
  session ruled, not what the orchestrator suspects.

## Discipline

- **The orchestrator keeps a rolling `orchestrate flush 3300` in the
  background** to hold its own prompt cache alive while an implementer works,
  and restarts it when it exits. An item under the spar procedure can run for
  hours. Every flush call sets the same `run_in_background: true` and
  `timeout: 18000000` as a `review` call, because the harness default would
  kill a `flush 3300` before it exits.
- **Mid-flight diagnostics are never findings.**
  {{SHARED_STALE_DIAGNOSTICS}}

{{SHARED_BASH_TIMEOUT}}

{{SHARED_REPORT_FILE}}

{{SHARED_CONSTRAINTS}}
