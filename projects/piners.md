# scout

In this project the inventory also covers:

- **Verdicts and the manual.** Every verdict `po verdict search` returns for a
  behaviour the item touches, by id, with its status - settled, open, conflict
  or documented - and what it rules. The Pine User Manual entries that bear on
  the item, through `po search` and `po show`, and `po lookup` for any builtin
  the item names.
- **Corpus probes.** Which probes under `corpus/` exercise the footprint, by
  probe id, each with its disposition in `corpus/registry/pins.toml`.

# gate

A change that reaches the backtest path, the corpus harness, data loading or
chart-bar admission also runs `brokkr corpus --all`, and every probe must hold
its pin. Whoever runs the gate judges whether a change reaches them.
