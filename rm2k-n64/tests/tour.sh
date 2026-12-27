#!/usr/bin/env bash
# tour.sh <project>: every map of the game on a console with 4 MB and libdragon's validator, in four parts at once, each a few maps into the next. Fails if a map does not load, or anything is wrong.
. "$(dirname "$0")/../tools/env.sh"
n=$(python3 -c 'import sys; print(int.from_bytes(open(sys.argv[1],"rb").read(4),"big"))' "$OUT/fs/doors.bin"); part=$(( (n + 3) / 4 )); bad=0
for k in 0 1 2 3; do "$N64/tools/build.sh" "$PROJECT" tour$k "-DLOG -DCHECK -DTOUR=20 -DTOUR_FROM=$((k * part)) -DTOUR_STOPS=$((part + 7))" > /dev/null & done; wait
for k in 0 1 2 3; do (N64_4MB=1 runner "$N64/tests/tour.js" "$OUT/bld-tour$k/$NAME.z64" --timeout 1500 > "$OUT/out/tour-$k.log" 2>&1 || true) & done; wait
for k in 0 1 2 3; do
  f=$OUT/out/tour-$k.log; count() { grep -ac "$1" "$f" || true; }
  over=$(count "TOUR OVER") lost=$(count "^MISSING\|does not fit") crash=$(count "ASSERT\|EXCEPTION\|CRASH") cache=$(count "cache coherent\|missing cache") wrong=$(count VALIDATION)
  echo "part $k: $(count "^stop") maps, over $over, not loaded $lost, loaded at the second try $(count "in the end"), crashes $crash, memory read while still in the cache $cache, validator's complaints $wrong, most heap $(grep -a "^stop" "$f" | awk '{print $6}' | sort -n | tail -n 1)"
  [ "$over" = 1 ] && [ "$lost$crash$cache$wrong" = 0000 ] || bad=1
done
exit $bad
