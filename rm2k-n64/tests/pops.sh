#!/usr/bin/env bash
# pops.sh <project>: the game's songs, each cut off for the next after a second and a half, as they come out of the console. Fails if a wave stops or starts half way up: a pop.
. "$(dirname "$0")/../tools/env.sh"; mkdir -p "$OUT/out"
"$N64/tools/build.sh" "$PROJECT" pops "-DSONGS=0 -DSONGS_BY=1 -DSONG_FRAMES=90" > /dev/null
runner "$N64/tests/sound.js" "$OUT/bld-pops/$NAME.z64" "$OUT/out/pops.wav" 2400 --timeout 145 > "$OUT/out/pops.log" 2>&1; python3 "$N64/tests/pops.py" "$OUT/out/pops.wav"
