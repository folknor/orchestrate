# formatter

`brokkr fmt`

# full-gate

`brokkr check --gate`

# scout

In this project the inventory also covers:

- **Contract and decision documents.** `decisions/` (the ADRs) and the root
  `CORRECTNESS.md` and `DEVIATIONS.md`, alongside `docs/` and `reference/`.
- **The reference implementation.** For a command cross-validated against
  osmium (`brokkr run verify`), what `research/osmium-tool` and
  `research/libosmium` do, with the relevant code quoted.
- **Measurement baselines.** For an item that needs measuring, the recorded
  cells for exactly the commands involved, each with UUID, commit, host and
  wall, from each command's file under `reference/performance/` (History
  section included) and `brokkr results`, or a statement that none exist. The
  scout may run read-only `brokkr results` and `brokkr sidecar`, and nothing
  that builds, tests or benchmarks.

# gate

- A change to a command cross-validated against osmium also runs the matching
  `brokkr run verify <check>`, on a dataset no larger than germany.

Whoever runs the gate judges whether a change is one of these.

# implementer

A change to the CLI contract - output formats, exit codes, the staging and
scratch contract, as `docs/cli/` documents them - also gets a CHANGELOG entry.

# measure

A change on a measured path is measured, under the project's benchmarking
rules, which the implementer already inherits. What they come to here:

- **A matched A/B on the smallest dataset that answers the question.**
  Interleaved `brokkr bench --iterations 1 NAME` cells, medians compared, the
  phase split read with `brokkr sidecar <uuid> --human`. A sweep across many
  commands, or more than about ten planet cells, needs the user's go-ahead.
- **A recorded negative result is a ruling.** History and the command's file
  under `reference/performance/` are searched for an earlier attempt first.
- **A variant is measured uncommitted.** It stays as uncommitted edits; it is
  never committed in order to be measured. A dirty-tree run is stored but
  marked dirty and excluded from comparisons, so the implementer records the
  variant's numbers, with their UUIDs, against the baseline's commit and host.
- **Every cell is recorded**, with its conclusion, in the command's file under
  `reference/performance/`.
- **The host is quiet.** brokkr serialises every command across sessions, so
  there is no cross-session noise to guard against.
- **A 2 to 3 percent regression is not chased** where the change has other
  benefits. Report it and move on.

# settle-with-user

Also settle with the user, in the same exchange, and carry for the session:

- **The measured-path guard.** Whether a change on a measured path that costs
  more than noise on normal input may land, or comes back to the user for a
  decision instead.
