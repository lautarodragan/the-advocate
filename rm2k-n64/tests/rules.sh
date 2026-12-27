#!/usr/bin/env bash
# rules.sh <project> <troop> [<actor> <actor>]: every skill, thing and weapon of the game used on the console, by two actors on the first of a troop, against RM2k's rules. The troop wants an enemy with health to spare.
. "$(dirname "$0")/../tools/env.sh"; shift; troop=${1:?a troop}; a=${2:-1}; b=${3:-2}
"$N64/tools/build.sh" "$PROJECT" rules "-DLOG -DSKILLS=$troop -DSKILLS_WHO=$a -DSKILLS_WITH=$b -DMAP=${RULES_MAP:-$(python3 -c 'import sys; b=open(sys.argv[1],"rb").read(); print(int.from_bytes(b[4:6],"big"))' "$OUT/fs/game.bin")} -DMAP_X=${RULES_X:-1} -DMAP_Y=${RULES_Y:-1}" > /dev/null
runner "$N64/tests/skills.js" "$OUT/bld-rules/$NAME.z64" --timeout 400 > "$OUT/out/rules.log" 2>&1
python3 "$N64/tests/skills.py" "$PROJECT/data" "$OUT/out/rules.log" | tee "$OUT/out/rules.txt"; grep -q "as the rules say: 0$" "$OUT/out/rules.txt"
