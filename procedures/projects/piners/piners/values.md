# scout

In this project the inventory also covers:

- **Verdicts and the manual.** Every verdict `po verdict search` returns for a
  behaviour the item touches, by id, with its status - settled, open, conflict
  or documented - and what it rules. The Pine User Manual entries that bear on
  the item, through `po search` and `po show`, and `po lookup` for any builtin
  the item names.
- **Corpus probes.** Which probes under `corpus/` exercise the footprint, by
  probe id, each with its disposition in `corpus/registry/pins.toml`.

The report ends with a plain yes or no: does an existing record (verdict
evidence, a corpus probe's tvr record, a committed export or corpus feed)
already answer the TradingView question the item turns on? Yes names the record
and what it answers; no names where the scout searched. The implementer starts
from that answer, and no capture is taken for something a record already
settles.

# gate

A change that reaches the backtest path, the corpus harness, data loading or
chart-bar admission also runs
`brokkr run --profile corpus --with corpus-harness corpus -- run --all`, and
every probe must hold its pin. `--profile corpus` is required: the run records
the corpus profile whatever was built. Whoever runs the gate judges whether a change reaches them.
