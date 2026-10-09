# The {{HUNT_MODE}} reconnaissance workflow

{{HUNT_PURPOSE}}

The output is findings, not fixes. Nothing here touches code. A hunt that starts
editing has stopped hunting.

{{SHARED_PREAMBLE}}

## The modes

The procedure below is one procedure. What changes between modes is the question
put to the hunters, and how their findings are consolidated and where they land.

| Mode | Command | The question |
|---|---|---|
| Defect | `orchestrate hunt defect` | What in this scope is wrong? |
| Design | `orchestrate hunt design` | What in this scope is in the wrong shape, or in the wrong place? |
| Hygiene | `orchestrate hunt hygiene` | What in this scope has more than one owner, or rests on an assumption about its host? |
| Verification | `orchestrate hunt verification` | What makes this scope's tests and checks misleading, entangled, or more expensive than they need to be? |

They are separate hunts, never one hunt carrying two briefs. A hunter asked for
both a defect question and a structural one returns defects, because a defect is
concrete and a structural claim is an argument, and a reader under a mixed brief
takes the cheaper of the two. Hygiene and verification lose the same way from
the other end: their findings are individually small, so they lose every contest
with a finding that sounds bigger. Run the one you want.

## Roles

| Role | Writes |
|---|---|
| Orchestrator | Full: the main session |
| Hunter | A Claude hunter, its own report file; otherwise nothing |

- **Orchestrator.** Maps the codebase, cuts it into scopes, drafts the shared
  prompt template, gets it approved, launches the waves, and files what comes
  back. Writes no production code and no findings of its own.
- **Hunter.** Reads one scope and reports on it. Never edits code. A hunter run
  through `review` launches as
  `echo '<prompt>' | review -p <hunt-profile> --provider <provider>` on a
  read-only profile; a harness hunter is a background subagent, read-only because
  its brief says so. Either way its report reaches disk as step 5 describes.

{{SHARED_REVIEW}}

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

{{SHARED_ROSTER}}

For a hunt, the roster question has a second half: **whether several hunters
run per grouping.** Two different models over the same scope disagree usefully;
the cost is roughly double. This is a per-hunt decision, not a standing one.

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
  is what makes the readings comparable. For a Claude hunter, the scope fill also
  names its report path, `notes/hunt-<scope>.md`, and says to reply with nothing
  but `Report written to notes/hunt-<scope>.md.` once it is (see step 5).

State these to the hunters explicitly, verbatim in substance:

{{SHARED_POSTURE}}

These exist because the default posture of a competent reviewer is deference, and
deference is the failure mode of this phase. A hunt that returns nine safe
suggestions has told you nothing you could not have guessed.

{{HUNT_POSTURE_NOTE}}

## 4. Launch in waves of three

Three hunters per wave, launched together in one message so they run
concurrently, all in the background - no exceptions. Never nested, never in a
worktree - all hunters share the one working tree, which is safe here only
because nothing they do writes to it beyond a Claude hunter's own report file.

{{SHARED_FORK_BAN}}
A forked hunter arrives carrying the orchestrator's map, the other hunters'
scopes, and whatever the orchestrator already thinks about the code. The value
of a wave is N independent readings, and a fork is not an independent reading.

A hunter run through `review` goes out as its own call rather than occupying a
slot in the wave.

{{SHARED_LAUNCH}}

## 5. Land each report verbatim, as it arrives

Every report lands at `notes/hunt-<scope>.md` before anything else is done with
it. A Claude hunter writes its own, at the path its scope fill named (see A
Claude agent writes its own report to disk); check the file is there and whole
when the hunter returns, and if it is not, launch a fresh hunter on the same
scope. Any other hunter's report the orchestrator writes to that path from the
run's final message. Either way each scope has exactly one file, so a wave of
three is still safe sharing one tree.

Verbatim means verbatim: the whole report, unedited, in the order the hunter
wrote it. Not a summary, not the parts that looked important, not reordered into
the shape the filed documents will take. A report trimmed on the way to disk has
been pre-filtered on the orchestrator's read of the code, which is the one thing
this phase forbids, and it has been filtered where nobody can see that it
happened.

This is also what makes the phase survivable. A wave of nine reports held only in
the conversation is nine reports one lost or compacted session away from gone,
and the hunters' actual words were never anywhere else. Step 6 then works from
these files rather than from the conversation, so every entry in the filed
documents can be checked against what a hunter wrote rather than against what the
orchestrator remembers of it.

They are working files with a short life: step 7 commits them and then deletes
them in the commit that lands the filed documents. A raw report that outlives
the hunt becomes a second place the same finding lives, and one of the two then
goes stale.

## 6. File what comes back

Written from the raw reports of step 5, not from the conversation.

{{HUNT_FILING}}

Deduplication does not stop at this hunt's own documents. The modes overlap at
their edges - a path helper that production and the test harness share can be
found by a hygiene hunter and a verification hunter alike - so before adding an
entry, check every standing findings document ({{FINDING_DOCS}}, and any
`notes/bugs-*.md`) for the same mechanism. One mechanism is one entry: add this
hunt's account and consequences to the entry already there rather than filing a
second. A demonstrated defect belongs in a bug document, so where a non-defect
entry already describes the same mechanism, move its whole account into the bug
entry and remove it. Two mechanisms that only share a symptom or a location stay
two entries.

A hunt report is a work document, not a contract: it may be wrong, and the bugs
loop's fix pass is told to expect that. So it lands with the project's transient
material, never alongside the durable documents that other work cites as true.

### Every finding gets a stable ID

The heading is `## <PREFIX>-<NNN> - <title>`, the number zero-padded to three
digits and the prefix naming the document rather than the hunt - `## BUG-014 -
Retry loop drops the last error`. Every document a hunt files gets a prefix of
its own, so no two IDs filed by one hunt ever collide.

An ID is how the fix pass and its commit messages refer to the same finding
without quoting its title, which will be paraphrased the first time anyone
retypes it. It lives only as long as its document: the next hunt numbers its own
findings from scratch, so the same ID will name a different finding later.

### Every document opens with these rules, verbatim

```
1. An entry is removed entirely when completely resolved. No historical record
   stays here.
2. Stable IDs never change and are never reused; removal leaves a gap.
3. An entry adjudicated against, verified incorrect, or whose outcome is that no
   action is taken owes comments at the code sites it names - and, where the
   claim touches a documented contract, the relevant `reference/` or `docs/`
   page - before the entry is removed, so the finding is not hunted again.
4. Once all findings are resolved, the file gets deleted.
5. Finding IDs are never written into the code or other documents. They are
   stable only until this document is drained; the next hunt writes new ones,
   and they are never deduplicated through git history. Carry the context
   inline instead.
```

They are the document's own operating rules, addressed to whoever works it down,
so they are copied into the file rather than left in this procedure where that
reader will never see them. Rule 3 is the load-bearing one: a finding that was
looked at and rejected leaves no trace unless something is written at the site,
so the next hunt over that scope reports it again, and the pass after that pays
to adjudicate it again. The comment at the site is what ends the cycle. Rule 5
keeps that comment readable: an ID in it points at an entry that is gone, and
after the next hunt at a different finding wearing the same number.

The orchestrator's discipline at this stage is almost entirely negative:

- **Do not parrot findings back at the user.** They will read the document. A
  summary of a document that exists is noise, and a summary written from a
  document you skimmed is worse.
- **Do not verify findings.** Verification is the fix pass's job, and it is
  explicitly instructed to leave phantoms alone. A hunt that pre-filters on the
  orchestrator's read of the code substitutes one opinion for N.
- **Do not editorialize.** Do not rank, soften, agree, or disagree. The hunter's
  confidence label is data; yours is not.

Merging is the one thing the orchestrator does do, and it is not an exception to
the above: folding two reports of one finding into one entry and keeping the
fuller writeup is bookkeeping, while deciding which of the two is right is the
judgement this step forbids. When they disagree, the entry records both readings.
That the same finding arrived from three scopes goes in as a fact about the
report, never as a verdict on the code.

Findings a hunter raised that belong to no scope - cross-cutting, cross-repo, or
about the process itself - still get filed. An unfiled finding is a finding you
paid for and threw away.

## 7. Commit the reports

Two commits, markdown only, on the main branch, in this order:

1. **The raw reports**, every `notes/hunt-<scope>.md` from step 5, exactly as the
   hunters wrote them.
2. **The filed documents**, adding them and deleting every raw report in the
   same commit.

Two rather than one, and the order is the whole point: a single commit that both
adds and deletes those files leaves them in no tree anywhere, which is to say it
does not record them at all. Committed first, they are in the history for good -
one `git show` recovers what a hunter actually wrote if a filed entry is ever
disputed - while the tree is left holding only the documents the work is done
from.

Committing markdown alone, twice, is a deliberate exception to the usual rule
that it rides along with the code change it relates to. This phase produces no
code to ride with, and the documents are the entire deliverable. An uncommitted
report is one stray `git checkout` away from being a wave of hunters you paid
for and lost.

Both commits go at the end of the hunt, once every wave has returned and the
filing is done - not per wave. A half-filed set of documents is not a state
worth recording.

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

{{SHARED_BASH_TIMEOUT}}

{{SHARED_REPORT_FILE}}

{{SHARED_FALSE_COMPLETION}}

A hunt gets off lightly here, because hunters write nothing but their own reports:
a false wake cannot corrupt code nobody is editing, and hunters run through
`review` are not affected at all. What it can do is cost you the finding. Filing
a harness hunter's half-written report file lands a partial scope in the filed
documents, and a grouping with few findings is a result the bugs loop will
trust. Wait for the real completion. A wave is not complete until every hunter
in it has returned one.

{{SHARED_CONSTRAINTS}}
