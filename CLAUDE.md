@AGENTS.md

## The masters

Five workflow documents live at the repo root. Each is a template: the tool
strips its `## Project variables` section, expands the `{{SHARED_*}}` snippets
held in `src/template.rs`, substitutes the tokens, and prints the resolved
document. The masters are the product; `src/` is only the machinery that
resolves them.

| Master | Verb | What it is |
|---|---|---|
| `orchestrate.master.md` | `orchestrate resolve spec` | The spec loop. Seven steps per item, verbatim prompts, orchestrator owns every commit. |
| `bugs.master.md` | `orchestrate resolve full` | The findings loop. Rounds a document down to landed commits, reviewing every round cold, then a close pass over the arc. |
| `resolve-light.master.md` | `orchestrate resolve light` | The same job in waves: parallel fixers over disjoint footprints, one review, one green pass, one commit per wave. No cold review, no close pass. |
| `hunt.master.md` | `orchestrate hunt [MODE]` | The reconnaissance phase that produces the documents `resolve` consumes. Findings only, never fixes. Three modes: `defect` (default) asks what is wrong, `design` asks what is in the wrong shape or the wrong place, `hygiene` asks what has more than one owner or is claimed rather than enforced. |
| `spar.master.md` | `orchestrate spar` | Solo work on hard items with a codex session as the consensus gate on every substantive decision. |

`hunt` feeds `resolve full` and `resolve light`. `resolve spec` and `spar` stand
alone. The `resolve` mode is required: each of the three is a whole procedure, so
defaulting would hand the caller the wrong workflow to run a session under.

Prose that appears in more than one master lives once in `SHARED` in
`src/template.rs`, never duplicated into the masters. Edit it there, and every
document carrying the token gets the change.

## More rules

### Multi-Agent Orchestration

**Always get permission** from the user before launching subagents.

**Do NOT use git worktree isolation for parallel agents.** Worktrees create merge conflicts that silently drop agent work. Instead, launch agents in the same tree with strict file ownership - zero overlap.

Agent coordination rules:
- Each agent gets exclusive ownership of specific files. No two agents touch the same file.
- Agents must read their target file FIRST. Do not replace existing code with placeholders or stub it out.
- Agents must NOT run `brokkr` or `cargo`. The orchestrator validates between agents.

Audit protocol:
- Do not trust agent claims of completion. Verify existence + wiring + behavior.
- Use the 3-pass audit structure: domain-specific verification, then cross-cutting reconciliation (does the new instruction actually dispatch? is the new builtin actually installed?), then editorial normalization.
- Any discrepancies doc should contain only current gaps, not historical records. Remove resolved items entirely.

Subagent prompt rules:
- Scope the investigation, not the report. Caps like "under 1500 chars" or "max 15 findings" throw away signal you asked them to surface.
- Invite lateral findings up front. If they notice a bug, optimization, smell, or anything surprising while doing the scoped work, they should flag it, even when it's outside the immediate task.

### Memory rules

Do not use your Memory functionality. Do not read, write, or update memories. Do not suggest saving things to memory. Durable context belongs in CLAUDE.md or the relevant docs.

### git commit rules

- Always run `brokkr fmt` before a commit.
- Never commit markdown changes alone. Bundle them with upcoming code commits.
- When committing other changes: always tag along markdown files if dirty.
- Write substantive engineering-focused commit messages.
- Has `Cargo.lock` changed? Commit it.
- Never `git push` unless the user explicitly asks. Stop after the commit.
