# orchestrate.md inventory & divergence analysis

This file is a dated ruling log: each section records a decision and why it was
made, as it stood on its date, and later sections supersede earlier ones. The
rationale is what stays binding. File paths, verb tables and token names in
older sections describe the tree of their day; the current layout is in
`AGENTS.md` and `reference/packages.md`, and the last section below says what
the package restructure changed.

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
A single canonical master (`orchestrate.master.md`, at the repository root) with project
specifics reduced to a small **Project variables** block, and the `orchestrate`
CLI that emits the master with variables substituted per project, exactly like
`piners man cli` emits a fixed doc.

A second master, `bugs.master.md` (`orchestrate bugs`), rides the same pipeline.
It is the spec loop's smaller sibling: a bug report already is a spec, so the
spec-write/critique/consolidate front half collapses to one verify-and-fix pass
and the depth moves to the back half (cold review, then a close pass over the
document's whole commit arc). It was merged on 2026-07-30 from two field-tested
loops, with the same fork-ruling treatment as the spec master:

- **Orchestrator re-verification. RULED: do not re-verify.** Loop A verified after
  every stage ("never take a completion claim on faith"); loop B recorded that
  this ran eight times across three documents and caught nothing, every
  contradicting diagnostic being a stale mid-edit LSP snapshot. B wins, and its
  trigger list (scoped run, test count static, hedged report, incomplete
  validation) is in the master. The post-fix-pass gate survives - it is not a
  completion claim, it is the one place cross-crate breakage is catchable.
- **Round sizing. Merged, not forked.** B's shape-first `grep -n '^## '` and its
  >8-findings/6-7-per-cluster heuristic are A's rounding with a sizing rule.
- **Standing rules vs orchestrator discipline. Union.** A contributed seams-beat-
  review, audit-the-seam, tests-for-bite, closure-by-verification; B contributed
  carry-forward, fencing, disclosed-boundaries-as-decisions. No overlap.

Not portable, deliberately left out: B's Carry-forward contents and document
order are pure project state. The master carries the *discipline* of maintaining
such a section, not any project's instance of it.

New tokens: `{{BUG_SOURCE}}`, `{{CONTRACT_DOCS}}`, `{{CROSS_REPO_SINK}}`.
`{{CONTRACT_DOCS}}` is stored unbackticked because it also lands inside the
cold-review shell prompt.

A third master, `hunt.master.md` (`orchestrate hunt`), was added on 2026-08-01.
It is the phase *before* the bugs loop: reconnaissance that produces the reports
`orchestrate bugs` consumes. `{{BUG_SOURCE}}` is the seam between them - the
hunt's sink is the bugs loop's source - so the two compose without a handoff
format. No new tokens; it reuses `{{BUG_SOURCE}}`, `{{CONTRACT_DOCS}}`,
`{{HOST_BLOCK}}`, and only the read-only review tier, having nothing to write.

Its substance is a codified practice rather than a merge of drifted copies, so
there were no forks to rule on. The load-bearing parts:

- **The template is approved once, the `[$SCOPE]` fills are not.** Human review
  of the mechanical per-grouping variation would serialise the whole phase.
- **A negative-discipline orchestrator.** Do not parrot findings back, do not
  verify them, do not editorialize. Verification is the bugs loop's fix pass,
  which is already instructed to leave phantoms alone; pre-filtering on the
  orchestrator's read substitutes one opinion for N.
- **An anti-deference block stated verbatim to every hunter** (big rewrites are
  fair game, pre-1.0 API breakage is acceptable, prefer structural over micro).
  The default posture of a competent reviewer is deference, and deference is this
  phase's failure mode.
- **Prompt-authoring rules shared with `CLAUDE.md`'s subagent section**: scope the
  investigation not the report, invite lateral findings, name the question not the
  method, do not prescribe tools or a reporting taxonomy.

A fourth master, `spar.master.md` (`orchestrate spar`), was added on 2026-08-20.
It is not part of the hunt/bugs/spec chain and references none of it. The other
three are procedures an orchestrator runs; this one is a brief handed directly
to a single high-capability agent, written in second person and addressed to it.
The item set is handed over manually, and more may arrive mid-run.

The trade it encodes: total autonomy - any command, any edit, pivot or
reinterpret without asking - bought with one hard gate, mandatory adversarial
review by codex on every substantive decision, iterated until genuine consensus
with no round budget. Fifty exchanges beats proceeding on forty-nine.

Load-bearing parts:

- **The partner's bias is stated as bias, not as input.** codex defaults to
  probing, measuring, and the smallest change that could work. The master splits
  its output in two: correctness findings are taken seriously every time, scope
  findings ("this is large", "consider incremental", "measure first") are the
  defaults talking and are answered by naming the rule that already settled it.
  Consensus is on the mechanism, never on the appetite.
- **The anti-deference block, hardened.** The same posture `hunt` states to its
  hunters, here stated as the frame rather than as one input: pre-1.0 API
  breakage is fine, do not preserve structure or abstractions because they
  exist, do not default to least-invasive, assume unlimited resources. Closed
  with move-fast-and-break-things and the observation that the history is in git.
- **Contracts bind, with an escape hatch that carries an obligation.** A
  contract that contradicts another or is wrong on its face has already stopped
  binding - but the move is to spar it and FIX THE DOCUMENT, never to quietly
  work around it and leave false text for the next reader.
- **Tree stability is the one real constraint on the free rein**, and is framed
  as scheduling rather than permission: a read-only session reasons about the
  live tree, so edits are sequenced around sessions, not forbidden.

No new tokens: it reuses `{{CONTRACT_DOCS}}`, `{{HOST_BLOCK}}`, and the
read-only tier only.

The CLI walks up from the working directory to resolve context: `PROFILE_TABLE`
plus `HOST_BLOCK` come from the current host's `codex` profiles in the nearest
`.review.toml` (every `read-only` and `workspace-write` profile, told apart by
sandbox not name, with the user choosing among them per role), `PROJECT` from
the nearest `brokkr.toml`, and the remaining project tokens are hardcoded in
`src/template.rs`. Resolution runs in three passes: the authoring-only
`## Project variables` section is stripped from the emitted document, the
`{{SHARED_*}}` snippets are expanded, and then the ordinary tokens are
substituted - snippet expansion comes first because a snippet may carry a token
of its own. Output is raw markdown, pure ascii, always - the
document is consumed by an orchestrator session reading it at invocation, not by
a human at a terminal, so there is no rendering step.

## Document folders (ruled 2026-08-01)

`BUG_SOURCE` was hardcoded to `plans/bugs-*.md`, a folder no project has. Fixing
it meant settling the layout: `reference/` for internal durable material,
`docs/` for end-user durable material (hand-written, served as Pages), `notes/`
for transient. The split is durability first, audience second; the full rule
lives in `AGENTS.md`.

A fourth folder for the user-facing durable half was considered and rejected.
`docs/` is hand-written rather than generated, so it already is that half - a
`manual/` beside it would have been the same content under a second name.
`reference/` therefore keeps its internal meaning, which is also the free
option: it is what `CONTRACT_DOCS` points at and what source cites today.

Consequences here: `BUG_SOURCE` becomes `notes/bugs-*.md`, and this file moved
to `reference/`, so `CONTRACT_DOCS` is now `AGENTS.md and reference/INVENTORY.md`.
Root-level convention files stay put, as do the `*.master.md` payloads, which are
build inputs rather than documentation.

## Shared snippets, and CONTRACT_DOCS removed (ruled 2026-08-22)

Everything above this heading is the record as it stood; the rulings below
supersede parts of it.

**`CONTRACT_DOCS` is deleted, not re-pointed.** The value settled above -
`AGENTS.md and reference/INVENTORY.md` - collided with the rule every master
carries, that no agent is ever told to read `AGENTS.md` or `CLAUDE.md`. The
collision was live, not theoretical: the bugs loop's cold-review prompt
interpolated the token, so the emitted command told a codex session to read
`AGENTS.md` - precisely the destructive case the rule names. A fixed list was
also the wrong shape, since "when the step rides on it" means picking the one
document that matters, which a token cannot narrow to. Every site now names the
relevant contract and reference documents in prose, and the bugs cold-review
command takes a `<contract docs>` fill like the loop's other placeholders.

**Prose repeated across masters now lives once, in `SHARED` in
`src/template.rs`.** Ten duplicated blocks were adjudicated one at a time; nine
were consolidated (the tenth, one shared sentence inside two otherwise different
rules, was left alone as not worth the machinery). Snippets are stored flush
left and re-indented to wherever their `{{SHARED_*}}` token sits, so the same
text serves as a paragraph in one master and a list item in another. They stay
in position rather than being gathered into one appended block, because most of
them introduce the command or table directly beneath them.

Not every snippet goes into every master: the aggressive-posture block belongs
to `hunt` and `spar` only, since the spec loop's step 5 requires surgical repair
and an inherited "rewrite internals aggressively" would contradict it.

**Superseded below:** the stale-diagnostics observation recorded under the bugs
merge, which the 2026-08-27 ruling promotes from evidence into a prohibition.

**Superseded above:** the `{{FLUSH_SCRIPT}}` row in the variables table and the
heartbeat/cache rationale. The Claude harness bug that mis-parented an Agent
launched into a just-finished Agent's teardown window no longer reproduces
(retested 2026-08-22: six zero-delay hand-offs, all clean), so the anti-nesting
flush is gone from every master. The prompt-cache TTL is now an hour rather than
five minutes, so the 270-second `ScheduleWakeup` heartbeat is gone too; the
masters instead roll a background `orchestrate flush 3300` through step 4 and
through an escalation wait, which keeps the conversation inside the cache window
without a wakeup tool. The `flush` subcommand survived its original purpose in
that new job.

**Superseded in turn:** the rolling flush is gone from every master. The
`orchestrator-watch` mod, armed once per loop through its tool, wakes the main
session after 55 minutes without a turn, and also reports a subagent past 90% of
its context window (see `SHARED_WATCH`). The `flush` subcommand stays, as a
keepalive an orchestrator can run by hand; the masters no longer name it, so the
five-hour-timeout ruling below now covers `hrafnar` calls alone in them.

## False completion notifications (ruled 2026-08-27)

**Superseded:** `SHARED_FALSE_COMPLETION` and the per-master exposure trailers
are gone from every master. The Claude harness fixed the defect: a notification
for an agent still waiting on background work of its own now says so in its
summary, note and result, and the real report arrives separately as a hand-back
(retested 2026-10-26: a Sonnet agent waiting on a background `orchestrate flush
30` sent one notification clearly marked interim, then its report). The ruling
below is kept as the record of why the snippet existed. The `SHARED_STALE_DIAGNOSTICS`
half stands.

A live Claude harness defect: a Claude agent's completion notification fires
while the agent is still working. `status: completed` and the re-notification
note are present either way, so neither field discriminates. Only the `result`
payload does - a real completion carries a report (verified, fixed, rejected,
with evidence), a false one carries the agent's turn-ending narration, typically
a status line about waiting on a background command.

Field cost before diagnosis: an orchestrator acted on roughly seven of them in
one session, sending resume messages into live turns. A message delivered to a
running agent is injected into that turn, so the corruption presents afterward
as agent incompetence - a half-applied migration, a call that appeared and then
vanished, a verification performed twice. That mis-attribution is why it
survived two sessions unnoticed, and why the rule is a prohibition rather than a
caution: the damage is not diagnosable after the fact, so the only control is
not causing it.

Two rulings, deliberately scoped differently, and the split is the substance:

- **`SHARED_FALSE_COMPLETION` is Claude-only.** It goes to `orchestrate`,
  `bugs`, and `hunt`, and says so in its own text rather than relying on the
  reader to infer scope. A codex run launched through `review` is a separate OS
  process whose exit *is* the signal, and a process does not exit while it is
  still running, so codex exits are true. Writing the rule generically would
  have taught orchestrators to distrust the one completion signal in the system
  that does not lie.
- **`SHARED_STALE_DIAGNOSTICS` is universal.** Mid-flight compiler and editor
  diagnostics are stale whoever is writing the tree, Claude or codex, because
  staleness is a property of the tree being written under you and not of the
  writer. It is promoted here from the observation recorded in the bugs merge
  ("every contradicting diagnostic was a stale mid-edit LSP snapshot") into a
  prohibition, on the evidence that the observation was quoted and then acted
  against three times in one session. An observation that gets read and ignored
  is not doing the job of a rule.

`spar` receives neither snippet's completion half: it delegates only to codex
and is told not to delegate otherwise, so the defect cannot reach it. It also
takes no diagnostics rule, having no orchestrator role to misread a gate.

Per-master trailers name which stages are exposed, since that is project
structure rather than shared prose: the spec loop's Agent steps 1, 2, 3, 5 and 6
(step 4 being codex); the bugs loop's stage 4, close pass, and adjudicator, all
of which edit and commit; and in `hunt`, where nothing writes, the milder
failure of filing a hunter's status line as an empty scope - which the bugs loop
would then trust as a grouping with no findings.

## The hunt gains a design mode (ruled 2026-09-20)

`hunt` now emits in one of two modes, `orchestrate hunt` (defect, the default)
and `orchestrate hunt design`. The design mode asks three questions of each
scope: domain facts travelling as loose primitives where a type would make the
wrong value unconstructable, decisions answered independently at more than one
site, and whether the code is organised where it belongs. It was codified from a
field run in broadarrow, where the brief was arrived at by conversation because
the orchestrator's first reading of "consolidate business logic" was ordinary
code duplication.

Three rulings, all of them from what that conversation had to correct:

- **Two modes, one master, never one hunt with both briefs.** A hunter handed
  both questions returns defects: a defect is concrete and a structural claim is
  an argument, and a reader under a mixed brief takes the cheaper of the two. The
  procedure itself - map, ask who hunts, one approved template, waves of three,
  negative-discipline filing - is identical, so the mode supplies only the brief,
  the sink, and the codex archetype. Modes are a `&[(&str, &str)]` merged over
  the token map at emit, and a test asserts both sets fill the same token names,
  since the failure otherwise is one mode resolving and the other bailing.
- **`bare`, not `bugs`, for a design hunter.** The archetype that primes a
  bug-hunting persona pulls a structural reading back toward defects, which is
  the one thing this mode exists to avoid. The question is in the prompt in full,
  so there is nothing left for a persona to supply.
- **The reference documents are handed over with their standing stated.** The
  defect hunt could name them plainly; a design hunt cannot, because the same
  documents that explain why the current shape exists are also a ruling in favour
  of it unless you say otherwise. The template rule now requires both halves:
  read them for the reasoning, and they describe what is, not what should be,
  open to the same challenge as the code.

The distinction the brief spends the most words on is duplicated decision versus
duplicated code, because that is where an unbriefed reader lands. Two identical
helpers are harmless. Two sites that independently answer the same domain
question are not, however small each is - and a pairwise-agreement test holding
two copies in step is a finding rather than a mitigation, since the copies are
still there and the test catches only the drift it exercises. A deliberate
re-check of one answer is not a duplicate.

New tokens, all mode-supplied: `{{HUNT_MODE}}`, `{{HUNT_PURPOSE}}`,
`{{HUNT_BRIEF}}`, `{{HUNT_FILING}}`, `{{HUNT_ARCHETYPE}}`,
`{{HUNT_ARCHETYPE_NOTE}}`, `{{HUNT_POSTURE_NOTE}}`. `{{HUNT_FILING}}` replaces `{{BUG_SOURCE}}` inside
the hunt master and names the paths itself, so the hunt no longer carries a sink
token; `{{BUG_SOURCE}}` stays hardcoded for the bugs loop, which is still the
consumer of what either mode files.

### Raw reports, consolidation, stable IDs, and commits of its own

The filing half of the hunt, rewritten as three steps (5 land, 6 file, 7 commit)
and landed with the mode split:

- **Each report is written to `notes/hunt-<scope>.md` verbatim as it arrives**,
  before anything is done with it, and step 6 then works from those files rather
  than from the conversation. Two reasons, and the second is the one that decided
  it. A wave held only in context is one compaction away from gone. And filing
  straight from memory means every entry in the final documents is the
  orchestrator's paraphrase of a hunter - which is pre-filtering on the
  orchestrator's read, the one thing the step's negative-discipline rules exist
  to prevent, done where nobody can see it happened. The orchestrator does the
  writing, so the hunters still never touch the tree and a wave of three is still
  safe sharing one.
- **Consolidation is mode-shaped, and only design consolidates.** A defect hunt
  deduplicates into its existing per-body documents, so each finding is listed
  exactly once. A design hunt consolidates into exactly three documents no matter
  how many hunters ran: `consolidations.md` for a decision answered in more than
  one place, `structural.md` for shape and placement, `bugs.md` for the defects
  the hunters turned up on the way. Not one document per hunter and not one per
  scope - a scope is how the reading was divided up, not how the work divides, so
  a consolidation spanning four scopes is one entry even when four hunters each
  reported one end of it.
- **Consolidation is not a breach of the negative-discipline rule**, and the
  master says where the line is: merging two reports of one finding and keeping
  the fuller writeup is bookkeeping, deciding which of the two is right is the
  judgement the step forbids. Where hunters disagree, the entry carries both
  readings.
- **Every finding carries a stable ID**, `## <PREFIX>-<NNN> - <title>`, the
  prefix naming the document rather than the mode so IDs cannot collide across a
  hunt's documents. Each document opens with its operating rules copied in
  verbatim: resolved entries are removed entirely, IDs are never reused and
  removal leaves a gap, an entry rejected or adjudicated against owes comments at
  the code sites it names before removal, the file is deleted once it is empty,
  and IDs are never written into code or other documents, because the next hunt
  numbers from scratch and nothing deduplicates IDs through git history. The rules live in the file rather than in this procedure because they
  address whoever works the document down, who will never read the procedure.
  The third is the load-bearing one: without a comment at the site, a rejected
  finding is re-reported by the next hunt and re-adjudicated by the pass after.
- **The hunt now commits, twice, and both commits are pure markdown.** A
  deliberate exception to the rule that markdown rides with the code change it
  relates to, because this phase produces no code to ride with and the documents
  are the whole deliverable. The raw reports go in first, then the filed
  documents in a commit that deletes them - two commits rather than one because a
  single commit adding and deleting the same files leaves them in no tree at all,
  which records nothing. Committed first, they are recoverable with `git show`
  when a filed entry is disputed, while the tree holds only the documents the
  work is done from. Both at the end of the hunt, not per wave: a half-filed set
  of documents is not a state worth recording.

## A third hunt mode, hygiene (ruled 2026-09-20)

`orchestrate hunt hygiene` asks a third question: what has more than one owner,
and what is claimed rather than enforced. Eight groups - values spelled at
several sites (environment variables and their resolution rules, tunables,
addresses, paths, timeouts, exit codes); values nobody can find, change or trust
(a knob defined once but nowhere a person tuning the system would look, a value
with no injection point, configuration read at the point of use rather than
validated at startup); diagnostics and operator text bypassing the project's
channel; errors swallowed, stripped of context, or aborting where a refusal was
owed; tests that prove nothing; guards that fail open and claims nothing
enforces; policy reinvented per call site, including shared state whose safety
rests on today's call order; and code that is no longer load-bearing.

The second and eighth groups came out of an audit of the first draft, which had
six: **duplication and discoverability are different findings, and the brief only
had words for the first.** A constant defined exactly once, in the file where it
was first needed, is not duplicated and is still unfindable - and the question
that surfaces it ("what is the set of tunables for this scope, and does anything
answer that") has no place in a duplication frame. Dead code earned its own group
for a related reason: it is read as live by everyone who comes after, so it gets
maintained, ported, cited as precedent, and counted as a site in every other
finding here.

It is codified from a practice the user had run by hand, cross-checked against
the enforcement rules a 200k-line sibling project accumulated. That cross-check
is what settled the mode's distinctive instruction: **each finding says whether
the fixed version can be held mechanically, and by what.** Every rule in that
project's lint block began as a finding of exactly this kind, and a one-off tidy
of scattered values decays back to scattered while a rule the build runs does
not. A proposed gate is filed inside the entry it mechanises rather than in a
document of its own, where it would be a wish list nobody can act on.

Three rulings:

- **A third mode rather than a section of `design`.** Hygiene findings are small
  one at a time and heavy in aggregate, so under a shared brief they lose every
  contest with a structural argument. That is the same reason defect and design
  are separate, running from the other end.
- **The shared posture block needed a per-mode gloss**, which is what
  `{{HUNT_POSTURE_NOTE}}` is. "Prefer structural and architectural opportunities
  over micro-optimizations" reads, to a hygiene hunter, as permission to skip
  precisely the findings the mode exists to collect. The gloss says the line
  means do not spend the hunt making a loop faster, and does not mean filtering
  for significance one finding at a time. Defect and design get a gloss of their
  own rather than an empty token, so every mode set fills the same names.
- **Language-agnostic, like every other master.** The questions are stated as
  what they are about - a channel, a decoder, an ambient dependency, a value with
  no injection point - and never in one language's vocabulary, since the tool
  resolves these documents for projects in several.

Two documents come back: `notes/hygiene.md`, one entry per value, channel, guard,
claim or policy with every site that touches it, and `notes/bugs.md` for the
defects the error and test questions turn up on the way - a failure being
swallowed right now is a defect, not hygiene, and belongs where the bugs loop
sees it.

## A fourth hunt mode, verification (ruled 2026-10-09)

`orchestrate hunt verification` asks: where do the tests, checks and the
machinery that runs them give a misleading account of what the code does, get
in each other's way, or cost more every run than they need to. It took hygiene's
questions on tests that prove nothing and on guards and claims, and it carries
problems met in more than one project that hygiene had no words for. Those are
process-wide state shared by tests merged into one binary, sleeping out real
timeouts, a harness layout that starts every test binary for one focused run,
test files nothing compiles, fixtures leaking into the next test, a generated
file rewritten with identical bytes, tests invoking the build tool for a sibling
binary under another profile, and tests writing into `target/` or another tool's
ignored directory.

It was sparred against folding each problem into the hygiene question whose
thesis it fits: a write into another tool's directory is a location with two
owners, a test building its own binary is a second implementation of the
channel that produces binaries. **The fold connects the explanations without
connecting the search.** A hunter under "one value, one owner" follows
definitions, and never traces a directory's lifecycle or which artifact a test
actually ran. The verification hunter follows one trail: does this test run,
under the configuration it names, against the intended artifact, with
controlled inputs and isolated state, and at what cost.

Rulings:

- **Every problem stays named.** Each line of a brief exists because the problem
  it names recurred, and hunters are not trusted to infer one from a broader
  heading. The move relocated items; it did not reword any into a category.
- **Split by subject where a question covers both.** Ambient dependencies,
  order-dependent shared state and host assumptions stay in hygiene for
  production code and appear in verification for tests, fixtures, harnesses and
  the build. The host-and-footprint list is held once, as
  `SHARED_HOST_FOOTPRINT`, and each brief states its own subject in front of it
  so the two copies cannot drift.
- **One mechanism, one entry, across documents.** Two modes can now find the
  same helper from either side, so the hunt master tells the filer to check
  every standing findings document before adding an entry.
- **The hunt mode is required**, as `resolve`'s is. With four modes, no one of
  them is the obvious thing a bare `orchestrate hunt` means.

## The loops become `resolve`, in three modes (ruled 2026-09-20)

`bugs` is gone as a verb, the spec loop is no longer a nameless default, and both
now sit under one verb with the third, new loop:

| Command | Master |
|---|---|
| `orchestrate resolve spec` | `orchestrate.master.md` |
| `orchestrate resolve full` | `bugs.master.md` |
| `orchestrate resolve light` | `resolve-light.master.md` |

**`bugs` named its input, and the input changed.** It was accurate when the only
thing feeding it was a bug report. The hunt now files consolidation, structural
and hygiene documents as well, so a verb meaning "the bug loop" described none of
what it mostly consumes. `resolve` is the word the findings documents already use
for what happens to an entry, which is why it beat `land` and `drain`: the two
documents agree without effort. Its collision with template resolution - `fn
resolve`, "resolved for this project" - was weighed and accepted, since one lives
in the tool's internal vocabulary and the other in the workflow's, and they never
appear in the same sentence.

**The mode is required, and there is no default.** Each of the three is a whole
procedure, so a silent default hands the caller several thousand words of the
wrong workflow to run a session under. `orchestrate` bare now prints help like
any standard command, and an unknown top-level command errors rather than
falling through to the spec loop, which is what the old bare-default did.

**The three modes differ on two axes, and that is deliberate rather than untidy.**
`spec` differs from the other two by input - it writes the spec because none
exists, while the other two start from a document that already is one. `full` and
`light` differ by weight. One positional argument carries both axes because the
result is three procedures a caller picks between, not a matrix to navigate.

### `resolve light`, the wave loop

Codified from a session the user ran by hand. It works the same documents as
`full` without the per-round cold review by codex or the close pass over the arc,
and its unit is the wave rather than the round: one to ten fixers launched
together over **disjoint file footprints**, then the orchestrator updates the
findings documents, then, when a fork or a parallel invention calls for it, one
reconciler over the wave as a whole, then one
reviewer over the whole changeset, then the
orchestrator formats, then one green agent runs the project's full gate exactly
once, then the orchestrator commits. Ten waves a session is the floor.

What the shape is actually buying, in the order it matters:

- **Disjointness is the entire safety argument.** The agents share one working
  tree with no isolation, so two fixers in one file silently drop each other's
  work. Every other selection rule is a preference.
- **Three things belong to the orchestrator and to nothing else**: the findings
  documents, the formatter, and the commit. The documents because it is the only
  party that saw every report; the formatter because it rewrites the whole tree
  and a fixer reaching for it reflows files belonging to every other fixer, who
  then re-read their own work and find changes they did not make; the commit
  because the wave is the unit that lands.
- **Exactly one full gate per wave**, run by the green agent. Not by the
  orchestrator confirming it afterwards, not by the reviewer, not by a fixer. The
  fixers get narrow scoped runs, rarely, and are told that a failure outside
  their own files is a wave-mate's work in flight rather than their problem.
- **Parallel fixers need one agent that sees the whole wave.** Each fixer solves
  its own scope blind, so two that each needed a home for a value or a helper for
  a policy each make one, and the wave recreates the finding it set out to close.
  The reconciler, run alone after the fixers, merges those into one owner and
  settles every fork - the fixers' and the ones the entries carry, which after a
  hygiene hunt includes every disagreement the hunt recorded rather than decided.
  It replaced a separate per-fork adjudicator that could commit mid-wave, and
  it took fork-settling off the reviewer, whose brief stays bare.
- **The roster is the user's input.** Which agent fills each role is
  asked before the first wave and carried for the session; a previous session's
  roster is a suggestion to confirm, never a default to assume.
- **A wave of one is a legitimate wave.** Stated outright, because a loop that
  only ever runs full waves defers every god-object carve-up and package split
  forever, one reasonable-looking wave at a time.
- **Verify the premise before executing it**, with the four recurring ways a
  finding goes stale named explicitly, and a well-argued refusal stated as a
  complete outcome rather than a failure to deliver - with the counter-pressure
  that the bar for refusing is evidence, not difficulty.

The one new token is `{{FINDING_DOCS}}`. A `{{SIBLING_REPOS}}` token was drafted
and cut: only one project would ever fill it, and a token no other project uses
is worse than prose.

**Any role may be filled by codex through `review`, and the tier is not a
choice.** Every role in this loop edits the tree, so a codex-filled one takes the
write tier; the read tier would only fit a reviewer the user wants reporting
rather than fixing, which is a different job from the one step 3 describes. The
roster snippet the master carries says what holds either way, because that is
the part a reader gets wrong: every tree-level constraint applies unchanged to a
codex-filled role, since the tree does not care who writes to it.

This was caught by a coverage pass over the snippet matrix, and the first attempt
at the fix was wrong in the same way the defect was. The master had been given
`SHARED_TIERS_RO` while using no tier token at all - it documented an autodetected
critique profile for a loop that appeared never to launch codex - and the obvious
repair, deleting the snippet, encoded the false premise that it never could. The
correct shape is the write tier plus `SHARED_PROFILES`. A snippet carried but
unused is a visible defect; the assumption underneath it is not.

### `resolve serial`, the spar loop (ruled 2026-10-27)

A fourth mode over the same findings documents as `full` and `light`, with
four roles: the orchestrator, a scout and a fresh implementer per item, and the
implementer's own spar partner. The implementer runs `orchestrate spar` and
works under it, so every substantive decision survives an argument with codex
before it becomes code. The other two findings loops put their scrutiny after
the fix; this one puts it in front, and that is why it drops every stage behind
the implementer - no cold review, no reconciler, no reviewer, no green agent, no
close pass.

- **One item at a time is what removes the stages.** With nothing running
  beside it, the implementer owns the tree and cannot collide with anyone, so
  everything that lands the item is its own: the findings documents, bz, the
  formatter, the full gate and the commit. `light` keeps those with the
  orchestrator because it is the only party that sees every fixer's report and
  the formatter would reflow wave-mates' files; neither reason survives a lone
  implementer. The orchestrator picks, briefs, rolls the flush, removes
  scope-creep entries at pick time, and confirms each landing - a commit and a
  green gate in the report - without re-running the gate.
- **The partner belongs to the implementer.** The orchestrator never launches
  or messages it, but it does settle the partner's profile with the user up
  front, because a background implementer has no way to ask.
- **The brief is the invocation spar already expects.** The spar master leaves
  the item, the binding contract documents and the partner profile to the
  caller, so that is what the brief carries, along with what the implementer
  owns in landing the item.
- **Codex sandboxes have network.** The spar and spec masters claimed
  otherwise, and the spec loop had the orchestrator add new dependencies before
  the implementer ran because of it. Both claims and that rule are gone.
- **A scout runs before every implementer.** It inventories what outside the
  entry bears on resolving it: bz tickets open and closed, the standing
  procedure for the kind of change the fix makes, the decision documents that
  constrain it, the commits behind the footprint resolved to hashes, and
  neighbouring entries. Its report lands in `notes/scout.md` for the
  implementer, stays out of the commit, and is deleted once the item lands. The
  point is that the implementer meets a prior ruling or a reverted attempt
  before its first spar exchange, not halfway through an argument. The scout
  inventories and never rules, so it does not pre-empt the spar.
- **A fresh implementer per item**, although spar allows items to arrive
  mid-run: an implementer that has argued its way through one item carries
  those positions into the next.

Prose it shares with `light` moved into `SHARED` rather than being copied:
`SHARED_DOCS_FIRST`, `SHARED_DOC_UPKEEP`, `SHARED_PREMISE` and
`SHARED_FINDING_DISCIPLINE`.

## `SendMessage` is banned for Claude agents (ruled 2026-09-20)

`SHARED_NO_AGENT_MESSAGING` goes to the four loops and not to `spar`, on the same
scoping as the false-completion rule: `spar` delegates only to codex, so it never
launches a Claude agent that could reach for the tool.

The rule is one paragraph and names the tool, because a generic "agents do not
communicate" would have been both unenforceable and wrong - a codex run launched
through `review` is a separate process with no channel to anything else, so there
is no equivalent move for it to make. The channel is hierarchical and has two
directions: a brief down at launch, a report up at the end. A subagent with
something to say to a sibling says it in that report.

It closes by requiring that every brief to a Claude agent state it, which is the
load-bearing half: an agent holding the tool and lacking the instruction reaches
for it exactly when doing so seems most reasonable.

## Every usable profile is listed, and the user picks (ruled 2026-09-23)

The CLI used to resolve one read-only and one workspace-write profile into six
scalar tokens (`CRITIQUE_PROFILE`/`_MODEL`/`_EFFORT` and the `IMPLEMENT_` three),
and refused to emit at all when a host defined two profiles of one sandbox. That
contradicted the spec loop's own advice - staff a hard landing by adding a
stronger workspace-write profile - which, once followed, broke every emit in the
project. A profile with any other sandbox, or missing a field, was fatal too.

The tool no longer picks. `{{PROFILE_TABLE}}` lists every profile that can fill a
role (a `read-only` or `workspace-write` sandbox, a model, an effort), and
profiles that cannot are passed over, since they exist for other `review` uses.
The masters name each codex role's profile with a placeholder
(`<critique-profile>`, `<implement-profile>`, `<fix-profile>`,
`<review-profile>`, `<hunt-profile>`, `<spar-profile>`), and `SHARED_PROFILES`
carries the table and the rule: the user chooses; ask when a role's sandbox has
more than one candidate, and do not ask when it has exactly one. An automatic
ranking (by effort, say) was rejected: the right profile depends on the work,
which the user sees and the emit does not. `SHARED_TIERS_RW` and
`SHARED_TIERS_RO` merged into `SHARED_TIERS`, since with no scalar tier tokens
left there was nothing for them to differ on.

## The emit stops reading `.review.toml` (ruled 2026-09-24)

**Superseded above:** the CLI paragraph under End state, the `{{HOST_BLOCK}}`
row in the variables table, and the table half of the 2026-09-23 ruling. The
user-picks rule and the role placeholders stand.

`review` now resolves its settings in layers: the command line, the project's
`.review.toml`, then a global config. Profiles live in the global file by
preference, and host-scoped tables are legacy. Parsing the nearest project file
therefore gave the wrong answer on the author's own host, where the global
`read`/`write` profiles were missing and two legacy host tables were listed as
if they were the whole set. `review config` prints the merged result, and its
own help calls itself the authoritative view.

Three rulings:

- **The emit reads nothing of `review`'s.** `PROFILE_TABLE`, `HOST_BLOCK` and
  `SHARED_TIERS` are gone, along with the parser. `SHARED_REVIEW` replaces
  `SHARED_PROFILES`: it sends the agent to `review config` before the first
  launch, to confirm codex and the named archetypes are there, and to choose
  each role's profile from what it lists. The other option was to shell out to
  `review config` at emit time and embed the output, and it was rejected. That
  output is prose meant for reading, not for parsing, and a snapshot taken at
  emit goes stale over a session, while the agent can run the command itself
  at any time. The emit also works in a project with no `.review.toml` now.
- **`review`'s behaviour is documented in `review`.** The digest field lists,
  the resume rules and the cold-cache cutoffs are no longer restated in the
  masters. `review`'s help text was extended to cover them, so the masters
  point at `review --help` and each subcommand's `--help`. A copy kept here
  would drift the next time `review` changes a number, as the resume cutoff
  already had (27 minutes for codex, not the 55 the old reading assumed).
- **Current syntax, and one pinned provider.** Archetypes are `-a NAME`,
  profiles `-p NAME`. The no-archetype case is plain `review`, which replaces
  `bare`, and the hunt's mode token is now the flag itself
  (`{{HUNT_ARCHETYPE_ARG}}`). Resume is `review resume <ID>`, which reads the
  provider from the session record. Every fresh launch passes
  `--provider codex`, where before the loops relied on the configured default
  resolving to exactly codex. `review` still accepts the old spellings with a
  warning, so a master that kept one would run and nothing would notice. A
  test fails the build on any of them, and on a launch line that does not pin
  the provider.

**Every `orchestrate` command a document names must parse.** The `bugs` to
`resolve` rename left four `orchestrate bugs` references in the hunt's
mode text, and nothing caught them: the prose around a dead command reads
fine. Argument parsing is now a pure `parse` that `main` acts on, and a test
runs every `` `orchestrate ...` `` code span in every emitted document through
it. A renamed verb or mode fails the build until the documents follow. This is
a test rather than a textlint rule because a rule could only forbid the one
spelling already known to be wrong.

## The user names every role's model, and archetypes are gone (ruled 2026-09-29)

**Superseded above:** the Step-6 agent row in the variables table; the
per-master exposure list under the false-completion ruling; the `bare`-not-`bugs`
ruling and the `{{HUNT_ARCHETYPE}}` tokens under the design mode; the whole
`SendMessage` ruling; and, in the 2026-09-24 ruling, the archetype check, the
pinning of every launch to codex, and `review resume <ID>`, which `review` has
since renamed to `review message <ID>` - accepted under the old name with a
warning, so a test now fails the build on it.

The masters used to staff their own roles: the spec loop ran Opus agents at
steps 1, 2, 3 and 5, Sonnet at step 6, and codex at the second critic and the
implementer; the bugs loop ran codex for the fix pass and cold review, Opus for
fix-and-commit, and Fable for the close pass and adjudicator. `resolve light`
already asked the user instead, and that pattern now governs `resolve spec`,
`resolve full` and `hunt` too.

- **The roster rule lives once, in `SHARED_ROSTER`.** Each master keeps only a
  roles table saying what each role writes, and the snippet says the rest: the
  user names the agent for every role, asked once before its first launch and
  carried for the session. A role is either a harness subagent (the Agent tool,
  Claude models only) or a `review` session on any provider `review config`
  lists - Claude, codex, or whatever else is installed.
- **The line that matters is how a role is launched, not which vendor fills it.**
  The false-completion defect belongs to the Agent tool's notifications; a
  `review` run is an OS process whose exit is true whatever model it runs,
  Claude included. Claude ignores a `review` profile's `sandbox`, so a read-only
  role on Claude through `review` is read-only by its brief alone.
- **No archetypes.** `review` no longer requires one, and the orchestrator
  always writes the full prompt, so a persona configured in `.review.toml` adds
  nothing but a hidden instruction. The `bugs` persona and the hunt's per-mode
  archetype tokens are gone, and a test fails the build on a launch line that
  passes one.
- **No `/goal`.** The `goal` archetype existed to prepend it, on the belief that
  it made an implementer auto-continue until done. It does that only in
  interactive sessions and never did in the spec loop, where the step-4 re-fire
  rule was always what finished the work. That rule is now the stated mechanism
  for every implementer.
- **No `SendMessage` ban in the masters.** The user blocks the tool through
  harness settings where it must not be used, which is deterministic where a
  prose rule is not.
- **What a role needs survives as a property, not a model.** The spec loop's two
  critics must be on different models, because their value is that they do not
  share priors. The implementer is still the falsifiability test of the spec.
- **`spar` is excluded.** Its partner is codex by design: the procedure exists to
  put a different model against the one doing the work, and the user reaches
  every model through the Claude harness.

A test fails the build if any emitted document names a Claude model or an
`Agent(...)` launch, so a prescribed model cannot creep back into a master.

## A Claude agent writes its own report to disk (ruled 2026-09-29)

**Superseded above:** "the orchestrator does the writing" in the hunt's raw
reports ruling.

A hygiene hunt in shepr on 2026-09-27 lost a report, and the Claude Code session
logs show the mechanism. The Opus 5.5 hunter finished and handed back normally.
The orchestrator, also Opus 5.5, then wrote that report verbatim to
`notes/hunt-<scope>.md` as hunt step 5 required, and the write stopped partway
with a safeguard refusal, category `reasoning_extraction`, leaving a truncated
file. The harness then moved the whole session to a fallback model,
`claude-opus-5`, for every later orchestrator turn and every agent launched
afterward, with no prompt to anyone. Both recovery attempts - messaging the
hunters to write out "exactly the report you already produced" - were refused
the same way on the fallback model. A fresh hunter told to write its own report
to the file succeeded. Every refusal was a Claude model reproducing a Claude
agent's long report word for word; no research or reporting turn was refused.

- **`SHARED_REPORT_FILE`:** where a procedure needs a Claude agent's report as a
  file - a harness subagent, or Claude through `review`, which ignores the
  sandbox - that agent writes it. The orchestrator never writes it out, and a
  lost one is replaced by a fresh run, never by asking for it again.
- **Other providers are unchanged.** An orchestrator writing down a codex
  report has never been refused, so the orchestrator still writes any
  non-Claude report from the run's final message. Saving it mechanically with
  `review sessions <ID>` redirected to the file was drafted and dropped: it
  solved a problem nobody had.
- **Three steps changed:** hunt step 5, whose Claude hunters now write their own
  raw report; the spec loop's Claude critics, who write R1 and R2; and
  `resolve full`'s cold review, whose report lands in `notes/cold-review.md` for
  stage 4 to read instead of being restated in its brief. Stage 4 is told to
  leave it out of its commit, and the orchestrator deletes it once the stage
  lands.

A test fails the build if any loop lacks the rule. `spar` does not carry it: its
partner is a codex session, and it launches no Claude agent.

## `review` and `orchestrate flush` calls set a five-hour timeout (ruled 2026-09-30)

The Claude harness kills a background Bash command once its timeout runs out,
and a call that leaves `timeout` unset gets a default that a long `review` run
or a `flush 3300` can outlive. Its tool description also misstates the ceiling:
the real cap is two hours unless the user raises it with an environment
variable. The user has raised it to six. The automatic backgrounding of a
foreground command after two minutes is a separate behaviour and is not what
this addresses.

- **`SHARED_BASH_TIMEOUT`:** every Bash call running `review`, a fresh launch
  or a `review message`, and every Bash call running `orchestrate flush`, sets
  `run_in_background: true` and `timeout: 18000000`. Five hours sits under the
  raised cap and well above the longest recorded step. It is a ceiling set high
  enough that the harness never reaches it, not a budget for the run.
- **All five masters carry it**, `spar` included, since every procedure
  launches `review`. `SHARED_LAUNCH` points at it, so each launch site names
  the timeout.
- **The spec loop's blanket "never set a timeout on anything" now makes an
  exception for it.** Nothing else gets a timeout, and no run is killed for
  being slow.

A test fails the build if any emitted document lacks the rule or keeps the
blanket ban.

**Narrowed 2026-10-26:** the snippet now covers `review` calls only. Only the
spec loop and the light loop roll a flush, so the flush half had `spar`, `bugs`
and `hunt` carrying a rule about a command they never run. Each flush-rolling
master states the same two parameters at its own flush instruction instead, and
the snippet's closing line names five hours as the only timeout, so the flush
calls do not contradict it.

## The loops are named for their mechanism, and waves triages (ruled 2026-10-27)

**Superseded above:** the `resolve` table and the three-mode framing under the
2026-09-20 ruling, the `full` loop wherever it appears, the names `light` and
`serial`, the fixed item-source tokens `{{ITEM_SOURCE}}` and `{{BUG_SOURCE}}`,
and the findings-documents-only intake.

| Command | Master |
|---|---|
| `orchestrate resolve waves` | `resolve-waves.master.md` (was `light`) |
| `orchestrate resolve spec` | `orchestrate.master.md` |
| `orchestrate resolve spar` | `resolve-spar.master.md` (was `serial`) |

**Mechanism names, because weight names drift.** `light` was named relative to
`full`. Once `full` fell out of use, `light` had become the loop every hunt went
into, and the name still called it the lesser one. `serial` did not tell the
loop apart from `spec`, which is also one item at a time. What sets it apart is
the scout and the sparred implementer. `spar` names that, and puts the link to
`orchestrate spar` in plain view. The cost is that `orchestrate spar` and
`orchestrate resolve spar` are one word apart, and the wrong one hands an
orchestrator the solo brief instead of the loop. That was accepted as the price.
`full` is retired rather than renamed: it had stopped being used. A test fails
the build on every retired name, so none of them falls through to whatever now
sits nearest.

**Items come from an explicit list, from any source.** In practice no loop read
items from a fixed place any more. The user names the list every time, from hunt
documents, bz, a todo file or notes pasted into the conversation. Every
`resolve` loop now opens the same way, with `SHARED_ITEMS_FIRST`: ask for the
list, read all of it, and track where each item came from. `SHARED_ITEM_CLOSING`
then closes each item at its source:

- **A findings document:** remove the entry, or rewrite it to the residue.
- **bz:** close or comment, after the commit.
- **A todo file:** remove the line.
- **Pasted notes:** nothing to edit, so the outcome goes in the report.

`{{FINDING_DOCS}}` survives only as where lateral findings are filed and where
the hunt files. The spec loop keeps its goal-shaped intake and refers to "the
item's source" where it named a token.

**The waves loop triages first, with the user.** This is codified from the
user's last twenty sessions, which all opened the same way. The orchestrator
proposes a bucket for every item, the user corrects it, and the user's sort is
final:

- **New feature:** the scope-creep rule, applied at triage.
- **Too deep for a wave:** left at its source and reported for `spec` or `spar`.
  It needs no home of its own, because those loops take an explicit list too.
- **Wave item.**
- **Not worth addressing:** removed. A findings-document entry dropped this way
  owes its code-site comment, which becomes an easy wave item.

The sort is made on each item's text, taken on its face; the orchestrator does
not read code to settle a bucket.

**Complexity, not size, picks the model.** Each wave item is tagged easy, medium
or complex on its face. Fixers come in two tiers, each on a model the user
names: tier A takes one to five easy items, or one to three easy and medium;
tier B takes one complex item, or one complex plus one or two adjacent easy
ones. These are the user's standing counts, and only the user changes them.
The amount of work never moves an item between tags, because a large mechanical
change is well within an easy-tier model. This replaces the single
findings-per-fixer number and the single fixer role in the roster.

Two smaller consequences. The wave of one stays, for a large change that cuts
across crates, packages or modules whatever its tag: the triage sends an item to
`spec` or `spar` for its depth, not its breadth, and a wide item still cannot
share a wave without sharing files. And a fixer is not told its tag: the tag chose its model, and told to the fixer it becomes a
prediction about how hard to look.

**The spar loop's scout brief is spelled out.** It carries the report
instruction, what this session already landed by hash with the rulings carried
forward, and nothing of the orchestrator's own view of the item. A scout handed
a hypothesis inventories the evidence for it.

## Project files, a shared scout, and the spar loop's green agent (ruled 2026-10-29)

From bz orchestrate#2 to #6, filed by piners and pbfhogg sessions running
`resolve spar`.

**Per-project values live in markdown, `projects/<name>.md`.** The name is the
one `brokkr.toml` declares, and `build.rs` embeds every file in the folder. A
master marks a slot with `{{PROJECT_NAME}}`; the text under the file's `# name`
heading, up to the next one, is spliced in there, placed like a shared snippet.
A project without the section gets the slot's default, and an empty block slot
alone on its line takes the line with it. A section with no slot fails the
build, and so does a slot no master uses. Slots are named by role (`scout`,
`gate`, `implementer`, `measure`, `settle-with-user`) rather than by verb, so the
shared scout reads one section in both loops that use it. `HARDCODED` is gone:
`EXTRA_GATES` became the `gate` slot, `SPEC_EXTRA_READS` and `USER_ONLY_EX`
became inline project values with their old defaults, and `FINDING_DOCS` went
entirely - `notes/` is a standard folder in every project and what sits in it at
any moment is arbitrary, so the masters name the folder.

**`SHARED` moved to `shared.md`,** with the same `# name` headings: `# launch` is
`{{SHARED_LAUNCH}}`. The move was checked byte for byte against every emit
before anything else changed. The hunt modes followed, into `hunt/<mode>.md`
with sections filling `{{HUNT_*}}`, checked the same way; the mode list is
now the folder's contents, so no prose is left in Rust strings but the CLI
help.

**`resolve spec` and `resolve spar` share one scout,** the spar loop's inventory
with a depth bar added: the full file log of the footprint and a sweep from the
item's writing to HEAD, implementations and existing tests, `docs/` and
`reference/` named, deleted `notes/` files read from history, and completion
conditions - an absence names its scope, an unfinished search is an "Unchecked"
gap rather than an absence or a task handed on, every finding is followed to how
it settled and marked by where it came from, and the report closes on a
per-category checklist. The spec loop's bz-only ticket search is gone. The
report lands in a location git ignores and the project's checks skip, which the
orchestrator picks per session, so the commit rule no longer carries an
exception for it.

**The spar loop gains a green agent, a rulings ledger and chains.** An item
whose commit is in but whose report hedges on the gate goes to a green agent,
not a fresh implementer; the brief now says the final gate runs after the last
edit of any kind. The orchestrator keeps a rulings ledger on disk for the
session, and each scout forwards from it what bears on its item. An item too
large for one implementer runs as a chain the user chooses, sharing a design
document in `notes/`; deferrals are recorded in the receiving slice's plan as
they happen, and a split is reported to the user rather than judged. No stop
rule: what went wrong on the chain that prompted this was the forecast, not the
length.

**Generic rules every project gets:** a lockfile that changed is committed,
whoever changed it; a limit in a tool the project's instructions say it owns is
filed in bz and not worked around; a change to a binding `docs/` or
`reference/` contract updates the document in the same change.

## `review` becomes `hrafnar` (ruled 2026-11-22)

The launcher was renamed `hrafnar`, and the earlier rulings that name `review`
now mean it. Its CLI changed with it, and the masters follow:

- **`review config` is `hrafnar list`.** `hrafnar list --all` adds each value's
  source. The project file is `.hrafnar.toml`; `hrafnar` still reads a
  `.review.toml`, but this repo's was renamed.
- **`--provider` is `--harness`.** `hrafnar` never fans out: every run is one
  session on one harness, picked from the profile. Fresh launches still pin
  `--harness`, since a profile may define several harnesses and the default
  pick varies by host. The masters keep the word "provider" in prose so it
  does not blur with the Claude Code harness that runs the orchestrator.
- **Profiles hold one entry per harness.** A Claude or maki entry carries no
  `sandbox`, so a read-only role on either is read-only only by its brief.
- **`message`, `sessions`, `incidents` and `--help` kept their names**, and
  `SHARED_REVIEW` is now `SHARED_HRAFNAR`. The gate rejects the old spellings
  in any emit.

## Procedures become packages (ruled 2026-12-01)

**Superseded above:** every master path (`*.master.md` at the repository root,
`shared.md`, `hunt/<mode>.md`), the verb tables under the 2026-09-20 and
2026-10-27 rulings, `projects/<name>.md`, `PROJECT_SECTIONS` in
`src/template.rs`, the authoring-only `## Project variables` section, and the
rule that the project name comes from `brokkr.toml` alone.

| Command | Master |
|---|---|
| `orchestrate resolve waves` | `procedures/core/resolve-waves.md` |
| `orchestrate resolve spec` | `procedures/core/resolve-spec.md` |
| `orchestrate resolve spar` | `procedures/core/resolve-spar.md` |
| `orchestrate resolve swarm` | `procedures/core/resolve-swarm.md` |
| `orchestrate hunt MODE` | `procedures/core/hunt.md`, modes in `procedures/core/hunt/` |
| `orchestrate spar` | `procedures/core/spar.md` |

- **Procedures live in packages.** The bundled base package `core` holds the
  masters, renamed after their verbs, with `shared.md`, the hunt modes and a
  `package.toml` that names each command, its master and help summary, and
  declares the slots with their defaults and docs. Help is generated from the
  summaries. The per-project files became bundled overlay packages under
  `procedures/projects/<project>/<name>/`, laid out as installed overlays are.
- **The binary builds its bundled set through the reader installed packages
  use**, so bundled and installed packages are held to one set of rules.
  `build.rs` embeds every file under `procedures/` and fails on anything
  unreadable rather than dropping it.
- **External packages are rare, and installed under XDG.** Most procedures stay
  in this repository. An installed base may add or replace commands; an
  installed overlay replaces a project's bundled ones. `check`, `install` and
  `list` manage them; `pack` and `uninstall` were left out, since `tar cf` and
  `rm` cover them.
- **The project name gains a flag and a fallback**: `--project NAME`, else the
  nearest `brokkr.toml`, else the git origin's repository name.
- **The slot-usage check and the overlay checks run at load**, not only in the
  tests, so an installed package is held to them.

The format, layering and every validation are in `reference/packages.md`.
