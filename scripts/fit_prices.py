"""Fit per-token rates (dollars per million tokens) per model to the rows
probe_prices.py prints, by least squares, and report the worst relative
residual. Usage: fit_prices.py ROWS_FILE"""

import sys
from collections import defaultdict


def solve(a, b):
    n = len(b)
    m = [row[:] + [b[i]] for i, row in enumerate(a)]
    for c in range(n):
        p = max(range(c, n), key=lambda r: abs(m[r][c]))
        if abs(m[p][c]) < 1e-30:
            return None
        m[c], m[p] = m[p], m[c]
        for r in range(n):
            if r != c:
                f = m[r][c] / m[c][c]
                for k in range(c, n + 1):
                    m[r][k] -= f * m[c][k]
    return [m[i][n] / m[i][i] for i in range(n)]


def fit(rows):
    k = len(rows[0][0])
    ata = [[0.0] * k for _ in range(k)]
    atb = [0.0] * k
    for x, y in rows:
        w = 1.0 / max(y, 1e-9) ** 2
        for i in range(k):
            atb[i] += w * x[i] * y
            for j in range(k):
                ata[i][j] += w * x[i] * x[j]
    sol = solve(ata, atb)
    if sol is None:
        return None, None
    worst = max(abs(sum(s * xi for s, xi in zip(sol, x)) - y) / max(y, 1e-9) for x, y in rows)
    return sol, worst


groups = defaultdict(lambda: {"split": [], "whole": []})
for line in open(sys.argv[1], encoding="utf-8"):
    f = line.split()
    if len(f) != 10 or f[0] == "model":
        continue
    model, i, o, rd, w5, w1, wall, web, cost, _ = f
    num = lambda s: 0.0 if s == "None" else float(s) / 1e6
    y = float(cost) - 0.01 * float(web)
    if y <= 0:
        continue
    if w5 != "None":
        groups[model]["split"].append(([num(i), num(o), num(rd), num(w5), num(w1)], y))
    groups[model]["whole"].append(([num(i), num(o), num(rd), num(wall)], y))

for model, g in sorted(groups.items()):
    for kind, cols in (("split", "in out read w5m w1h"), ("whole", "in out read write")):
        rows = g[kind]
        if len(rows) < len(cols.split()):
            print(model, kind, "rows", len(rows), "too few")
            continue
        sol, worst = fit(rows)
        if sol is None:
            print(model, kind, "rows", len(rows), "singular")
            continue
        print(model, kind, "rows", len(rows), cols, [round(s, 4) for s in sol], "worst rel", round(worst, 6))
