# scout

In this project the inventory also covers:

- **Contract and decision documents.** Wherever this project keeps its binding
  rulings - today the root `AGENTS.md` (the oracle discipline, "either it is
  explicit, or it is not set", the env-var rule, the key conventions), and any
  decision folder or contract document it gains - alongside `docs/` and
  `reference/`. Each ruling the footprint touches is named by document and
  section, with why it bears here, not restated.
- **The public API.** For every type and function in the footprint: whether it
  is public from `lib.rs`, and whether `docs/guide/install.md`,
  `reference/cli.md` or `reference/corpus.md` name it as library surface of the
  published crate.
- **External standing decisions, where the footprint touches them.** The
  Shortbread 1.0 schema: the vendored spec fixture, z14 top zoom, published as
  "all 26 layers, z0-z14". Anything serialized into the ocean artifact key,
  governed by `OCEAN_POLICY_VERSION`. The committed corpus baseline and its
  contract. Each by where it is declared and recorded.
- **Reference implementations.** For anything touching `geometry/overlay/` or
  the integer polygon path: what `research/iOverlay` and `research/i_float`,
  `i_shape`, `i_tree` and `i_key_sort` do, with the relevant code quoted - the
  in-tree engine was ported from them, and i_overlay is its differential
  oracle. For anything touching what pbfhogg injects into the PBF:
  `research/pbfhogg`. For profile and layer items: the vendored Shortbread
  spec, and how `research/planetiler` (its Shortbread profile),
  `research/tilemaker` and `research/tippecanoe` handle the same tags or
  mechanism, with code quoted.
- **Measurement baselines.** For an item on a measured path, the recorded cells
  for exactly the commands involved, each with UUID, commit, host and wall,
  from `reference/performance.md` and `brokkr results`, plus the sidecar phase
  and counter readings that bear on it, or a statement that none exist. The
  scout may run read-only `brokkr results` and `brokkr sidecar`, and nothing
  that builds, tests or benchmarks.

# bz-scope

Also search the trackers of brokkr, pbfhogg and nidhogg.

# implementer

- A change to the library surface `docs/guide/install.md`, `reference/cli.md`
  or `reference/corpus.md` documents updates those documents and gets a
  CHANGELOG entry.
- A change to anything serialized into the ocean artifact key bumps
  `OCEAN_POLICY_VERSION` and rebuilds the artifact, which forces a corpus
  rotation.
- A change to output or to the provenance contract rotates the committed corpus
  baseline in the landing commit, or the corpus check refuses.
