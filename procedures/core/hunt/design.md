# mode

design-hunt

# filing

Findings are consolidated into exactly three documents, however many hunters
ran:

- `notes/consolidations.md` - one decision answered in more than one place. The
  unit of an entry is the question, not the site: every site that answers it
  belongs to the one entry, along with where its single owner should live.
- `notes/structural.md` - shape and placement. The axes that should be types,
  and the moves, splits and rewrites, each with the payoff it buys.
- `notes/bugs.md` - the defects the hunters turned up on the way. They are not
  what you asked for, which is exactly why you invited them; they are also the
  findings a resolution loop can land immediately.

Three documents, not one per hunter and not one per scope. A scope is how the
reading was divided up, and it is not how the work divides. A consolidation
spanning four scopes is one entry, and four hunters each reporting one end of it
are still one entry. Deduplicate across the whole hunt, not within a wave.

# purpose

The standing procedure for producing a structural reading of a codebase: where a
domain fact travels as a loose primitive, where one decision is answered
independently in several places, and where code would be better off living
somewhere else. Like the bug hunt it is a phase before something that lands
commits - `orchestrate resolve waves` for the findings that round down to
fixes, `orchestrate resolve spar`, `orchestrate resolve spec` or
`orchestrate spar` for the ones that are a rewrite - and all of those start
from a document saying what should change and where.

# reference-docs

{{SHARED_HUNT_CODE_ONLY}}

One piece of history is the exception, and it is the one the brief below
names: commits where the repo has already made the move being asked for. Those
are a worked example of the target shape rather than an argument for the
current one, so they are named in the template and the hunter reads them.

# posture-note

This is the mode the block was written for, and it is the one where it gets
quietly ignored: a hunter that has just read a subsystem knows the argument for
the current shape better than anyone, and the block is what stops that becoming
a reason to leave it alone.

# brief

> Three things, per scope:
>
> 1. **Axes that should be types.** Domain facts travelling as a primitive - a
>    string, an integer, a float, a bool, a bare tuple, a loosely keyed map -
>    where a type would make the wrong value impossible to construct, impossible
>    to swap with a sibling of the same primitive, or impossible to mint without
>    saying where it came from. Also failures that reach an operator or a machine
>    caller only as prose, where a typed outcome would let a caller branch.
>
> 2. **Decisions made in more than one place.** Sites that each answer the same
>    domain question independently - whether something is allowed, how it is
>    classified, what unit or currency applies, whether something is proven or
>    gone, which status an outcome maps to. The answers agree today only because
>    someone kept them in step, and nothing would catch them drifting. Name the
>    question, every site answering it, whether they already disagree, and where
>    the single owner should live.
>
> 3. **Structure.** A critical review of how the scope is organised and what
>    moving code around would buy long term: boundaries that do not follow the
>    real seams, files doing several unrelated jobs, types owned by the wrong
>    crate, dependency edges pointing the wrong way, state split from the
>    behaviour acting on it, test layouts mirroring an accident rather than the
>    design.

Two distinctions do the work, and leaving them out is what turns this hunt into
a list of duplicated helpers:

- **Duplicated code is not the quarry; a duplicated decision is.** Two identical
  helpers are harmless. Two places that independently decide the same thing are
  not, however little code each one is.
- **A deliberate re-check of one answer is not a duplicate.** Verifying the same
  value at every chokepoint is one answer confirmed twice, not two answers made
  up separately. Two copies held in step by a pairwise-agreement test, though,
  are a finding: the copies are still there, and the test catches only the drift
  it happens to exercise.

Questions 2 and 3 overlap - a scattered decision often exists because the
structure offers it no home - and they stay separate questions anyway. One asks
whether an answer is made in one place; the other asks whether code is in the
right place.

If the repo has already made this move somewhere, name those commits and tell
the hunter to read them. A worked example of the change you are asking for beats
any description of it.
