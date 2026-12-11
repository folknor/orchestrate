"""Collect Claude Code's own cost-state records (per-model tokens with the
cost it computed) from every transcript under a projects folder, to recover
the per-token rates it prices at. Usage: probe_prices.py PROJECTS_DIR"""

import json
import os
import sys

rows = {}
for dirpath, _, files in os.walk(sys.argv[1]):
    for f in files:
        if not f.endswith(".jsonl"):
            continue
        try:
            text = open(os.path.join(dirpath, f), encoding="utf-8").read()
        except OSError:
            continue
        if "cost-state" not in text:
            continue
        for line in text.splitlines():
            if '"cost-state"' not in line:
                continue
            try:
                r = json.loads(line)
            except ValueError:
                continue
            for model, u in (r.get("modelUsage") or {}).items():
                key = (
                    model,
                    u.get("inputTokens"),
                    u.get("outputTokens"),
                    u.get("cacheReadInputTokens"),
                    u.get("cacheCreationEphemeral5mInputTokens"),
                    u.get("cacheCreationEphemeral1hInputTokens"),
                    u.get("cacheCreationInputTokens"),
                    u.get("webSearchRequests"),
                    u.get("costUSD"),
                )
                rows[key] = r.get("hasUnknownModelCost")
print("model in out read w5m w1h wall web cost unknown")
for k, unk in sorted(rows.items(), key=lambda kv: str(kv[0])):
    print(*k, unk)
