# scout

In this project the inventory also covers:

- **Contract and decision documents.** `decisions/` (the ADRs) and the root
  `CORRECTNESS.md` and `DEVIATIONS.md`, alongside `docs/` and `reference/`.
- **The reference implementation.** For a command cross-validated against
  osmium (`brokkr verify`), what `research/osmium-tool` and
  `research/libosmium` do, with the relevant code quoted.
- **Measurement baselines.** For an item that needs measuring, the recorded
  cells for exactly the commands involved, each with UUID, commit, host and
  wall, from `reference/performance.md`, `reference/performance-history.md`
  and `brokkr results`, or a statement that none exist. The scout may run
  read-only `brokkr results` and `brokkr sidecar`, and nothing that builds,
  tests or benchmarks.

# gate

- A change to a command cross-validated against osmium also runs the matching
  `brokkr verify <command>`.
- A change to direct-I/O or io_uring tests also runs
  `brokkr check --profile platform`.

Whoever runs the gate judges whether a change is one of these.

# implementer

A change to the CLI contract - output formats, exit codes, the staging and
scratch contract, as `reference/cli-reference.md` and `docs/cli/` document
them - also gets a CHANGELOG entry.

# measure

A change on a measured path is measured, under these rules:

- **A matched planet A/B.** Interleaved `--bench 1` cells, the phase split
  read, and the numbers recorded in `reference/performance.md` with commit and
  host.
- **A variant is measured uncommitted.** It stays as uncommitted edits and runs
  with `brokkr <cmd> --bench --force`, interleaved with clean-HEAD baseline
  cells. It is never committed in order to be measured. `--force` runs are not
  stored in `.brokkr/results.db`, so the implementer records the variant's
  numbers - from the run output or `brokkr sidecar dirty` - in
  `reference/performance.md` itself, against the baseline's commit and the
  host.
- **The host is quiet.** brokkr serialises every command across sessions, so
  there is no cross-session noise to guard against.
- **A 2 to 5 percent difference is not chased.** Report it and move on.

# settle-with-user

Also settle with the user, in the same exchange, and carry for the session:

- **The measured-path guard.** Whether a change on a measured path that costs
  more than noise on normal input may land, or comes back to the user for a
  decision instead.
