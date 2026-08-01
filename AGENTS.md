# AGENTS.md

## Rules

### General rules

- Don't use gremlins! Em-dash, en-dash, strange quotes, whatever - they're all verboten.
- Don't remind the user of the rules. They wrote them, so they know them.
- The user can exempt you from any rule at any time.

**Exit-code convention.** Failure paths use `bail!` (anyhow renders the error and exits 1 with a message).

### Document folders

The standing layout, across every project. Three folders, and the split is by
durability first, audience second.

| Folder | Contents | Rule |
|---|---|---|
| `reference/` | Internal durable material - architecture, invariants, protocol contracts | Citable from source as a source of truth. What it says must be true. |
| `docs/` | End-user facing durable material, hand-written, served as GitHub Pages | Same must-be-true rule, different audience. |
| `notes/` | Transient - todo lists, future plans, hypotheticals, bug reports, work documents | No truth guarantee. Nothing cites it. |

`reference/` and `docs/` are both durable and both binding; they differ only in
who reads them. `notes/` is neither, which is the whole point of keeping it
separate: a document that may be wrong must not sit where a document that must be
right is expected.

Bug-hunt reports are work documents, so they live in `notes/` - this is what
`{{BUG_SOURCE}}` resolves to. Not `plans/`, which is not one of the three.

**Root-level convention files are exempt.** `AGENTS.md`, `CLAUDE.md`, `README.md`,
`LICENSE`, `CHANGELOG.md` and their kin are found by tooling and by convention at
the repository root, and stay there. The three folders govern documents we chose
where to put, not files whose location is dictated.

The `*.master.md` files are likewise exempt, for a different reason: they are not
documentation of this project, they are its payload, embedded at build time by
`include_str!`. They sit next to `Cargo.toml` as build inputs.

### Bash rules

This is the single source of truth for Bash rules in this project. The project CLAUDE.md imports these via `@AGENTS.md`.

- Never chain commands with `&&`.
- Never chain commands with `;`.
- Never chain/pipe commands with `|`. Exception: piping into `review` is allowed.
- Never capture stdout into env vars (`UUID=$(...)`).
- Never read or write from `/tmp`. All data lives in the project.
- Never run raw `cargo`, `curl`, `pkill`. Use `brokkr`.
- Never use `sed`, `find`, `awk`, `head`, `tail`, or complex bash commands.
- Never run `find /` (scans the full filesystem).
- Never run `git` with `-C <path>`.
- One Bash() invocation === one command.

### git commit rules

- Always run `brokkr fmt` before a commit.
- Never commit markdown changes alone. Bundle them with upcoming code commits.
- When committing other changes: always tag along markdown files if dirty.
- Write substantive engineering-focused commit messages.
- Has `Cargo.lock` changed? Commit it.
- Never `git push` unless the user explicitly asks. Stop after the commit.

## Commands

Use `brokkr` (not `cargo`) for check/test. Output is filtered by default.

- `brokkr check` - gremlins + clippy + all tests
- `brokkr check --all` - show every diagnostic, no cap
- `brokkr test <NAME>` - release-mode focused single-test runner. `<NAME>` is a case-sensitive substring filter. Streams the test's own stdout/stderr live.
  - `-N, --repeat <N>` - run the test N times (flaky-test hunting).
  - `--raw` - bypass output filtering.
  - `--debug` - build/run in dev profile (faster compile, when release-LTO time dominates).

Single-crate workspace, so `-p` is unnecessary.
