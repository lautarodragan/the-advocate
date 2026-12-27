#!/usr/bin/env bash
# fights.sh <project>: every troop of the game fought on a console with 4 MB, three hundred at once in three parts. Fails if one hangs or crashes.
. "$(dirname "$0")/../tools/env.sh"; bad=0
for f in 1 101 201; do "$N64/tools/build.sh" "$PROJECT" fight$f "-DLOG -DCHECK -DFIGHT=$f" > /dev/null; done
for f in 1 101 201; do (N64_4MB=1 runner "$N64/tests/fights.js" "$OUT/bld-fight$f/$NAME.z64" --timeout 1200 > "$OUT/out/fights-$f.log" 2>&1 || true) & done; wait
for f in 1 101 201; do l=$OUT/out/fights-$f.log; over=$(grep -ac "ALL FOUGHT" "$l" || true) crash=$(grep -ac "ASSERT\|EXCEPTION\|CRASH" "$l" || true); echo "from $f: $(grep -ac "^RESULT" "$l" || true) fought, over $over, crashes $crash, empty troops $(grep -ac "^MISSING troop" "$l" || true)"; [ "$over$crash" = 10 ] || bad=1; done
exit $bad
