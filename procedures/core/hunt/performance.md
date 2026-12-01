# mode

performance-hunt

# purpose

The standing procedure for producing a performance reading of a codebase: where
the time goes on the paths that are paid most often, why the current structure
makes them pay it, and what end-to-end redesign would stop them paying it. Its
quarry is structural - stage seams, intermediate materialization, work redone
per iteration that could be done once, ownership handed off serially where it
could be shared - rather than the instruction-level tuning a profiler points at
first. Like the other modes it is the phase before something that lands
commits, and since its strongest findings are rewrites that only a benchmark
can settle, that is usually `orchestrate resolve spar` or
`orchestrate resolve spec`, with the local changes going to
`orchestrate resolve waves`.

# reference-docs

{{SHARED_HUNT_CODE_ONLY}}

# posture-note

This mode adds to the block, and the additions are stated with it, verbatim in
substance:

- This is NOT primarily a generic cleanup or API exercise. A generalization
  that becomes obvious on the way is a follow-up, framed as "afterwards, if
  this works", never a constraint on the redesign.
- Focus on opportunities that could materially improve real throughput.
- Be explicit about which ideas are full coherent rewrites and which are local
  changes.
- Do not center the analysis on environment variables, benchmark knobs or
  temporary routing switches, and do not propose gated experiment scaffolding
  as the default way forward. An experiment is the full intrusive change,
  benchmarked, then kept or reverted - not a tiny gated probe.
- Correctness means the project's observable contract, and only that. If the
  contract still holds, a change is legal no matter what internal shape it
  breaks. Name the contract in the template - the one or two sentences about
  the project are where it goes - because a hunter that does not know what is
  observable treats every internal behaviour as sacred.
- Be opinionated. Prefer strong hypotheses over exhaustive lists.

One of the template's rules gives way in this mode: the template does say what
each major finding must explain - the bottleneck, why the current structure
causes it, what the stronger end-to-end redesign looks like, what makes it
plausibly high-payoff, and what risks it carries - and asks for
high-conviction architectural rewrites to be kept apart from medium-value
local changes. That is not a taxonomy to fill: a performance claim without its
mechanism and its risk cannot be weighed against the rewrite it asks for.

# brief

> Find the biggest remaining performance opportunities for this scope
> specifically. Read the code deeply, along with the internal APIs it could be
> taking advantage of and is not. Prioritize what removes structural
> bottlenecks, stage seams, intermediate materialization, and serialized
> ownership or handoffs. For each major opportunity, explain what the
> bottleneck is, why the current structure causes it, what the stronger
> end-to-end redesign would look like, what makes it plausibly high-payoff, and
> what risks it carries. Distinguish clearly between high-conviction
> architectural rewrites and medium-value local changes. If the right move is a
> big rewrite, say so directly.

What makes this mode work is the scope fill, and in this mode it is more than
a location. Each `[$SCOPE]` names its subject - the subsystem and the
functions, types and paths it covers - and then a goal that settles four
things for the hunter:

- **The cost to optimize for, and its multiplier.** Which path is hot, and how
  often it is paid: once per instruction per iteration, once per variation of
  a sweep, once per load before any work starts. A cost multiplied into the
  billions and a cost paid once are different hunts, and the hunter must know
  which one it is on.
- **What is amortized and NOT the goal.** The work that runs once and is
  repaid over the run - a compile, a parse, a setup - named so the hunter does
  not spend the reading speeding it up. Where the amortized stage shapes the
  hot one, say that its output is the target, not its own speed.
- **What stays and what is not sacred.** The part of the observable contract
  this scope delivers stays exactly. The representation, algorithm, data
  structure or strategy that delivers it is NOT sacred, and the fill says so
  by name.
- **What the hunter owns, and what belongs to its siblings.** The seam this
  scope is answerable for, and which neighbouring costs are another scope's.
  Cut the scopes along the hot path's stages, not only along the crates, so
  that every stage of it has exactly one owner and no two hunters report the
  same cost. Where two scopes meet at a seam - a stage that shapes what the
  next one runs - tell the hunter to propose what the other side should want,
  and to flag the change on the other side that would unlock it.

Out-of-scope inputs are named as out of scope - a network path when the data
is assumed cached, a writer the hot path never touches - so the hunter does not
spend the reading there.

# filing

Findings are consolidated into two documents, however many hunters ran:

- `notes/performance.md` - one entry per bottleneck, carrying the hunter's
  account of it whole: the mechanism, why the structure causes it, the
  redesign, the payoff and the risks, and whether the hunter called it a
  rewrite or a local change. Where two hunters proposed different redesigns
  for the same bottleneck, the entry records both; picking one is the
  resolution loop's benchmark, not the filing's.
- `notes/bugs.md` - the defects the hunters turned up on the way. A hot path
  read this closely often shows behaviour that is wrong as well as slow, and
  those land before any rewrite does, since a rewrite would otherwise have to
  decide whether to preserve them.

Two documents, not one per hunter and not one per scope. A scope is how the
reading was divided up, and it is not how the work divides: a redesign that
removes a seam between two stages is one entry, even when the hunters on each
side of the seam each reported their half of it. Deduplicate across the whole
hunt.
