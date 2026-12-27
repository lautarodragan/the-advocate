#!/usr/bin/env bash
# sound.sh <project> [song]: a recorded song as it comes out of the console, beside what the cartridge has. Fails if it is not as loud, or if the engine puts noise in it. At half its volume, so that nothing has to be turned down. The song goes by its number in fs/, the first if none is said.
. "$(dirname "$0")/../tools/env.sh"; shift; n=${1:-$(ls "$OUT/fs" | sed -n 's/^song0*\([0-9]*\)\.rec$/\1/p' | head -n 1)}; n=${n:-0}; [ -e "$OUT/fs/song$(printf %03d "$n").rec" ] || { echo "no recorded song $n" >&2; exit 1; }
"$N64/tools/build.sh" "$PROJECT" sound "-DSONGS=$n -DSONG_FRAMES=1200 -DSONGS_VOLUME=50" > /dev/null; mkdir -p "$OUT/out"
runner "$N64/tests/sound.js" "$OUT/bld-sound/$NAME.z64" "$OUT/out/sound.wav" 700 --timeout 145 > "$OUT/out/sound.log" 2>&1; python3 "$N64/tests/sound.py" "$OUT" "$n"
