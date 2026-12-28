#!/usr/bin/env bash
# release.sh <project> [name]: the ROM built with -DRELEASE, bld-release: START is Settings everywhere, and nothing of the debug's answers. Its pictures stay in $OUT/out/release.
. "$(dirname "$0")/../tools/env.sh"; b=$OUT/bld-${2:-release}; d=$OUT/out/release; mkdir -p "$d"; cd "$d"; rm -f r*.png
runner "$N64/tests/release.js" "$b/$NAME.z64" "$(at "$b" c_fires)" "$(at "$b" numbers)" "$(at "$b" dbg_ghost)" "$(at "$b" ghosting)" "$(at "$b" talking)" "$(at "$b" map)" --timeout 100 > log.txt 2>&1 || true
grep -aE "^(ok|FAIL|--) " log.txt || true; if grep -qa "ASSERT\|EXCEPTION\|CRASH" log.txt || ! grep -qa "^DONE" log.txt; then echo "the release is not right: $d" >&2; exit 1; fi
