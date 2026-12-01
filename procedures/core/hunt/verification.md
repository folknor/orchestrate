# mode

verification-hunt

# purpose

The standing procedure for producing a verification reading of a codebase:
where the tests, the checks and the machinery that runs them give a misleading
account of what the code does, get in each other's way, or cost more every run
than they need to. Its findings are small one at a time and heavy in aggregate -
a test file nothing compiles, a check that quietly stopped checking, a fixture
that sleeps out a real timeout - which is why they get a hunt of their own
rather than a corner of another one. Like the other modes it is the phase before
something that lands commits, and for these findings that is usually
`orchestrate resolve waves`.

# reference-docs

{{SHARED_HUNT_REFERENCE_DOCS}}

# posture-note

One line of it has to be read in this mode's terms, and say so when you state
the block. Preferring structural opportunities over micro-optimisations means
do not spend the hunt making a loop faster. It does not mean passing over a
small finding: a never-compiled test file or a generated file rewritten for
nothing is small on its own, and a hunter that filters for significance one
finding at a time returns an empty report from a scope full of them. Nor does
it mean passing over a recurring cost because it is only seconds - the check
pays it on every run.

# brief

> Per scope:
>
> 1. **Tests that prove nothing.** Two shapes. Tests that depend on the
>    environment they run in rather than on anything this repository builds -
>    utilities that happen to be installed, a language runtime, the host's
>    shell, the network, the wall clock, one developer's directory layout - or
>    that assert something about a development environment which production
>    does not share. And tests that cannot fail: an assertion both of whose
>    sides come from the same place, a setup step that silently does nothing, a
>    test that names a configuration it is not actually running under. A test
>    that cannot fail is worse than no test, because it reads as coverage.
>
> 2. **Guards and claims that have stopped holding.** Checks that fail open:
>    anything keyed on a name - a path, a pattern, an environment variable, an
>    entry in a list - that becomes a silent no-op when the name stops matching
>    what it was written for, and reports nothing when it does. And claims
>    nothing enforces: invariants asserted in comments, in durable
>    documentation, or in a commit message, where nothing in the build would
>    notice them becoming false. Say which of those are checkable, and which
>    are false today. Documentation that restates a list the code generates is
>    the same finding in another medium.
>
> 3. **The test suite as a system.** Question 1 asks whether one test proves
>    anything; this one asks what the tests do to each other and to the time
>    it takes to run them. State that is process-wide and shared by every test
>    in the binary: environment variable writes, global loggers and runtimes
>    that the first caller configures for everyone after it, singletons a
>    later test cannot reset. That kind of state is sound while each test owns
>    its process and stops being sound the day the tests are merged. Tests
>    that sleep out real timeouts, leases and poll intervals where a paused or
>    injected clock would step past them. Harness and binary layout that makes
>    a focused run start every test binary in the package. Test files that
>    the build never compiles, because discovery is off and nothing declares
>    them, which no coverage report notices. Fixtures that leak a handle, a
>    subscription or a child process into the next test. And anything that
>    makes the build itself redo work for nothing, such as a generated file
>    rewritten with identical bytes and a new mtime, or a check whose cost
>    grows faster than the tree. With it, tests that need another binary this
>    project builds and get it by invoking the build tool themselves, often
>    under a different profile, configuration or feature set from the one
>    the standard check builds in. That means a second full build per run, a
>    test exercising an artifact other than the one the check produced, and
>    contention over the build directory with the run that started it. Say
>    how the test should find the binary the standard build already made.
>    Say what each one costs per run where you can, since the cost is what
>    the fix gets weighed against.
>
> 4. **What the tests reach that they should have been handed.** The ambient
>    dependencies that tests, fixtures and harnesses reach directly - the
>    clock, randomness, identifier generation, the environment, the working
>    directory. The same dependencies reached directly from production logic
>    that should have been handed them, which forces every test of that logic
>    to depend on its surroundings. And production values with no injection
>    point, which force every test that touches them to accept whatever they
>    say and to wait out whatever they mean. Shared mutable state in the test
>    machinery: state whose safety rests on the order calls happen to be made
>    in today rather than on anything structural, a lock held across a
>    suspension or a blocking call, an invariant maintained by two writers who
>    have never been introduced. And test-only shortcuts that production code
>    can still reach.
>
> 5. **Where the tests assume they run, and what they assume they may
>    touch.** Tests, fixtures, harnesses and the build and check machinery,
>    including production code whose behaviour their results depend on.
>    {{SHARED_HOST_FOOTPRINT}}

Two things about how to read all of them:

{{SHARED_HUNT_READING}}

# filing

Findings are consolidated into two documents, however many hunters ran:

- `notes/verification.md` - everything the questions asked for, one entry per
  test, guard, claim, fixture, harness or build mechanism, gathering every site
  that touches it.
  Where the entry names an enforcement rule the project could adopt, that goes
  in the entry rather than in a document of its own: a proposed gate belongs
  with the finding it mechanises, and separated from it, it becomes a wish
  list nobody can act on.
- `notes/bugs.md` - the defects the hunters turned up on the way. A test that
  cannot fail often stands in front of one: the behaviour it claims to cover
  is wrong, and nothing noticed.

Two documents, not one per hunter and not one per scope. A scope is how the
reading was divided up, and it is not how the work divides - a harness helper
used by four packages is one entry reported by four hunters, and filing it four
times is how it gets fixed four ways. Deduplicate across the whole hunt.
