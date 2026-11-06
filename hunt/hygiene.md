# mode

hygiene-hunt

# reference-docs

{{SHARED_HUNT_REFERENCE_DOCS}}

# purpose

The standing procedure for producing a hygiene reading of a codebase: the values
that have more than one owner, the channels that have more than one
implementation, the policy reinvented wherever it was needed, and what the code
assumes about the host it runs on. Its findings are small one at a time and
heavy in aggregate - an endpoint spelled in four places, a retry loop written
three ways - which is why they get a hunt of their own rather than a corner of
another one. Like the other modes it is the phase before something that lands
commits, and for these findings that is usually `orchestrate resolve waves`.

# posture-note

One line of it has to be read in this mode's terms, and say so when you state
the block. Preferring structural opportunities over micro-optimisations means
do not spend the hunt making a loop faster. It does not mean passing over a
small finding, because much of what this mode asks for is small on its own -
the aggregate is the structural problem, and a hunter that filters for
significance one finding at a time returns an empty report from a scope full of
them.

# brief

> Per scope:
>
> 1. **One value, one owner.** Values that are spelled at more than one site
>    instead of being defined once and read: environment variables, tunable
>    constants and thresholds, ports, endpoints and other addresses, filesystem
>    paths and root directories, timeouts and limits, exit codes and status
>    strings. For an environment variable, the copy that matters is the
>    resolution rule - which name wins, what the fallback is, what an empty
>    value means - because a second site restates that rule field by field and
>    the two then disagree about the same process. For any of them, check
>    whether the copies have already diverged; that turns the finding from a
>    prediction into a fact.
>
> 2. **Values nobody can find, change, or trust.** The same subject as above
>    from three other directions, and none of them is duplication. A knob
>    defined exactly once, but wherever it was first needed rather than
>    somewhere a person tuning this system would look - ask what the set of
>    tunables for this scope even is, and whether anything answers that
>    question. A value with no injection point, which forces every test that
>    touches it to accept whatever it says and to wait out whatever it means.
>    And configuration read at the moment of use rather than validated once at
>    startup, which turns a typo into a failure hours in, on the path that
>    happened to be exercised first, instead of a refusal at boot.
>
> 3. **One channel, one implementation.** Output and diagnostics written
>    directly where the project has a channel for them - writes to standard
>    output or standard error that should go through the logging or output
>    path, and operator-facing text assembled ad hoc at the site instead of by
>    the code that owns how this project talks to an operator. With it, the
>    quality of what goes through the channel: levels used inconsistently for
>    the same class of event, a line that omits the identifiers someone would
>    need to act on it, a line so long nobody reads it, and the places where
>    something significant happens and nothing is logged at all.
>
> 4. **Errors.** Failures swallowed where they should travel to a caller that
>    can decide; failures that do travel but shed the context that made them
>    actionable, so what reaches an operator names no subject; and the mirror
>    of swallowing - code that aborts the process on input some caller or
>    operator controls, where a refusal was owed instead.
>
> 5. **Policy invented per call site.** One rule implemented independently
>    wherever it was needed: retry and backoff, timeout budgets, cleanup on the
>    error path, how a value coming off the wire or out of storage is validated
>    and what an unrecognised one does.
>
> 6. **Ambient dependencies production logic should have been handed.** The
>    clock, randomness, identifier generation, the environment, the working
>    directory, reached directly from production logic, since that is usually
>    what makes tests need the environment in the first place.
>
> 7. **Shared state and locking whose safety is not structural.** Shared
>    mutable state in production code whose safety rests on the order calls
>    happen to be made in today rather than on anything structural, a lock held
>    across a suspension or a blocking call, an invariant maintained by two
>    writers who have never been introduced.
>
> 8. **Unbounded growth.** Resources that can grow without bound when
>    something upstream misbehaves.
>
> 9. **Secrets or personal data in diagnostic output.** Secrets or personal
>    data that reach logs or diagnostic output.
>
> 10. **Code that is no longer load-bearing.** Modules, functions, flags and
>    configuration keys that nothing reads; a switch that has had one value
>    since it was added; a script or tool superseded by what replaced it and
>    still sitting beside it; a compatibility path for a version nobody runs.
>    This is a hygiene question rather than a tidiness one, because dead code
>    is read as live by everyone who comes after: it gets maintained, ported
>    through refactors, cited as precedent, and counted as a site in every
>    finding above. Say what tells you it is dead, since the cost of being
>    wrong here is the one deletion nobody can undo by reading.
>
> 11. **Where production code assumes it runs, and what it assumes it may
>    touch.** Production code, including code that tests share with it.
>    {{SHARED_HOST_FOOTPRINT}}

Three things about how to read all of them:

{{SHARED_HUNT_READING}}
- **A value that must be duplicated is a finding with an answer, not a
  non-finding.** Where a cycle, a boundary or a deployment constraint forces a
  second copy, report it with that reason, and say what keeps the copies in
  step.

# filing

Findings are consolidated into two documents, however many hunters ran:

- `notes/hygiene.md` - everything the questions asked for, one entry per
  value, channel, policy, dead thing or host assumption, gathering every site
  that touches it.
  Where the entry names an enforcement rule the project could adopt, that goes
  in the entry rather than in a document of its own: a proposed gate belongs
  with the finding it mechanises, and separated from it, it becomes a wish
  list nobody can act on.
- `notes/bugs.md` - the defects the hunters turned up on the way. Question 4
  in particular surfaces real ones; a swallowed failure that is losing data
  right now is a defect, not hygiene, and belongs where the resolution loops
  will see it.

Two documents, not one per hunter and not one per scope. A scope is how the
reading was divided up, and it is not how the work divides - a value spelled in
four packages is one entry reported by four hunters, and filing it four times is
how it gets consolidated four ways. Deduplicate across the whole hunt.
