# The swarm resolution loop

Work an item list down to landed commits the way the spar loop does - a scout,
then an implementer under the spar procedure, or a link implementer for an item
easy and mechanical on its face - with several items in flight at once over
disjoint footprints.

{{SHARED_PREAMBLE}}

## The base procedure

Run `orchestrate resolve spar` and work under the document it prints. It is
this loop's base: its roles, roster, steps, briefs, launch descriptions,
accounting, queue, rulings ledger, chains and selection rules all hold here.
This document states only what changes when items run side by side, and where
the two disagree, this document wins.

## Agents in flight is the user's input

In the exchange that settles the spar loop's roster, ask the user how many
agents may be in flight at once, of any mix of roles, propose a number from what
the list holds, and carry the answer for the session. A session may change it
later only when the user says so. An accountant counts against it like any
other agent.

## Items run side by side

The spar loop runs one item at a time. Here several do, under one rule: items
run at once only where their footprints are disjoint. The orchestrator judges an
item's footprint at step 1, on the item's face, as it judges everything about
an item. An item whose footprint overlaps one in flight, or one whose work
waits to be committed, is held until that one lands, and the next item that
fits goes instead. A chain holds its footprint from its first link to its green
agent.

Step 1 therefore repeats while there is room: whenever an agent reports and the
in-flight count drops below the user's number, pick and launch the next item
that fits, and go on confirming landings as reports arrive.

## What other agents own goes in every brief

Every brief that edits the tree - implementer, link implementer, green agent -
carries one part beyond the spar loop's list:

- **What the other agents own right now**: the footprint of every other item in
  flight, and the paths of every item whose work waits to be committed, as an
  exclusion list. Not a list of what this agent may touch: an agent handed an
  allow-list stops at the first file its item needs that nobody named.

And **What a parallel agent is told**, below, verbatim, beside What the
implementer owns or What a link implementer is told.

### What a parallel agent is told

This replaces anything else in your brief that says you are alone in the tree
or that your commit takes whatever else is in it. Other agents work in this tree
at the same time as you, each on its own item. The paths your brief lists as
theirs are theirs: do not edit them. If your item
turns out to need one, stop and say so in your report rather than reaching into
it.

Commit only the paths you changed, adding each by its path - never `git add -A`
or `git add .`. A findings document, a bz-tracked note or any other file that
several agents edit is shared: make your own edits to it last, and if its diff
holds hunks that are not yours, leave it out of your commit and list your edits
to it in your report. Where you file into a numbered findings document, use the
IDs your brief hands you, since two agents picking the next free ID at once pick
the same one.

A gate failure in a file you did not touch is another agent's work in flight,
not yours to fix. Run the gate again; if it stays red only in others' files,
stop uncommitted and list in your report every path you would have committed
and the gate result as it stood. That is a finished item, not a failed one: the
orchestrator commits it once the tree settles.

## Landing, in a shared tree

The spar loop's step 4 confirms a commit whose implementer ran the full gate
alone in the tree. Here no agent is alone, so landing works like this:

- **A report with a commit and a green gate** is confirmed as the spar loop
  confirms it.
- **A report that stopped uncommitted with the gate red only in others' files**
  is a waiting item. Its paths join the exclusion list of every later brief
  until it lands.
- **Waiting items land when the tree settles.** Once the work in flight has
  reported, the orchestrator runs the project's formatter and its full unscoped
  gate once, and if it is green, commits each waiting item by its own paths, one
  commit per item, with the message its report supports. A red gate there is
  traced to its item by the paths it names, and that item goes to a fresh green
  agent with the gate output in its brief.
- **Shared-file hunks land last.** The edits agents left out of their commits -
  findings documents, notes, the scope-creep removals and the accountant's
  filings, which in the spar loop ride in the next implementer's commit - the
  orchestrator lands in the last commit of a batch, whose message says which
  entries each closes, narrows or files.
- **A numbered findings document gets ID ranges.** Where agents may file into
  one, the orchestrator hands each brief a small consecutive range, carved from
  the next free ID onward.

These are the only commits the orchestrator makes, and the settling gate is the
only one it runs.

## Chains, in a shared tree

A chain's links may still leave the tree broken and uncommitted for the next
link, as the spar loop allows, but only inside the chain's own footprint, and
other items go on running beside it rather than waiting for it. Another agent
whose gate goes red in the chain's files meets exactly the rule above: it stops
uncommitted, and its item lands once the chain's green agent has committed and
the tree settles. The chain's green agent commits the chain's paths alone, by
path, not whatever is uncommitted in the tree.

{{SHARED_CONSTRAINTS}}
