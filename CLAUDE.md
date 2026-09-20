@AGENTS.md

## The masters

Four workflow documents live at the repo root. Each is a template: the tool
strips its `## Project variables` section, expands the `{{SHARED_*}}` snippets
held in `src/template.rs`, substitutes the tokens, and prints the resolved
document. The masters are the product; `src/` is only the machinery that
resolves them.

| Master | Verb | What it is |
|---|---|---|
| `orchestrate.master.md` | `orchestrate` (default) | The spec loop. Seven steps per item, verbatim prompts, orchestrator owns every commit. |
| `bugs.master.md` | `orchestrate bugs` | The bug-hunt orchestration loop. Rounds a bug report down to landed commits, then a close pass over the arc. |
| `hunt.master.md` | `orchestrate hunt [MODE]` | The reconnaissance phase that produces the reports `bugs` consumes. Findings only, never fixes. Three modes: `defect` (default) asks what is wrong, `design` asks what is in the wrong shape or the wrong place, `hygiene` asks what has more than one owner or is claimed rather than enforced. |
| `spar.master.md` | `orchestrate spar` | Solo work on hard items with a codex session as the consensus gate on every substantive decision. |

`hunt` feeds `bugs`. `orchestrate` and `spar` stand alone.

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
