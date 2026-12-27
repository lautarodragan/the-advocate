#!/usr/bin/env bash
# save.sh <project> [rom]: a new game that is saved, quit and loaded. Its pictures stay in $OUT/out/save.
. "$(dirname "$0")/../tools/env.sh"; shift; rom=$(realpath "${1:-$OUT/bld-final/$NAME.z64}"); d=$OUT/out/save; mkdir -p "$d"; cd "$d"; rm -f m*.png
runner "$N64/tests/save.js" "$rom" --timeout 145 > log.txt 2>&1 || true
if grep -qa "ASSERT\|EXCEPTION\|CRASH\|missing cache" log.txt || [ ! -e m11.png ]; then echo "it does not save and load: $d" >&2; exit 1; fi; echo "it saves and loads"
