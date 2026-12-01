# scout

In this project rulings live in commit message bodies and code comments, and
the hunt and bugs documents in `notes/` are written and deleted every hunt, so
the inventory also covers:

- **The commit messages behind the footprint.** The full message of every
  commit that introduced or reshaped the footprint, with each tried, dropped,
  rejected or measured statement quoted, numbers included.
- **Earlier findings, deleted ones included.** Every earlier finding on the
  footprint in current and deleted `notes/` documents
  (`git log --diff-filter=D -- notes/`), the raw `hunt-*` reports as well as
  the `bugs-*` documents. Search by symbol and phrase, never by finding ID:
  IDs restart every hunt. For each, the commit that settled it and what it
  decided. Open backlog entries whose direction the change would enable or
  foreclose are listed too.
- **What moved since the item was filed.** `git log <filing commit>..HEAD`,
  and for each commit touching the footprint or a sibling finding, its
  decisions quoted, declines included, with the code comments it left.
- **The plain-term documentation search.** `docs/`, `reference/`, `README` and
  `CHANGELOG`, searched with the plainest term for the mechanism, not only
  compound terms. One query per command, each reported with what it returned.
- **Reference Lua.** For a finding about a divergence from reference Lua, or
  one naming a reference Lua function, the reference sources in `research/`
  (lua-5.2, lua-5.4, and lua-rs and Luau where present), with the relevant
  code quoted.
