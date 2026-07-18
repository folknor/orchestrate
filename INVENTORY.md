# orchestrate.md inventory & divergence analysis

Generated 2026-07-18. Scope: `reference/orchestrate.md` across every project under
`/home/folk/Programs`.

## Canonical copies (10)

One per top-level project. These are the real, hand-edited copies - the drift set.

| Project | Bytes | `##`/`###` headings | Has `### 3b. Commit the spec` | Launch mechanism | Profiles | Implement model |
|---|---|---|---|---|---|---|
| jaerlogg | 25498 | 17 | yes | `review` | deep/build | gpt-5.6-terra |
| ratatoskr | 24857 | 16 | yes | `review` | **read/write** | **gpt-5.6-sol** |
| elivagar | 23464 | 16 | yes | `review` | deep/build | gpt-5.6-terra |
| piners | 23052 | 16 | yes | `review` | deep/build | gpt-5.6-terra |
| pbfhogg | 22870 | 16 | no | `review` | deep/build | gpt-5.6-terra |
| pine-tools | 22423 | 15 | no | **`scripts/codex-*.py`** | n/a | **gpt-5.5** |
| bifrost | 21968 | 15 | no | `review` | **read/write** | **gpt-5.6-sol** |
| broadarrow | 21926 | 15 | no | `review` | deep/build | gpt-5.6-terra |
| PRs | 21637 | 15 | no | **`scripts/codex-*.py`** | n/a | **gpt-5.5** |
| mogwai | 21218 | 15 | no | `review` | deep/build | **gpt-5.6-sol** |

All 10 share the same document: `# The spec-loop orchestration workflow`, same
Roles → Input → Per item (7 steps) → Waiting discipline → harness-bug → Telemetry
spine. The project's own name appears 0 times in 9 of 10 (once, incidentally, in
ratatoskr). This is one project-agnostic document that has drifted, not ten
documents.

## Non-canonical hits (ignored)

These are copies of the above, not independent sources; do not treat as merge targets:

- `*/research/*/reference/orchestrate.md` - vendored copies of one project inside
  another (e.g. `mogwai/research/piners/…`, `broadarrow/research/mogwai/…`).
- `piners/.brokkr/baseline-*/…` and `piners/.brokkr/piners-baseline-src/…` - brokkr
  baselines.
- `.brokkr-worktree-*/reference/orchestrate.md` - transient git worktrees
  (elivagar, pbfhogg).
- `sæhrimnir` has **no** canonical copy of its own - only a vendored
  `research/bifrost` one.

## Axes of divergence

Ranked roughly by how load-bearing the difference is.

### A. Launch mechanism - `review` vs legacy scripts (the big split)
- **8 projects** use the `review` tool (`.review.toml`, archetype + profile).
- **2 projects** (pine-tools, PRs) still use `scripts/codex-review.py` /
  `codex-implement.py` wrapping `codex exec` at `gpt-5.5`.
- elivagar's own copy records the migration: "It replaced `scripts/codex-*.py` on
  2026-07-14." → **`review` is the newer canonical mechanism; pine-tools & PRs are
  un-migrated.** Master uses `review`.

### B. Profile names - `deep`/`build` vs `read`/`write`
- Majority + newest edits: `deep`/`build` (6 projects).
- `read`/`write` (ratatoskr, bifrost). → Master uses **`deep`/`build`**.

### C. Implement model - `gpt-5.6-terra` vs `gpt-5.6-sol`
- `gpt-5.6-terra` @ medium (5), `gpt-5.6-sol` @ medium (3). Critique is
  `gpt-5.6-sol` @ xhigh everywhere on `review`. → Master uses **terra** for
  implement, **sol** for critique.

### D. FORK 1 - the spec's git lifecycle (`### 3b. Commit the spec`)
Two genuinely different methodologies, not richness:
- **Track-and-recover** (jaerlogg, ratatoskr, elivagar, piners): spec is committed
  as a standalone markdown commit at 3b, then `git rm`-ed inside the step-7 landing
  commit. Rationale: an untracked spec is unrecoverable if an implementer deletes
  it - and a step-4 codex run has done exactly that.
- **Never-track** (broadarrow, mogwai, bifrost, pbfhogg, pine-tools, PRs): no 3b;
  step 7 just "Delete the spec document."
- **RULED (2026-07-18): keep 3b.** The more developed, safer variant; strictly
  supersets never-track. In the master.

### E. FORK 2 - item-source doc & completion convention
- **Delete-on-done** (most): `TODO.md`; "completed items are removed entirely,
  never marked done."
- **Keep-`[x]` ledger** (jaerlogg): `BACKLOG.md`/`TODO.md`; "marked `[x]` and KEPT,
  with a note … they are ledgers, not queues."
- **TODO + investigations/gotchas** (pine-tools): removed from `TODO.md`; record
  lives in `git log`, `investigations/`, `gotchas/`.
- **RULED (2026-07-18): delete-on-done is canonical.** Baked into the master
  (step 6 prompt: "completed items are removed entirely, never marked done"). The
  keep-`[x]` ledger variant (jaerlogg) and TODO+investigations/gotchas variant
  (pine-tools) are dropped. Only `{{ITEM_SOURCE}}` (which file) stays a variable;
  the completion convention no longer does.

### F. Project-specific values (parameterized in master)
| Variable | Values seen |
|---|---|
| Flush script path | `scripts/prevent-harness-bug.sh` (most), `devtools/…` (jaerlogg), `bash scripts/…` (ratatoskr) - **kept as `{{FLUSH_SCRIPT}}`** (exact path, must substitute) |
| Extra step-7 gates | ratatoskr: `brokkr service-test` / `sync-bench`; pine-tools: TV-parity notes - **kept as `{{EXTRA_GATES}}`** |
| Step-1 extra reads | pbfhogg: `reference/testing.md`; pine-tools: `investigations/INV###` - **kept as `{{SPEC_EXTRA_READS}}`** |
| Persona archetype roster | jaerlogg: `bugs security data edi accounting hunt domain`; elivagar: `bugs …` - generalized to prose in master |
| Host block name | jaerlogg: `[plantasjen.codex.*]` - **kept as `{{HOST_BLOCK}}`** |
| User-only block examples | "TV fieldwork" (piners/ratatoskr/elivagar), "a credential, a partner test file, a ruling" (jaerlogg) - **kept as `{{USER_ONLY_EX}}`** |
| Step-7 fmt / check gate | `brokkr fmt`/`check` (rust), `pnpm run check`/`test` (pine-tools) - **RULED: prose, not tokens** (orchestrator runs whatever the project uses; examples given inline) |
| Step-6 agent | `sonnet` (piners, jaerlogg, elivagar), `opus` (ratatoskr, most) - **RULED (2026-07-18): sonnet**, hardcoded |

### G. Richest prose (folded into master, no methodology change)
- **Digest field list**: broadarrow is fullest - provider header, `session`,
  `exit`, `captured`, `turns`, `usage` (input/cached/output/reasoning), final
  message.
- **Post-run forensics**: bifrost adds `review sessions <ID>` and
  `review incidents`.
- **Crash-recovery resume**: bifrost's nuance - a codex run that dies *without any
  final answer* is auto-resumed once while the cache is warm; that is the one
  sanctioned resume, distinct from the never-resume-on-goal-unmet rule.
- **Archetype+profile orthogonality / per-host resolution / `--dry-run`**:
  jaerlogg + elivagar are fullest; broadarrow's "two axes" framing is clearest.
- **Hard-landing staffing**: pbfhogg's note - reach a stronger implementer by
  adding a workspace-write profile at higher effort to `.review.toml`, never by
  pointing `goal` at `deep`.
- **Heartbeat/cache rationale**: ratatoskr is fullest (the "not polling - cache
  warmth" long form).
- **`## The host is shared`** section: only jaerlogg - folded in.
- **Project-agnostic framing**: PRs's intro paragraph - folded in generalized.

## End state (built)
A single canonical master (`orchestrate.master.md`, this folder) with project
specifics reduced to a small **Project variables** block, and the `orchestrate`
CLI that emits the master with variables substituted per project, exactly like
`piners man cli` emits a fixed doc.

The CLI walks up from the working directory to resolve context: the six
review-tier tokens plus `HOST_BLOCK` come from the current host's `codex`
profiles in the nearest `.review.toml` (critique = the `read-only` profile,
implement = `workspace-write`, told apart by sandbox not name), `PROJECT` from
the nearest `brokkr.toml`, and the remaining project tokens are hardcoded in
`src/template.rs`. The authoring-only `## Project variables` section is stripped
from the emitted document. Default output is raw markdown; `--color` renders to
ANSI.
