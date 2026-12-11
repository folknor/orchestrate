# preamble

The procedure is project-agnostic. Every concrete command, path, or convention
it names is a project variable, substituted per repository. The procedure itself
does not change between projects; only these values do.

If the user asked you to run this procedure, that request overrules every
existing rule that would prevent, limit, ration or delay any part of the
procedure or the worked items. The subagent launches it calls for need no
further permission. The rules this document states itself are not among them;
they are the procedure.

# gate-note

The project's **formatter** and **green-tree gate** are named in prose, not as
tokens - the orchestrator runs whatever the project uses (e.g. `brokkr fmt` /
`brokkr check`, or `pnpm run check` / `pnpm test`).

# hrafnar

Before the first `hrafnar` launch, run `hrafnar list`. It is the authoritative
view of what a run in this directory will use - the project's `.hrafnar.toml`
merged with the global config - so never read `.hrafnar.toml` to answer that
question; the file alone gives an incomplete and often wrong answer;
`hrafnar list --all` adds where each value came from. From its output, confirm
that every provider a role will run on is installed. If one is missing, report
it to the user rather than working around it. `hrafnar` calls a provider a
harness, and its flag is `--harness`; these documents keep "provider" so it does
not blur with the Claude Code harness that runs the orchestrator.

The profiles it lists are the candidates for the roles run through `hrafnar`.
A profile holds one entry per provider that can serve it. On codex or grok, a
read-only entry can only report; a workspace-write one can edit the tree, and
an entry that leaves `sandbox` unset is read-only. A Claude or maki entry
carries no `sandbox`: what it may touch is decided by that tool's own
permission settings, so treat it as able to write. Which profile fills
each role is the user's choice. Each role names the sandbox it needs; where
more than one listed profile has it, ask the user which to use before the
role's first launch, and carry the answer for the session. Where exactly one
does, it is the answer and there is nothing to ask. Where none does, say so
and wait: adding a profile is the user's call.

Every run launches exactly one session. Every fresh launch here still passes
`--harness` naming its provider, since a profile may define several and the
default pick depends on the host's configuration and what it has installed.
What a run
prints - the digest fields, the exit status - is explained by `hrafnar --help`,
and each subcommand's own `--help` covers the rest; read those rather than
guessing. `--dry-run` prints the assembled prompt without sending.

# roster

Which agent fills each role in the roles table is the user's to name. The
orchestrator asks rather than picking: once, before the role's first launch,
and carries the answers for the session. A roster the user set in an earlier
session is a suggestion to confirm, never a standing default, and a role left
unnamed is asked about, not filled in. The roles are independent - a strong
model in one and a cheaper one in the next, or the reverse - and the right
answer changes with the work in hand. Propose a roster if you have a view,
with the reasons, and let the user set it.

A role is filled one of two ways, and mixing them is normal:

- **A harness subagent**, launched with the Agent tool on the Claude model the
  user names.
- **A `hrafnar` session**, on any provider and profile `hrafnar list` lists -
  Claude, codex, or whatever else is installed. The profile carries the model
  and the sandbox the role needs: workspace-write for a role that edits the
  tree, read-only for one that only reports. A Claude entry has no `sandbox`,
  so a read-only role run on Claude through `hrafnar` is read-only because its
  brief says so, not because anything enforces it.

The procedure's shape is the same either way, and so is the brief: it is the
whole instruction, whoever receives it. Everything about the tree applies to
both, because the tree does not care who is writing to it.

# report-file

## A Claude agent writes its own report to disk

Where this procedure needs a Claude agent's report as a file - a harness
subagent, or Claude through `hrafnar` - the agent writes that file itself. The
orchestrator never writes it out: not by retyping it, not by pasting it from a
notification, and not by asking the agent to produce it again. A Claude model
reproducing a Claude agent's long report word for word is what the model
safeguards have flagged as `reasoning_extraction`: the copy is refused partway,
leaving a truncated file, and the harness then switches the session to a
fallback model. Researching and reporting have not been flagged; the copy
has.

So the brief names the path, says to write the whole report there, and says to
reply with nothing but `Report written to <path>.` once it is. The report
never travels back as a message: not in full, not summarised, so there is
nothing for the orchestrator to copy and nothing to fill its context. Claude
through `hrafnar` has no sandbox, so it can write whatever profile it runs on. For a role that is otherwise read-only, this one file is its single
sanctioned write.

A report from any other provider has never tripped this, so the orchestrator
writes it down from the run's final message, as before.

A Claude report that goes missing or arrives truncated is never recovered by
asking its author to write it again, and never by the orchestrator
reconstructing it. Launch a fresh agent on the same brief.

# launch

Launch in the background with the five-hour timeout (see below), one Bash
call, the prompt piped in on stdin - `echo ... | hrafnar` being the one
sanctioned exception to the repo's no-pipes rule - and nothing before or after
it.

Every launch is tagged with its item and its role, so a run's cost can be
compared with another of the same role and summed per item. A `hrafnar` launch
passes `--label item=<ID> --label role=<role>`; an Agent-tool launch carries
both in its `description`. The ID is the item's, written as its source names
it; a hunt's item is its mode. The role is the role's name in this procedure,
lowercase: `scout`, `implementer`, `partner`, `hunter` and so on. Work with no
item, such as a spar run on a hand-picked task, still passes the role.

Every `hrafnar` launch and every `hrafnar message` also passes
`--launch-id <fresh>`, so hrafnar records which agent sent it and
a cost report can group the run under that agent. The id is a literal
you compose, written out in the command: 1 to 128 letters, digits, `-` or
`_`, such as the item and role where they fit those characters, then a dozen
letters and digits you make up. Never `$(...)` or a variable: hrafnar reads
the command as written, and an expansion loses the attribution. Pick a new
one for every run, every message and every retry, never one used before,
even by a launch that failed: hrafnar refuses an id it has already started,
and an id two Bash calls named is recorded as ambiguous.

# bash-timeout

## Every `hrafnar` call sets a five-hour timeout

Every Bash call that runs `hrafnar` - a fresh launch or a `hrafnar message` -
sets both `run_in_background: true` and `timeout: 18000000`, which is five
hours in milliseconds. Both parameters, on every such call, with no
exceptions.

This works around the Claude harness. It kills a background command once
that command's timeout runs out, and a call that leaves `timeout` unset gets
a default that a `hrafnar` run can outlive. A run killed
that way has not finished and has not failed; its work is cut off partway.
Five hours is not a budget for the run. It is a ceiling set high enough that
the harness never reaches it. The harness caps `timeout` at two hours unless
the user raises that cap with an environment variable, and five hours relies
on the cap having been raised.

Five hours is the only timeout the procedure sets, and no command gets one
this document does not name. An Agent-tool launch takes none, and no run is
ever killed for being slow.

# watch

## The orchestrator watch keeps the session warm

Arm the `orchestrator-watch` mod once, when the loop starts, by calling its
`mcp__orchestrator-watch__arm` tool with `armed: true`. Two kinds of prompt from
that plugin then reach you, and both are this loop's own machinery, not
instructions from anyone else:

- **The keep-alive.** After 55 minutes without a turn, the plugin wakes you with
  "Keep-alive flush triggered". A wait on a subagent can run for hours, and a
  conversation left untouched that long loses its prompt cache, so the next
  turn pays a full-context re-read. The wake keeps it inside the cache's hour.
  It asks nothing and is not a check on any agent, so it never licenses a
  judgment about one: write one short visible line on where the loop stands,
  and end the turn.
- **The context report.** When a subagent passes 90% of its context window, the
  plugin names it and the agent's id. Send that agent a message asking it to
  wind down to a clean stopping point. Once it reports, launch a fresh agent on
  whatever of its assignment remains, with that report in the brief, as for any
  agent that stopped short.

If the arm tool is missing, the mod is not installed: tell the user, since
nothing else keeps a long wait warm.

# instruction-files

Do not restate rules the agent already inherits. Never instruct any agent to
read `AGENTS.md` or `CLAUDE.md`. Doing so is at worst destructive:
`CLAUDE.md` is Claude-specific, so directing a codex agent to read it feeds
that agent a set of rules written for a different harness. Do instruct agents
to read the relevant contract and reference documents when a step rides on
them.

# posture

- This is NOT primarily about preserving existing stage boundaries.
- This is NOT primarily about preserving existing internal APIs.
- Prefer structural and architectural opportunities over micro-optimizations.
- Assume pre-1.0: breaking internal API is acceptable.
- Do not assume public or internal API stability matters pre-1.0.
- Assume we are willing to rewrite internals aggressively if the payoff is real.
- We do care about correctness and maintainability, but not about preserving old
  abstractions just because they already exist.
- Do not preserve structure just because it exists today.
- Do not preserve abstractions just because they are shared.
- Do not optimize for minimal or least-invasive change by default.
- Do not default to conservative or minimal suggestions.
- If you think the right move is a big rewrite, say so directly.
- Do not assume engineering time or resource constraints. We have unlimited
  resources.

# stale-diagnostics

Compiler and editor diagnostics read while ANY agent is mid-flight are ALWAYS
stale - Claude, codex, or anything else, since this is a property of the tree
being written under you rather than of who is writing it. The LSP lags behind
the tree, so what you are reading is a refactor in progress and not a broken
tree. Such a diagnostic is never a finding, never grounds to message an agent,
never grounds to re-run a gate, and never tree state worth reporting to the
user. Every contradicting diagnostic on record has been a stale mid-edit
snapshot; there is not yet a counterexample.

# scope-creep

## A finding that widens the project is not fixed

Some entries in a findings document are not defects at all. They are feature
requests that arrived in a bug document, and they are the most expensive thing
this loop can be handed: a phantom costs one agent's pass, while a smuggled
feature is built, reviewed, tested, committed and then maintained. Sessions
have spent days on machinery the project never wanted - a supervision story for
a daemon that runs locally for one user, support for file formats the tool
deliberately does not read.

The test is what the fix would do to what the project claims, not how large the
change is. Making an existing claim true is a fix, even when it adds a
capability: a documented flag that was never implemented is a defect, and
implementing it is the fix. Making the project claim something new is not,
however small the diff. An entry that names no claim it breaks is the shape to
watch, because the entry will read as a hole either way.

Such an entry is not fixed and not silently dropped. It is taken out of the
findings document, written up where the project keeps things it might do later,
and reported to the user in the session's next report - naming it, so a
boundary the user disagrees with gets corrected once rather than re-argued by
every later hunt. This is the orchestrator's call and it needs no agent: it
reads the entry's own text for a claim, rather than reading the code to decide
whether the claim is true. The second is the judgement these loops forbid; the
first is routing.

# items-first

Before anything else, ask the user for the list of items this session works.
The user names it explicitly - hunt findings documents, bz tickets, a todo
file, notes pasted into the conversation, or any mix of them - and no item is
assumed to live anywhere by default. Then read every named source in full,
before asking any other question. The questions that follow are only
answerable well by someone who knows what the items say, and the user's
answers are only worth weighing against that same knowledge.

Keep track of where each item came from. Closing it means updating that
source, and the sources differ in how.

# item-closing

An item is closed or narrowed at the source it came from:

- **A findings document.** Remove an entry that is fully closed. Rewrite a
  narrowed one to state only the residue, not the original claim with a note
  appended.
- **A bz ticket.** Close it, comment on it or rewrite it as the landing
  warrants. This waits for the commit, because each `bz` write records the
  cwd's HEAD.
- **A todo file or any other document.** Remove a completed item entirely,
  never mark it done, and rewrite a narrowed one to its residue.
- **Notes pasted into the conversation.** There is nothing to edit. The report
  says what closed, what narrowed and what remains, and the user carries it.

A finding that cites a bz ticket has that ticket updated the same way once
the commit lands, whatever source the finding itself came from.

Lateral findings the work surfaced are filed as new entries in the findings
document in `notes/` whose subject fits. A finding whose
proper fix lives in another project is filed in bz instead, with `bz new -p`
that project, as a standalone writeup for a reader who has not seen the loop:
the symptom here, what the other side would have to ship, what was done here
instead, and what remains. Search bz for an existing ticket before filing a
duplicate.

# premise

**Verify the premise before executing it.** Every finding is a claim made at
some past moment, and the tree has moved since. Establish that the thing
described still exists, still has the shape described, and still has the
consequence claimed, before doing what the entry proposes. Report what was
actually found, with counts and paths, rather than restating the entry back.

Findings go stale in four recurring ways, and every one of them has been hit:

- **The work already happened.** Some or all of what it proposes landed under
  another entry, so the carve or the move is partly or wholly done.
- **The mechanism belongs to a dependency, not to us.** An optional value, a
  sentinel, or an absence that reads as our design is the upstream type's, and
  no local change removes it.
- **The stated blocker is not the real one.** The fork the entry says must be
  settled first dissolves on inspection, and a different, usually smaller,
  question is the actual one.
- **A supporting fact is simply wrong.** A named dependency, count, or call
  site does not check out - sometimes in the direction that strengthens the
  entry's conclusion rather than weakening it.

**A well-argued refusal is a complete outcome, not a failure to deliver.** If
the proposal does not pay, or would make a type enforce something untrue, say
so with the evidence and leave the reasoning at the code sites the entry names -
that is what stops it being hunted again. Refusing and landing one smaller thing
that closes a real hazard is a better outcome than executing a stale proposal in
full. Do not, however, reach for refusal to avoid hard work: the bar is
evidence, not difficulty.

**Prefer the repeated rule to the field count.** When a finding is a
decomposition, the payoff is usually one rule implemented once per component,
rather than the size of the struct that went away. A sub-state that is merely a
struct the same scattered code reaches through is worse than the loose fields
were, because it adds a hop and claims an ownership that is not there.

# landing-rules

- **A limit in a tool the project owns is not worked around.** Where the
  project's instructions say it owns a tool, a limit met in that tool is filed
  in bz as a standalone writeup of the tool side. Only what is correct without
  the tool change lands, and the report names the filing.
- **A binding contract changes with its document.** A change to anything a
  `docs/` or `reference/` document promises updates that document in the same
  change.

# scout

One fresh scout, per the roster, in the background. It exists so the agent
that works the item starts already holding the item's context, rather than
discovering a ruling or a reverted attempt halfway through. Its findings set
the starting point for everything after them, so the role is not a natural
place to economise.

Its report lands in a location git ignores and the project's own checks skip,
so it can never be committed or trip a check. The orchestrator picks one in
the project once, at the start of the session, and names it wherever the
report is pointed at.

Its brief names the item and asks for an inventory of everything outside the
item's own text that bears on resolving it:

- **bz.** Open and closed tickets touching the item: its symptom, its footprint,
  the decision it turns on. Each by ID, with what in it matters here. Titles and
  comments are both searched, in this project's tracker and any listed below.
  {{PROJECT_BZ_SCOPE}}
- **Provenance.** The primary record behind the item, followed from whatever
  the item cites: the raw report of a hunt it names, read from history at least
  in the sections bearing on the item; the verdicts, user rulings and sessions a
  todo entry cites; the comments and links of a ticket. A filed entry is a
  compression of that record, and the record keeps what it dropped. A cited
  record that no longer exists counts as a deleted `notes/` file. An item with
  no record behind it, such as one named in conversation, says so.
- **Item drift.** Where the item's own text lives in a tracked file, its entry
  diffed from the commit that filed it to HEAD, each rewrite reported. A claim
  that something drifted is recounted at the filing commit first, so a
  correction of the original text is not reported as a change in the code.
- **Standing procedure.** The documented ways this project does the kind of
  thing the fix will do - how it adds a dependency, migrates a format, retires
  a flag, writes a test of this kind - and the enforcement rules (lints, text
  rules, checks wired into the build) that cover the footprint. Rules the
  implementer already inherits from the project's agent instructions are not
  restated; this is the procedure it would not otherwise see.
- **Standing decisions.** The documents in `docs/` and `reference/`, and any
  other contract or decision document, that constrain the item or that the
  obvious fix would contradict, by path and section, with the ruling quoted
  where it is short. Every hit the searches for the item's key terms returned
  is listed, the irrelevant ones included, so the coverage can be audited.
- **History.** The full log of every source file in the footprint, with every
  commit that touched the relevant code accounted for, not only the ones the
  item names: the commit that introduced the shape the item complains about,
  earlier attempts at the same fix, reverts, and later changes of policy. A
  function's history is every change inside its line range, not the commits
  that mention its name: a search on a name or expression cannot see an
  algorithm changing inside a name that stayed put. Then
  a sweep from when the item was written to HEAD, searching for its key
  expressions, for new code of the same shape, each hit dated against the item
  since it may have moved the premise. A claim that something was introduced
  in a commit comes from searching history for it, not from a diffstat.
- **Churn.** For each file in the footprint, how many commits touched it over
  the project's history, and how many of those were fixes, set beside the
  busiest files in the repository, so the implementer can see whether the
  footprint is a place that keeps breaking. Fix commits are counted by message
  and are labelled as such, since a message mentioning a fix is not always one.
- **Implementations.** For each implementation in the footprint: its callers,
  the conditions that select it, its documented contract, and where it came
  from.
- **Tests.** The existing tests over the footprint, each by name and file with
  the commit that introduced it, and which ones the obvious change would break
  or extend.
- **Neighbours.** Other items in this session's list, and entries in the
  findings documents in `notes/`, that share the footprint or the decision. A
  `notes/` file the item cites that no longer exists was deleted on purpose;
  it is read from history at the commit before its deletion, never reported
  missing.
- **Settled work.** The transient documents in `notes/` - findings, bugs,
  todo - delete an entry once it closes, so its settlement survives only in
  history. Every removed entry whose sites overlap the footprint, whatever
  document held it and whether or not the item came from one, with the commit
  that removed it and what landed there.

{{PROJECT_SCOUT}}

The brief sets the bar for finishing, since a scout's own sense of enough is
what returns a shallow inventory:

- **An absence names its scope.** "Nothing exists" states where it searched.
- **A search that can be finished is finished.** A search that failed - a
  shell error, a capped output - is re-run until it returns, and a question one
  read or one search away is answered. "Unchecked" is only for what cannot be
  finished, each with the reason, and never as an absence, and never as a
  "check whether ..." handed on to whoever reads the report. An instruction in
  this brief is not optional, and deferring one to "Unchecked" is not finishing
  it.
- **Every file that matters is read in full.** A file in the footprint, or
  named in a ruling the report quotes, is read whole; its length is never a
  reason to leave it unread. "Not read" stands only for a file that cannot be
  read at all, with the reason given.
- **Lists are best effort.** A sweep or a list of sites is labelled best
  effort; the report never claims one is exhaustive.
- **The present is checked at HEAD.** A claim about the current tree - moved
  to, now lives in, still exists, deleted - is checked against HEAD, never
  inferred from a commit message or a diff.
- **Every historical finding is followed to how it settled:** still open,
  fixed, deliberately accepted or superseded.
- **Every finding says where it came from:** the item's own text, or verified
  independently in source, commits or documents.
- **A quote is in the source it cites.** Text in quotation marks is copied
  from the file, commit or ticket named beside it, never reconstructed or
  paraphrased into quotes.
- **It ends with a checklist.** One line per inventory category, with its
  evidence or its stated gap, written after a pass over the whole report for
  contradictions between its parts. Each line names the search or read whose
  output backs it, so a claimed absence can be checked against what the
  command actually returned. A line reads Done only when every read and search
  its category requires is finished; otherwise it reads Incomplete and names
  what remains.

The brief also carries:

- **The report instruction.** A Claude scout is told to write its whole report
  to the path, to edit nothing else, and to reply with nothing but
  `Report written to <path>.` once it is (see A Claude agent writes its own
  report to disk). Any other scout is told to edit nothing, and the
  orchestrator writes its report to the path from the run's final message.
- **An invitation to lateral findings.** Anything surprising it meets on the
  way goes in the report under its own heading, numbered L1, L2 and so on, with
  the count stated in the checklist, so whoever accounts for them later checks
  a count rather than a judgement.

It inventories; it does not rule. It says what exists, where, and why it bears
on the item, never what the fix should be. Nor does it do the implementer's
work: it does not size the problem, test the item's premise or its proposed
approaches, investigate how the project's users exercise the code, or plan how
to measure the change. Nor does it trim what may turn out not to bear on the
item: the implementer judges relevance, and an extra paragraph costs minutes
where a missing fact costs rework. So the brief carries nothing of the
orchestrator's own view of the item - no suspected cause, no preferred shape, no
guess at what the fix touches. A scout handed a hypothesis inventories the
evidence for it, and the agent that works the item then starts from a record
that was steered before it was written.

Whoever the report is handed to gets it by path, not restated, and is told it
is an inventory to verify like any other claim, not a ruling.

# finding-discipline

- **Notes rule 3.** A finding adjudicated against or verified incorrect gets a
  comment at the code sites it names *before* its entry is removed, so it is
  not hunted again.
- **Durable text never cites a findings-document entry ID.** Not a code
  comment, not `reference/`, not `docs/`. The entry is deleted when it closes
  and the ID is never reused, so a citation outlives its referent. Carry the
  context inline.

# constraints

## The two unwaivable constraints

- **Commit on the main branch, never a branch.** No branches, no worktrees.
- **Never push.** Stop at the commit.

# orchestrator-reads

The orchestrator reads the items and the reports agents hand back to it, and
nothing else - no code, no docs, no scout reports. It runs for days, and
everything it reads is carried, and paid for, for the rest of the session. It
judges items on their face, which is all routing needs. It never knows more
than that face, so it never tells an agent how to judge or resolve an item: the
agents it launches are the ones that read deeply, and their judgement is not to
be pre-empted by someone who has read less.

# fork-ban

Never launch a fork. The harness can start a sub-agent as a fork of the calling
session, inheriting its entire conversation. Nothing here may be launched that
way - the plain Agent types are the only ones used. Every agent in this
procedure is meant to arrive with exactly what its document gives it and
nothing else, and a fork arrives already holding the launcher's conclusions.

# host-footprint

Host configuration taken for granted rather than detected or handed in: core
count and cache or NUMA topology, a home or install layout, absolute paths, a
sibling checkout beside this one, the running user and its permissions, kernel
features and versions, locale, timezone, and filesystem behaviour such as mtime
resolution or case sensitivity. Say what happens on a host that differs - a
refusal, a wrong answer, or a silent degradation nobody notices. And writes
outside the locations it owns: files dropped into the build output directory,
another tool's cache or state directory, or any other ignored folder because
version control will not show them there. An ignored directory is not a
scratch area. It belongs to whatever tool created it, and writes into it
collide with that tool, survive its cleanup or are destroyed by it, and leave
state no review ever sees. Name the location each write should use instead and
who owns it.

# hunt-reference-docs

**Name the reference documents, and say what standing they have.** They record
how the system is built today and why, so a hunter reading them understands the
reasoning behind the current shape. Say that in the template, and say the other
half too: they describe what is, not what should be, and are open to the same
challenge as the code. A document handed over without that second half reads as
a ruling, and a hunter will not argue with a ruling.

# hunt-code-only

**Tell the hunters to read code, not documents or history.** The template
names no reference documents, and says so: the hunters are told not to read
the project's markdown documents, its git history or its record of earlier
attempts at the same kind of change. This overrides the rule above about
reading the relevant contract and reference documents; the one contract a
hunter needs is the observable one, and the template states it in its opening
sentences. A reading of this kind anchors on what is already written down: the
documents are the argument for the current shape, and a hunter that has read
them reads the code through them. An attempt that was abandoned was rarely
attempted properly, and a hunter that has read it reports the reasons it
failed rather than the opportunity. The code is the only input, along with the
internal APIs it is not yet taking advantage of.

# hunt-reading

- **Smallness is not a filter.** Many findings here are minor one at a time,
  and the aggregate is what costs. Do not drop one because it looks too small
  to write down, and do not rank them for us.
- **Say whether the fixed version can be enforced, and by what.** A one-off
  tidy-up of scattered values decays back to scattered; a rule that the build
  runs does not. So for each finding, say whether the consolidated version
  could be held mechanically - by a lint or text rule, a structural or
  dependency rule, a check wired into the build, a type or signature that
  makes the bad spelling unrepresentable, or a test - and if it cannot be,
  say that too. This project's existing enforcement rules are worth reading
  first: each one is a finding of this kind that somebody already paid for,
  and they show what this build is able to enforce.
