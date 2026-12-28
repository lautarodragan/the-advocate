# env.sh: what every script here starts with. Sourced, with the project's folder in $1.
set -euo pipefail
N64=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd); REPO=$(dirname "$N64")
[ -f "${1:-}/advocate.toml" ] || { echo "usage: $(basename "$0") <project: the folder of its advocate.toml> …" >&2; exit 2; }
PROJECT=$(cd "$1" && pwd)
OUT=${N64_OUT:-$PROJECT/build/n64}; mkdir -p "$OUT/out"          # all that is made: the packed game, the ROMs, the logs
export N64_INST=${N64_INST:?the folder libdragon is installed in: see the README}
NAME=$(python3 -c 'import sys,tomllib; print(tomllib.load(open(sys.argv[1]+"/advocate.toml","rb"))["rom"]["name"])' "$PROJECT")
runner() { "${N64_TEST_RUNNER:?ares-test, from ares-64 with patches/ares64.patch: see the README}" "$@"; }
at() { local a; a=$("$N64_INST/bin/mips64-elf-nm" "$1/build/$NAME.elf" | awk -v n="$2" '$3 == n { print substr($1, length($1) - 7) }'); echo $((16#${a:?no $2 in the ROM})); }   # at <build's folder> <name>: where the ROM has it
