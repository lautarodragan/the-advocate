#!/usr/bin/env bash
# fights.sh <project>: every troop of the game fought on a console with 4 MB, fifty to a part and the parts side by side. Fails if one hangs or crashes.
. "$(dirname "$0")/../tools/env.sh"; bad=0; parts=$(seq 1 50 "$(ls "$OUT/fs" | sed -n 's/^troop0*\([0-9]*\)\.bin$/\1/p' | sort -n | tail -1)")
for f in $parts; do "$N64/tools/build.sh" "$PROJECT" fight$f "-DLOG -DCHECK -DFIGHT=$f" > /dev/null & done; wait
for f in $parts; do (N64_4MB=1 runner "$N64/tests/fights.js" "$OUT/bld-fight$f/$NAME.z64" --timeout 1200 > "$OUT/out/fights-$f.log" 2>&1 || true) & done; wait
for f in $parts; do l=$OUT/out/fights-$f.log; over=$(grep -ac "ALL FOUGHT" "$l" || true) crash=$(grep -ac "ASSERT\|EXCEPTION\|CRASH" "$l" || true); echo "from $f: $(grep -ac "^RESULT" "$l" || true) fought, over $over, crashes $crash, cache left stale $(grep -ac "cache coherent\|missing cache" "$l" || true), empty troops $(grep -ac "^MISSING troop" "$l" || true)"; [ "$over$crash" = 10 ] && ! grep -qa "cache coherent\|missing cache" "$l" || bad=1; done
exit $bad
