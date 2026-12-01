#!/usr/bin/env bash
# Emit every procedure for every project with an overlay, so a restructuring
# step can be checked for byte-identical output: run once before, once after,
# then diff the two directories.
#
# Usage: scripts/snapshot-emits.sh BIN OUTDIR
set -euo pipefail

bin=$(realpath "$1")
out=$2
mkdir -p "$out"
out=$(realpath "$out")
root=$(dirname "$(dirname "$(realpath "$0")")")

projects=(orchestrate dellingr elivagar pbfhogg piners)
verbs=("resolve waves" "resolve spec" "resolve spar" "resolve swarm" "spar")
modes=()
for f in "$root"/hunt/*.md "$root"/procedures/core/hunt/*.md; do
	[ -e "$f" ] || continue
	modes+=("hunt $(basename "$f" .md)")
done

for p in "${projects[@]}"; do
	dir="$root/../$p"
	for v in "${verbs[@]}" "${modes[@]}"; do
		# shellcheck disable=SC2086
		(cd "$dir" && "$bin" $v) >"$out/$p--${v// /-}.md"
	done
done
echo "wrote $(ls "$out" | wc -l) emits to $out"
