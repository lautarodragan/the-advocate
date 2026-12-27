#!/usr/bin/env bash
# build.sh <project> [name] ["<defines>"]: the engine with the game pack.sh packed, in $OUT/bld-<name>/<rom's name>.z64. The defines, -DLOG and the rest, are in the README.
. "$(dirname "$0")/env.sh"; shift; name=${1:-final}; defines=${2:-}
[ -f "$OUT/fs/game.bin" ] || { echo "nothing packed in $OUT/fs: pack.sh first" >&2; exit 1; }
d=$OUT/bld-$name; mkdir -p "$d/src"; cp "$N64/Makefile" "$d/"; for f in "$N64"/src/*; do cmp -s "$f" "$d/src/${f##*/}" || cp "$f" "$d/src/"; done;   # by what they say and not by their date
ln -sfn "$OUT/fs" "$d/fs"
s=${STAMP:-$(date +%Y-%m-%d-%H%M)}; echo "$s" > "$d/stamp"; echo "#define STAMP \"${NAME}64-$s\"" > "$d/src/stamp.h"
title=$(python3 -c 'import sys,tomllib; r=tomllib.load(open(sys.argv[1]+"/advocate.toml","rb"))["rom"]; print(r.get("title",r["name"])[:20])' "$PROJECT")
rm -f "$d/$NAME.z64"; cd "$d"                         # so that one that does not build is not taken for the last one that did
make -k -j4 NAME="$NAME" TITLE="$title" EXTRA="-Wno-misleading-indentation -Wno-format-truncation -Wno-address-of-packed-member -Wno-unused-function -Wno-unused-variable -Wno-unused-but-set-variable $defines" > make.log 2>&1 || { grep -E "error|rror |warning: " make.log | head -40; exit 1; }
[ "$(stat -c %s "$NAME.z64")" -le $((64 << 20)) ] || { echo "the ROM is past the 64 MB a cartridge has" >&2; exit 1; }
ls -la "$d/$NAME.z64"
