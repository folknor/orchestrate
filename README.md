# orchestrate

Workflow procedures for running software work through fleets of coding agents,
and the small tool that resolves them.

A procedure is a markdown document an orchestrating agent (Claude Code, usually
with codex partners) reads and follows: how to hunt a codebase for problems,
how to triage the findings with the user, and how to work them in parallel
waves or one deep item at a time. `orchestrate` prints the resolved document
for a command, with shared prose spliced in and project-specific values filled
from an overlay, so each project gets the same procedure tuned to its own
gates, glossary and references.

## Commands

| Command | What it prints |
|---|---|
| `orchestrate hunt MODE` | Reconnaissance: findings only, never fixes. Modes ask different questions - `defect`, `design`, `hygiene`, `verification`, `performance`. |
| `orchestrate resolve waves` | Triage an item list, then fix in waves of parallel agents over disjoint footprints, one review and one commit per wave. |
| `orchestrate resolve spec` | One deep item at a time, spec first. |
| `orchestrate resolve spar` | One deep item at a time, each implementer gated by a codex sparring partner. |
| `orchestrate resolve swarm` | The spar loop with several items in flight at once. |
| `orchestrate spar` | Solo work on hard items with codex as the consensus gate. |

Builtins that emit no procedure:

- `orchestrate transcripts SESSION...` lists the subagents and runs a session
  launched and what each concluded.
- `orchestrate cost SESSION...` reports the tokens a session spent, per stream,
  item and role.
- `orchestrate check`, `install` and `list` validate, install and show
  procedure packages and overlays.

`orchestrate --help` lists everything installed.

## Install

```sh
cargo install --path .
```

`transcripts` and `cost` read session records through
[hrafnar](https://github.com/folknor/hrafnar).

## Packages and overlays

The bundled procedures live in `procedures/core/`. Its `package.toml` declares
each command and the slots a project may fill; an overlay's `values.md` fills
those slots for one project. Extra packages and overlays are installed under
`$XDG_DATA_HOME/orchestrate/procedures/`. The project is taken from
`--project`, else the nearest `brokkr.toml`, else the git `origin` remote, else the working directory's name.

The format and its validation rules are in
[reference/packages.md](reference/packages.md).

## Mods

`mods/` holds Claude Code plugins that back the procedures at the harness
level: keeping an orchestrator's prompt cache warm, reaping subagents'
leftover background tasks, and stopping agents from polling task output
instead of waiting for it.

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or
[MIT](LICENSE-MIT) at your option.
