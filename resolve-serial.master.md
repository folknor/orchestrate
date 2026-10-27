# The serial resolution loop

Work the findings documents down to landed commits, one item at a time: a single
implementer working under the spar procedure, with a codex partner as the
consensus gate on every substantive decision, then one commit per item.

{{SHARED_PREAMBLE}}

## Project variables

| Token | Meaning | Example |
|---|---|---|
| `{{FINDING_DOCS}}` | The documents this loop consumes, which a hunt filed | `notes/consolidations.md`, `notes/structural.md`, `notes/hygiene.md`, `notes/verification.md`, `notes/bugs.md` |

{{SHARED_GATE_NOTE}}

## Where this loop sits

`orchestrate resolve full` and `orchestrate resolve light` work the same
documents, and both put their depth behind the fix: a cold review every round,
or a reconciler, a reviewer and a green agent every wave. This loop puts it in
front. Its implementer may not act on a substantive decision until that
decision has survived an argument with codex, so nothing stands behind it - no
reviewer, no reconciler, no adjudicator, no green agent. Nothing runs beside it
either, so the tree is never red from someone else's work, and the implementer
runs the gate itself.

That makes it the loop for the findings a wave handles worst: the large
carve-ups, the rewrites, and the entries whose fix is a decision before it is
an edit.

## Roles

| Role | Who | Runs |
|---|---|---|
| Orchestrator | Main session | The formatter, the commits, the findings documents and bz |
| Implementer | One fresh agent per item, background | Anything `orchestrate spar` allows, within the limits in What the implementer may not do |
| Spar partner | A codex session the implementer launches and argues with | Nothing. Reads the tree and argues |

The spar partner is the implementer's, not the orchestrator's. The orchestrator
never launches it, never messages it and never reads its sessions. Its worth is
that it arrives cold to every argument, and an orchestrator steering it would
spend the gate without passing through it.

{{SHARED_FORK_BAN}}

## The documents come first

{{SHARED_DOCS_FIRST}}

## The roster is the user's input, not the orchestrator's choice

{{SHARED_ROSTER}}

Ask once, at the start, after the documents are read, and before the first
item. Two roles carry a constraint the answer has to meet:

- **The implementer must be able to launch `review` itself**, because its spar
  partner is its own to run. A harness subagent can, and so can Claude through
  `review`, which ignores the sandbox. A codex implementer cannot: its sandbox
  is network-isolated, so it could do the work and never reach its partner. An
  implementer run through `review` takes a workspace-write profile and launches
  as `echo '<brief>' | review -p <profile> --provider <provider>`.
- **The spar partner is codex, and only its profile is the user's to pick.** The
  spar procedure exists to put a different model against the one doing the
  work, so the provider is fixed. The profile is a read-only one from what
  `review config` lists. The implementer runs in the background and has no way
  to ask the user, so the orchestrator settles the partner's profile with the
  user here, alongside the implementer's, and passes it in every brief.

{{SHARED_REVIEW}}

## Findings per implementer is the user's input

After the documents are read, ask the user how many findings each implementer is
handed, propose a number from what the documents hold, and carry the answer for
the session. A session may change it later only when the user says so. More
than one is legitimate when the findings are one piece of work - a shared
footprint, or one decision that settles several entries - and the implementer
still works each to its own outcome.

## The item

An item is the finding, or the findings, one implementer is handed. Items run
one after another, never two at once: the implementer has the tree to itself,
and that is what lets it run the gate and lets the loop drop every stage that
exists to cope with parallel work.

### 1. Pick

Pick the next item per Selection rules, at the confirmed count, and screen it
for scope creep (see below).

### 2. Launch the implementer

One fresh implementer, per the roster, in the background. Its brief tells it to
run `orchestrate spar` and work under the document that prints. That procedure
is its whole method - the free rein, the codex gate, the standing rules - and
the brief adds only what the procedure leaves to whoever invokes it:

- **The item.** Which document and which entries, by heading. It reads the
  entries itself; do not restate them.
- **The contract and reference documents the item rides on**, named. The spar
  procedure binds the implementer to the ones named at invocation, and this
  brief is the invocation.
- **The spar partner's profile**, as settled with the user.
- **What earlier items landed** that it may build on and must not break, and
  the rulings already made that it may argue against but should not quietly
  reopen.
- **What the implementer is told** and **What the implementer may not do**,
  below.

Where the implementer runs through `review`:

{{SHARED_LAUNCH}}

Hand it no second item mid-run. The spar procedure allows for items arriving
underway, but every item here gets a fresh implementer, and one that has already
argued its way through an item carries those positions into the next.

### 3. Update the documents yourself

When the implementer has reported, the orchestrator - not an agent - edits the
findings documents ({{FINDING_DOCS}}):

{{SHARED_DOC_UPKEEP}}

The implementer is free to reinterpret an item, and the spar procedure tells it
to say so when it does. Close or rewrite the entry against what was actually
done and why, not against the claim it originally made.

### 4. Format and commit

The orchestrator runs the project's formatter, then commits: one commit per
item, substantive message, on the main branch. A contract document the
implementer corrected under the spar procedure rides in the same commit, and
the message says so.

The implementer ran the project's full unscoped gate, alone in the tree, so the
orchestrator does not re-run it. The one exception is a report that does not
state that gate green after the implementer's last edit, or hedges on it. That
item is not done and is not committed: launch a fresh implementer on the same
item, with the red gate and whatever the report says about it in the brief.

Then, for every finding the item closed or narrowed that cites a bz ticket, the
orchestrator updates that ticket - closed, commented on or rewritten as the
landing warrants. Each `bz` write records the cwd's HEAD, which is now the
item's commit.

### 5. Next

Back to step 1. The session runs until the documents are empty or the user stops
it.

{{SHARED_SCOPE_CREEP}}

Do this while picking, at step 1, and do the removal at step 3 with the rest of
the document editing. An entry that reaches an implementer gets built: the
implementer is told to verify the premise, and "this is genuinely not
implemented" verifies.

## Selection rules

- **Do not shy away from complex findings.** This loop exists for them. Stay
  away from ones that look worthless or low-value on their face, and do not dig
  to find out - a finding that needs investigation before you can tell whether
  it is worth doing is one you take or leave on its face.
- **Prefer finishing entries to covering ground.** A closed entry is worth more
  than two narrowed ones.
- **Take a prerequisite first.** Where one entry's fix is the ground another
  stands on - the owner a consolidation moves sites onto, the boundary a split
  draws - it goes first, so the later implementer builds on it rather than
  around it.

## What the implementer is told

{{SHARED_PREMISE}}

## What the implementer may not do

The spar procedure grants total freedom inside its own two constraints. These
are the caller's, stated in every brief, and they bound that freedom the same
way:

- Never commit. The item's commit is the orchestrator's.
- Never edit a bz ticket. A finding that belongs in another project goes in the
  report, and the orchestrator files it.
- Never add, close or reword a finding in the findings documents. That is the
  orchestrator's. The exception is whatever edit the gate demands in one of
  them - a lint hit, a header, a typo.
- Run the project's full unscoped gate after the last edit, and nothing
  narrower as the final word, and report the result.

## Writing the briefs

- **Scope the investigation, not the report.**
- **Invite lateral findings up front**, and file them at step 3.
- **Name the question, not the method.** The spar procedure is the method.
- {{SHARED_INSTRUCTION_FILES}}
- **Pass what it cannot see, and nothing else.** The implementer reads the entry
  and the spar procedure itself.

## Discipline

{{SHARED_FINDING_DISCIPLINE}}
- **Keep a rolling `orchestrate flush 3300` in the background** to hold the
  prompt cache alive while an implementer works, and restart it when it exits.
  An item under the spar procedure can run for hours. Every flush call sets the
  same `run_in_background: true` and `timeout: 18000000` as a `review` call,
  because the harness default would kill a `flush 3300` before it exits.
- **Mid-flight diagnostics are never findings.**
  {{SHARED_STALE_DIAGNOSTICS}}

{{SHARED_BASH_TIMEOUT}}

{{SHARED_REPORT_FILE}}

{{SHARED_CONSTRAINTS}}
