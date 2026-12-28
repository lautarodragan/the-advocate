#!/usr/bin/env bash
# save.sh <project> [name]: a new game that is saved, quit and loaded. Its pictures stay in $OUT/out/save.
. "$(dirname "$0")/../tools/env.sh"; shift; b=$OUT/bld-${1:-final}; rom=$b/$NAME.z64; d=$OUT/out/save; mkdir -p "$d"; cd "$d"; rm -f m*.png
runner "$N64/tests/save.js" "$rom" "$(at "$b" gold)" "$(at "$b" map)" "$(at "$b" talking)" "$(at "$b" frames)" --timeout 145 > log.txt 2>&1 || true
if grep -qa "ASSERT\|EXCEPTION\|CRASH\|missing cache" log.txt || ! grep -qa "^LOADED" log.txt || [ ! -e m11.png ]; then echo "it does not save and load: $d" >&2; exit 1; fi; echo "it saves and loads"
