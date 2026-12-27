#!/usr/bin/env bash
# pack.sh <project>: the game's data into $OUT/fs, what the console reads. GAME_DIR, RTP_DIR and SOUNDFONT say where the originals are, each a folder or its .zip.
. "$(dirname "$0")/env.sh"
folder() {                                            # <folder or .zip> <a file or folder it holds> <name to unpack it under>
  [ -d "$1" ] && { echo "$1"; return; }
  [ -d "$OUT/$3" ] || python3 -c 'import sys,zipfile; zipfile.ZipFile(sys.argv[1]).extractall(sys.argv[2])' "$1" "$OUT/$3"
  dirname "$(find "$OUT/$3" -iname "$2" | head -n 1)"
}
GAME=$(folder "${GAME_DIR:?the game}" RPG_RT.ldb game); export GAME; rtp=$(folder "${RTP_DIR:?its RTP}" CharSet rtp)
(cd "$REPO" && cargo build --quiet --release --locked -p rm2k-n64-tiles); TILES=${CARGO_TARGET_DIR:-$REPO/target}/release/rm2k-n64-tiles; export TILES
# The game as its author left it, where what the port changed in data/ is only for the other console: n64.toml's `data = "original"`, or `original`, a list of files of data/.
said=$(python3 -c 'import sys,tomllib,os; f=sys.argv[1]+"/n64.toml"; t=tomllib.load(open(f,"rb")) if os.path.exists(f) else {}; d=t.get("data","port"); d in ("port","original") or sys.exit(f"n64.toml: data is \"port\" or \"original\", not {d!r}"); print("all" if d=="original" else " ".join(t.get("original",[])))' "$PROJECT")
if [ -n "$said" ]; then
  rm -rf "${OUT:?}/original"; mkdir -p "$OUT/original"; advocate import --project "$PROJECT" --game-dir "$GAME" --data "$OUT/original" --cache "$OUT/cache" > /dev/null; export GAME_DATA=$OUT/original
  if [ "$said" != all ]; then rm -rf "${OUT:?}/mixed"; cp -r "$PROJECT/data" "$OUT/mixed"; for f in $said; do cp "$OUT/original/$f" "$OUT/mixed/$f"; done; export GAME_DATA=$OUT/mixed; fi
fi
# Whole or not at all: what stops half way is not left where build.sh looks.
rm -rf "${OUT:?}/fs" "${OUT:?}/fs.part"
python3 "$N64/tools/pack.py" "$PROJECT" "$OUT/fs.part" "$OUT/work" "$rtp"
python3 "$N64/tools/music.py" "$OUT/work/files.json" "${SOUNDFONT:?a SoundFont, .sf2}" "$OUT/fs.part"
# The pictures and the maps, without losing anything, in a quarter of the room; and then the recordings, as good as what is left lets them be.
find "$OUT/fs.part" \( -name "*.img" -o -name "map*.bin" \) -print0 | xargs -0 -P 8 -n 64 "$N64_INST/bin/mkasset" -c 1 -w 256 -o "$OUT/fs.part" > /dev/null
python3 "$N64/tools/fit_recordings.py" "$OUT/work" "$OUT/fs.part"
mv "$OUT/fs.part" "$OUT/fs"
