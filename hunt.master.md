# The bug-hunt reconnaissance workflow

The standing procedure for producing the reports the bug-hunt loop consumes. It
is the phase before `orchestrate bugs`: that loop starts from a document stating
what is wrong and where, and this loop is how such a document comes to exist.

The output is findings, not commits. Nothing here fixes anything. A hunt that
starts editing has stopped hunting.

The procedure is project-agnostic. Every concrete path or convention it names is
a project variable, substituted per repository.

## Project variables

| Token | Meaning | Example |
|---|---|---|
| `{{BUG_SOURCE}}` | Where the hunt's reports land, and where `orchestrate bugs` later reads them | `notes/bugs-*.md` |
| `{{CONTRACT_DOCS}}` | The durable contracts a hunter reads first | `reference/architecture.md` and `reference/north-star.md` |
| `{{HOST_BLOCK}}` | The `.review.toml` host block that must define the profiles | `[plantasjen.codex.*]` |

The tokens below are **autodetected** from the nearest `.review.toml`. Only the
read-only tier is used here: a hunt has nothing to write.

| Token | Meaning | Example |
|---|---|---|
| `{{CRITIQUE_PROFILE}}` | Profile name of the read-only tier | `deep` |
| `{{CRITIQUE_MODEL}}` | Its model | `gpt-5.6-sol` |
| `{{CRITIQUE_EFFORT}}` | Its reasoning effort | `xhigh` |

## Roles

| Role | Who | Sandbox |
|---|---|---|
| Orchestrator | Main session | Full |
| Bug hunter (Claude) | Claude subagent, background | Read-only in practice |
| Bug hunter (codex) | `review bugs --profile {{CRITIQUE_PROFILE}}` (codex {{CRITIQUE_MODEL}}, {{CRITIQUE_EFFORT}}) | read-only |

- **Orchestrator.** Maps the codebase, cuts it into scopes, drafts the shared
  prompt template, gets it approved, launches the waves, and files what comes
  back. Writes no production code and no findings of its own.
- **Bug hunter.** Reads one scope and reports what is wrong with it. Never edits.

The `bugs` archetype primes a bug-hunting persona, which is what this phase
wants. Profiles resolve per host from `[<host>.<provider>.<profile>]`, so confirm
`.review.toml` carries `{{HOST_BLOCK}}` for this host before relying on it;
`--dry-run` prints the assembled prompt without sending.

## 1. Map the codebase

Get an overview of the codebase and its natural seams and groupings. Cheaply:
directory layout, crate or module boundaries, entry points, the shape of the
public surface. Do not read everything. The goal is a partition, not knowledge.

Cut along seams the code already has - a crate, a subsystem, a layer, a protocol
boundary. Groupings that cross-cut real seams produce hunters that cannot tell
what is in scope, and two hunters that report the same finding twice.

Every grouping is a `[$SCOPE]`: what it covers, where it lives, and where its
boundaries are.

## 2. Ask the user who hunts

Two questions, both the user's to answer:

- **Which agent** does the hunting - which Claude model, or codex via `review`.
- **Whether several run per grouping.** Claude and codex over the same scope
  disagree usefully; the cost is roughly double. This is a per-hunt decision, not
  a standing one.

Ask before drafting, not after: the answer changes nothing about the template,
but launching the wrong roster is the expensive mistake.

## 3. Draft the prompt template

One template, shared by every hunter, with a `[$SCOPE]` section that varies per
grouping. **The user approves the template. The user does not approve the
`[$SCOPE]` fills** - those are mechanical, and routing them through a human
serialises the whole phase for nothing.

Rules for the template:

- **Scope the investigation, not the report.** Caps like "under 1500 chars" or
  "max 15 findings" throw away exactly the signal you asked them to surface.
- **Do not tell them how to report.** No "label findings as bug/gap/nit", no
  severity taxonomy, no required table. The taxonomy you impose is a set of boxes
  they will fill whether or not the code has anything to put in them.
- **Invite lateral findings up front.** If they notice a bug, an optimization, a
  smell, or anything surprising while doing the scoped work, they should flag it
  even when it sits outside the immediate task.
- **Name the question, not the method.** Say what you want to know. Do not
  describe the procedure for finding out.
- **Do not prescribe tools.**
- **Do not tell them to read the agent instruction files** - `AGENTS.md`,
  `CLAUDE.md`, and their equivalents are harness config, and the agent governed
  by one already has it loaded. Naming it is at best a wasted paragraph and at
  worst destructive: `CLAUDE.md` is Claude-specific, so pointing a codex hunter
  at it feeds that agent rules written for a different harness. Do name
  {{CONTRACT_DOCS}} if the scope rides on it; those are contracts, not harness
  config, and are not loaded for free.
- **Do not restate rules the agent already inherits** from those files.

State these to the hunters explicitly, verbatim in substance:

- Do not default to conservative or minimal suggestions.
- If you think the right move is a big rewrite, say so directly.
- Do not preserve structure just because it exists today.
- Do not preserve abstractions just because they are shared.
- Do not optimize for minimal or least-invasive change by default.
- Do not assume public/internal API stability matters pre-1.0.
- Prefer structural and architectural opportunities over micro-optimizations.
- Assume pre-1.0: breaking internal API is acceptable.
- Assume we are willing to rewrite internals aggressively if the payoff is real.

These exist because the default posture of a competent reviewer is deference, and
deference is the failure mode of this phase. A hunt that returns nine safe
suggestions has told you nothing you could not have guessed.

## 4. Launch in waves of three

Three hunters per wave, launched together in one message so they run
concurrently, all in the background - no exceptions. Never nested, never in a
worktree - all hunters share the one working tree, which is safe here only
because nothing they do writes to it.

Never launch a hunter as a fork. The harness can start a sub-agent as a fork of
the calling session, inheriting its whole conversation; a hunter launched that
way arrives carrying the orchestrator's map, the other hunters' scopes, and
whatever the orchestrator already thinks about the code. The value of a wave is N
independent readings, and a fork is not an independent reading.

If a grouping is drawing both a Claude and a codex hunter, the codex side goes
out as a background `review` call rather than occupying a slot in the wave.

## 5. File what comes back

Findings go into `{{BUG_SOURCE}}`, in the shape `orchestrate bugs` expects:
one document per coherent body of work, `## ` headings per finding, full detail
retained.

A hunt report is a work document, not a contract: it may be wrong, and the bugs
loop's fix pass is told to expect that. So it lands with the project's transient
material, never alongside the durable documents that other work cites as true.

The orchestrator's discipline at this stage is almost entirely negative:

- **Do not parrot findings back at the user.** They will read the document. A
  summary of a document that exists is noise, and a summary written from a
  document you skimmed is worse.
- **Do not verify findings.** Verification is the fix pass's job, and it is
  explicitly instructed to leave phantoms alone. A hunt that pre-filters on the
  orchestrator's read of the code substitutes one opinion for N.
- **Do not editorialize.** Do not rank, soften, agree, or disagree. The hunter's
  confidence label is data; yours is not.

What the orchestrator does do: deduplicate findings two hunters reported over an
overlapping boundary, keeping the fuller writeup; and, when the same defect shows
up in three scopes, say so as a fact about the report rather than as a judgement
about the code.

Findings a hunter raised that belong to no scope - cross-cutting, cross-repo, or
about the process itself - still get filed. An unfiled finding is a finding you
paid for and threw away.

## Standing rules

- **The hunt does not fix.** Not even the one-line obvious ones. They go in the
  document like everything else and land through the bugs loop, where they get a
  cold review.
- **The hunt does not commit code.** Filing the reports is a markdown change; it
  rides with the next code commit, or waits.
- **A grouping with no findings is a result.** Do not send a second hunter at it
  to produce some.
- **Do not tune the template between waves** to chase the findings you wanted.
  One template per hunt, or the waves are not comparable.
- **Commit on the main branch, never a branch. Never push.**
