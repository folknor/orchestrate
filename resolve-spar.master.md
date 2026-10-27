# The spar resolution loop

Work an item list down to landed commits, one item at a time: a scout
inventories what bears on the item, then a single implementer works it under the
spar procedure, with a codex partner as the consensus gate on every substantive
decision, and lands it in one commit.

{{SHARED_PREAMBLE}}

## Project variables

| Token | Meaning | Example |
|---|---|---|
| `{{FINDING_DOCS}}` | The standing findings documents a hunt files into, where lateral findings go | `notes/consolidations.md`, `notes/structural.md`, `notes/hygiene.md`, `notes/verification.md`, `notes/bugs.md` |

{{SHARED_GATE_NOTE}}

## Where this loop sits

`orchestrate resolve waves` triages an item list and sets aside what is too deep
for a wave. This loop and `orchestrate resolve spec` take those items, and they
differ in where the depth goes. The spec loop puts it into a written spec that
two critics attack before any code exists. This loop puts it into the
implementer's own decisions: it may not act on a substantive one until that
decision has survived an argument with codex, so nothing stands behind it - no
reviewer, no reconciler, no adjudicator, no green agent. Nothing runs beside it
either, so the tree is never red from someone else's work, and the implementer
runs the gate itself.

That makes it the loop for deep issues in existing code: the large carve-ups,
the rewrites, and the items whose fix is a decision before it is an edit.

## Roles

| Role | Who | Runs |
|---|---|---|
| Orchestrator | Main session | The rolling `orchestrate flush 3300` and the scope-creep removals. Picks the items, writes the briefs, confirms each landing |
| Scout | One fresh agent per item, background | Nothing. Reads the tree, its history and bz, and writes its own report |
| Implementer | One fresh agent per item, background | Anything `orchestrate spar` allows, and owns the item's source edits, its bz writes and its commit |
| Spar partner | A codex session the implementer launches and argues with | Nothing. Reads the tree and argues |

The spar partner is the implementer's, not the orchestrator's. The orchestrator
never launches it, never messages it and never reads its sessions. Its worth is
that it arrives cold to every argument, and an orchestrator steering it would
spend the gate without passing through it.

{{SHARED_FORK_BAN}}

## The items come first

{{SHARED_ITEMS_FIRST}}

## The roster is the user's input, not the orchestrator's choice

{{SHARED_ROSTER}}

Ask once, at the start, after the items are read, and before the first item.
Three roles carry a note on what the answer covers:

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

One fresh scout, per the roster, in the background. It exists so the
implementer starts its first spar exchange already holding the item's context,
rather than discovering a ruling or a reverted attempt halfway through an
argument. Its report lands at `notes/scout.md`, where step 3 points the
implementer.

Its brief names the item and asks for an inventory of everything outside the
item's own text that bears on resolving it:

- **bz.** Open and closed tickets touching the item: its symptom, its footprint,
  the decision it turns on. Each by ID, with what in it matters here.
- **Standing procedure.** The documented ways this project does the kind of
  thing the fix will do - how it adds a dependency, migrates a format, retires
  a flag, writes a test of this kind - and the enforcement rules (lints, text
  rules, checks wired into the build) that cover the footprint.
- **Standing decisions.** The contract, reference and decision documents that
  constrain the item or that the obvious fix would contradict, by path and
  section, with the ruling quoted where it is short.
- **History.** The commits behind the footprint's current shape, resolved to
  hashes, each with a line on why it matters: the commit that introduced the
  shape the item complains about, earlier attempts at the same fix, reverts,
  and any commit since the item was written that may have moved its premise.
- **Neighbours.** Other items in this session's list and entries in the
  standing findings documents ({{FINDING_DOCS}}) that share the footprint or
  the decision.

The brief also carries:

- **What this session already landed**, by commit hash, with the rulings
  carried forward from earlier items. The scout can read the history, but it
  cannot tell which of it is this session's, or what was ruled along the way.
- **The report instruction.** A Claude scout is told to write its whole report
  to `notes/scout.md`, to edit nothing else, and to reply with nothing but
  `Report written to notes/scout.md.` once it is (see A Claude agent writes its
  own report to disk). Any other scout is told to edit nothing, and the
  orchestrator writes its report to `notes/scout.md` from the run's final
  message.
- **An invitation to lateral findings.** Anything surprising it meets on the
  way goes in the report under its own heading.

It inventories; it does not rule. It says what exists, where, and why it bears
on the item, never what the fix should be. So the brief carries nothing of the
orchestrator's own view of the item - no suspected cause, no preferred shape, no
guess at what the fix touches. A scout handed a hypothesis inventories the
evidence for it, and the implementer then spars from a record that was steered
before it was written.

Where the scout runs through `review`:

{{SHARED_LAUNCH}}

Start the rolling flush (see Discipline) as the scout launches, if one is not
already running, and keep it going until the implementer reports.

### 3. Launch the implementer

One fresh implementer, per the roster, in the background. Its brief tells it to
run `orchestrate spar` and work under the document that prints. That procedure
is its whole method - the free rein, the codex gate, the standing rules - and
the brief adds only what the procedure leaves to whoever invokes it:

- **The item**, named by its source. It reads the item itself; do not restate
  one it can read.
- **The scout's report**, by path: `notes/scout.md`. Point at it rather than
  restating it, and say it is an inventory to verify like any other claim, not
  a ruling. It is a working file: the implementer leaves it out of the commit.
- **The contract and reference documents the item rides on**, named - the
  scout's standing decisions are the first place to look for them. The spar
  procedure binds the implementer to the ones named at invocation, and this
  brief is the invocation.
- **The spar partner's profile**, as settled with the user.
- **What earlier items landed** that it may build on and must not break, and
  the rulings already made that it may argue against but should not quietly
  reopen.
- **What the implementer is told** and **What the implementer owns**, below.

Where the implementer runs through `review`:

{{SHARED_LAUNCH}}

Hand it no second item mid-run. The spar procedure allows for items arriving
underway, but every item here gets a fresh implementer, and one that has already
argued its way through an item carries those positions into the next.

### 4. Confirm the landing

When the implementer reports, confirm that its commit is on the main branch and
that the report states the project's full unscoped gate green after its last
edit. The implementer ran that gate alone in the tree, so the orchestrator does
not re-run it. Then delete `notes/scout.md`.

An item whose report has no commit, or hedges on the gate, is not done. Launch a
fresh implementer on the same item, with what the report says about where it
stopped in the brief. The scout's report stays for it; there is no second scout.

Carry forward what the report says landed, what it reinterpreted, and what it
ruled, for the briefs of the items that follow.

### 5. Next

Back to step 1. The session runs until the list is worked or the user stops it.
When it ends, report what each item landed, by commit, and what remains, item
by item - an item from pasted notes included, since its outcome lives nowhere
else.

{{SHARED_SCOPE_CREEP}}

Do this while picking, at step 1, and make the removal then, before the scout
launches. The edit rides in the next implementer's commit, which takes the whole
tree but the scout's report. An item that reaches an implementer gets built: the
implementer is told to verify the premise, and "this is genuinely not
implemented" verifies.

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

## What the implementer owns

The implementer is alone in the tree, so everything that lands the item is its
own. Stated in every brief:

**The item's source.** When the work is done:

{{SHARED_ITEM_CLOSING}}

The spar procedure lets it reinterpret an item, and an item is closed or
rewritten against what was actually done and why, not against the claim it
originally made.

{{SHARED_FINDING_DISCIPLINE}}

**The commit.** It runs the project's formatter, then the project's full
unscoped gate, and nothing narrower as the final word, until green. Then one
commit for the item, on the main branch, with a substantive message: the code,
the source edits, any contract document it corrected under the spar procedure,
and whatever else is in the tree, the orchestrator's scope-creep removals
included - everything but `notes/scout.md`. A red tree is never committed: if
it cannot get the gate green, it stops uncommitted and says where it stands.

**bz.** It starts from the tickets the scout inventoried, and searches bz again
before filing anything. Its bz writes follow the closing rules above, after the
commit.

Its report names the commit, states the gate result, and lists every item it
closed, narrowed, filed or refused, and every bz ticket it touched.

## Writing the briefs

- **Scope the investigation, not the report.**
- **Invite lateral findings up front.** The scout reports them, and the
  implementer files them itself.
- **Name the question, not the method.** The spar procedure is the
  implementer's method; the five inventory questions are the scout's.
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
