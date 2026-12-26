#!/usr/bin/env bash
# audio-oracle.sh - prove the launcher's audio fix reproduces the community patch byte for byte.
#
# Compiles examples/fix_audio.rs, runs it over the three pristine CyberStorm data archives, and
# first checks that each archive parses and rewrites to identical bytes, then
# compares each output's SHA-256 with the oracle (the archives the community RBXIT patch
# produced). Game data never enters the repo: inputs and oracle live outside it, and the
# outputs go to a temporary folder that is removed afterwards.
#
# Usage: tools/audio-oracle.sh [pristine-dir] [oracle-dir]
#   pristine-dir  folder holding the CD's CYBDATA2/3/4.RBX
#                 (default $CYBERSTORM_GAME_DIR/cd-pristine/CSTORM)
#   oracle-dir    folder holding the patched CYBDATA2/3/4.RBX and oracle.sha256
#                 (default $CYBERSTORM_GAME_DIR/oracle)
# Exit status: 0 when all three match, 1 when any differs, 2 on a usage or build problem.
# The game copy: set CYBERSTORM_GAME_DIR (default $HOME/games/cyberstorm) once to the folder
# holding it; every default path here comes from it (tools/game-dir.sh lists the layout and the
# variables that still override it).
set -euo pipefail

# shellcheck source=game-dir.sh
source "$(dirname "${BASH_SOURCE[0]}")/game-dir.sh"
pristine="${1:-$GAME_CSTORM}"
oracle="${2:-$GAME_ORACLE}"
crate="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"

[ -f "$oracle/oracle.sha256" ] || { echo "no oracle.sha256 in $oracle" >&2; exit 2; }
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
# The example uses the crate's own archive readers (rbx, wax), so it is built by cargo as a host
# example, as tools/patch-oracle.sh builds patch_exe (a plain rustc of the file cannot find the crate).
(cd "$crate" && cargo build --quiet --release --example fix_audio) || exit 2
bin="$crate/target/release/examples/fix_audio"
fail=0
for name in CYBDATA2.RBX CYBDATA3.RBX CYBDATA4.RBX; do
    "$bin" --roundtrip "$pristine/$name" || fail=1
    "$bin" "$pristine/$name" "$out/$name"
    want="$(awk -v n="$name" '$2 == n { print $1 }' "$oracle/oracle.sha256")"
    got="$(sha256sum "$out/$name" | awk '{ print $1 }')"
    if [ "$got" = "$want" ]; then
        echo "MATCH  $name  $got"
    else
        echo "DIFFER $name  got $got  want ${want:-<not listed>}"
        fail=1
    fi
done
exit "$fail"
