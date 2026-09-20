# The {{HUNT_MODE}} reconnaissance workflow

{{HUNT_PURPOSE}}

The output is findings, not fixes. Nothing here touches code. A hunt that starts
editing has stopped hunting.

{{SHARED_PREAMBLE}}

## Project variables

| Token | Meaning | Example |
|---|---|---|
| `{{HOST_BLOCK}}` | The `.review.toml` host block that must define the profiles | `[plantasjen.codex.*]` |

{{SHARED_TIERS_RO}}

## The two modes

The procedure below is one procedure. What changes between modes is the question
put to the hunters and where their reports land.

| Mode | Command | The question |
|---|---|---|
| Defect | `orchestrate hunt` | What in this scope is wrong? |
| Design | `orchestrate hunt design` | What in this scope is in the wrong shape, or in the wrong place? |

They are separate hunts, never one hunt with two briefs. A hunter asked for both
returns defects, because a defect is concrete and a structural claim is an
argument, and a reader under a mixed brief takes the cheaper of the two. Run the
one you want.

## Roles

| Role | Who | Sandbox |
|---|---|---|
| Orchestrator | Main session | Full |
| Hunter (Claude) | Claude subagent, background | Read-only in practice |
| Hunter (codex) | `review {{HUNT_ARCHETYPE}} --profile {{CRITIQUE_PROFILE}}` (codex {{CRITIQUE_MODEL}}, {{CRITIQUE_EFFORT}}) | read-only |

- **Orchestrator.** Maps the codebase, cuts it into scopes, drafts the shared
  prompt template, gets it approved, launches the waves, and files what comes
  back. Writes no production code and no findings of its own.
- **Hunter.** Reads one scope and reports on it. Never edits.

{{HUNT_ARCHETYPE_NOTE}}

{{SHARED_PROFILES}}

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

The template opens with one or two sentences saying what the project is and what
it does, because a hunter that has to infer the domain from the code will infer
it wrong. It then states the question:

{{HUNT_BRIEF}}

Rules for the template:

- **Scope the investigation, not the report.** Caps like "under 1500 chars" or
  "max 15 findings" throw away exactly the signal you asked them to surface.
- **Scope where they start, not where they stop.** Say that the scope is where
  the hunter starts and what it is answerable for, and that following a question
  outside it is expected.
- **Do not tell them how to report.** No "label findings as bug/gap/nit", no
  severity taxonomy, no required table. The taxonomy you impose is a set of boxes
  they will fill whether or not the code has anything to put in them.
- **Invite lateral findings up front.** If they notice a bug, an optimization, a
  smell, or anything surprising while doing the scoped work, they should flag it
  even when it sits outside the immediate task.
- **Name the question, not the method.** Say what you want to know. Do not
  describe the procedure for finding out.
- **Do not prescribe tools.**
- {{SHARED_INSTRUCTION_FILES}}
- **Name the reference documents, and say what standing they have.** They record
  how the system is built today and why, so a hunter reading them understands the
  reasoning behind the current shape. Say that in the template, and say the other
  half too: they describe what is, not what should be, and are open to the same
  challenge as the code. A document handed over without that second half reads as
  a ruling, and a hunter will not argue with a ruling.
- **End with the scope.** Everything above it is identical across the wave, which
  is what makes the readings comparable.

State these to the hunters explicitly, verbatim in substance:

{{SHARED_POSTURE}}

These exist because the default posture of a competent reviewer is deference, and
deference is the failure mode of this phase. A hunt that returns nine safe
suggestions has told you nothing you could not have guessed.

## 4. Launch in waves of three

Three hunters per wave, launched together in one message so they run
concurrently, all in the background - no exceptions. Never nested, never in a
worktree - all hunters share the one working tree, which is safe here only
because nothing they do writes to it.

{{SHARED_FORK_BAN}}
A forked hunter arrives carrying the orchestrator's map, the other hunters'
scopes, and whatever the orchestrator already thinks about the code. The value
of a wave is N independent readings, and a fork is not an independent reading.

If a grouping is drawing both a Claude and a codex hunter, the codex side goes
out as a `review` call rather than occupying a slot in the wave.

{{SHARED_LAUNCH}}

## 5. Consolidate, and file what comes back

{{HUNT_FILING}}

A hunt report is a work document, not a contract: it may be wrong, and the bugs
loop's fix pass is told to expect that. So it lands with the project's transient
material, never alongside the durable documents that other work cites as true.

### Every finding gets a stable ID

The heading is `## <PREFIX>-<NNN> - <title>`, the number zero-padded to three
digits and the prefix naming the document rather than the mode - `CON` and `STR`
for the consolidation and structural documents, `BUG` for a bug document, and a
prefix of its own for each further document a hunt files, so that no two IDs in
the project collide. An ID is how a
fix pass, a commit message, a code comment and a later hunt refer to the same
finding without quoting its title, which will be paraphrased the first time
anyone retypes it.

### Every document opens with these four rules, verbatim

```
1. An entry is removed entirely when completely resolved. No historical record
   stays here.
2. Stable IDs never change and are never reused; removal leaves a gap.
3. An entry adjudicated against, verified incorrect, or whose outcome is that no
   action is taken owes comments at the code sites it names - and, where the
   claim touches a documented contract, the relevant `reference/` or `docs/`
   page - before the entry is removed, so the finding is not hunted again.
4. Once all findings are resolved, the file gets deleted.
```

They are the document's own operating rules, addressed to whoever works it down,
so they are copied into the file rather than left in this procedure where that
reader will never see them. Rule 3 is the load-bearing one: a finding that was
looked at and rejected leaves no trace unless something is written at the site,
so the next hunt over that scope reports it again, and the pass after that pays
to adjudicate it again. The comment at the site is what ends the cycle.

The orchestrator's discipline at this stage is almost entirely negative:

- **Do not parrot findings back at the user.** They will read the document. A
  summary of a document that exists is noise, and a summary written from a
  document you skimmed is worse.
- **Do not verify findings.** Verification is the fix pass's job, and it is
  explicitly instructed to leave phantoms alone. A hunt that pre-filters on the
  orchestrator's read of the code substitutes one opinion for N.
- **Do not editorialize.** Do not rank, soften, agree, or disagree. The hunter's
  confidence label is data; yours is not.

Consolidation is the one thing the orchestrator does do, and it is not an
exception to the above: merging two reports of one finding and keeping the fuller
writeup is bookkeeping, while deciding which of two reports is right is the
judgement this step forbids. When they disagree, the entry records both readings.
That the same finding arrived from three scopes goes in as a fact about the
report, never as a verdict on the code.

Findings a hunter raised that belong to no scope - cross-cutting, cross-repo, or
about the process itself - still get filed. An unfiled finding is a finding you
paid for and threw away.

## 6. Commit the reports

One commit, markdown only, on the main branch. This is a deliberate exception to
the usual rule that a markdown change rides along with the code change it relates
to: this phase produces no code to ride with, and the documents are the entire
deliverable. An uncommitted report is one stray `git checkout` away from being a
wave of hunters you paid for and lost.

Commit at the end of the hunt, once every wave has returned and consolidation is
done - not per wave. A half-consolidated set of documents is not a state worth
recording.

## Standing rules

- **The hunt does not fix.** Not even the one-line obvious ones. They go in the
  document like everything else and land through the bugs loop, where they get a
  cold review.
- **The hunt commits the reports and nothing else.** There is no code change to
  make here, so there is none to commit.
- **A grouping with no findings is a result.** Do not send a second hunter at it
  to produce some.
- **Do not tune the template between waves** to chase the findings you wanted.
  One template per hunt, or the waves are not comparable.

{{SHARED_FALSE_COMPLETION}}

A hunt gets off lightly here, because hunters do not write: a false wake cannot
corrupt a tree nobody is editing, and the codex hunters are not affected at all.
What it can do is cost you the finding. Filing a Claude hunter's turn-ending
status line as its report lands an empty scope in the filed documents, and a
grouping with no findings is a result the bugs loop will trust. Wait for the
report. A wave is not complete until every hunter in it has returned one.

{{SHARED_CONSTRAINTS}}
