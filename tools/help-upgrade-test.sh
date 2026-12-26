#!/usr/bin/env bash
# help-upgrade-test.sh - an older install's help is upgraded by Play. Usage: DISPLAY=:96 WINEPREFIX=<a lane prefix copy> tools/help-upgrade-test.sh <earlier release's CyberStormRevival.exe>
# Installs the disc with that earlier Revival, checks its game program
# carries the earlier patch M1, then starts this build (LAUNCHER) and presses Play, which rebuilds the game folder,
# and checks M1 is gone, the game's own help text is back and the offline help
# files are in MANUAL, with the topic names read from the game (help-topics.txt). Leaves the
# prefix clean on a pass.
# The game copy: set CYBERSTORM_GAME_DIR (default $HOME/games/cyberstorm) once to the folder
# holding it; every default path here comes from it (tools/game-dir.sh lists the layout and the
# variables that still override it).
set -uo pipefail
NEW=${LAUNCHER:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe}
OLD=${1:?usage: help-upgrade-test.sh <older CyberStormRevival.exe>}
LANE_NAME=upg; SOURCE=disc
export LAUNCHER=$OLD
source "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/lane-lib.sh"
fail=0
EXE=$OLD; lane_preflight; lane_install
GEXE=$(find "$G/game" -maxdepth 1 -iname 'cstorm.exe' | head -1)
[ "$(LC_ALL=C grep -c -a -F 'explorer https://opencyberstorm.net/original/help/' "$GEXE")" = 1 ] && ok "the older Revival's game program carries M1" || bad "no M1 after the older install"
stop
export LAUNCHER=$NEW; EXE=$NEW
restart; play; pause 20; stop
ver=$(sed -n 's/^version = "\(.*\)"/\1/p' "$CRATE/Cargo.toml" | head -1)
grep -q "^launcher_version = \"$ver\"" "$DATA/install.toml" && ok "the install record now names $ver" || bad "install.toml: $(grep launcher_version "$DATA/install.toml")"
n=$(LC_ALL=C grep -c -a -F 'MANUAL\MVIEWER2 -i %s METALSTO.MVB' "$GEXE"); m=$(LC_ALL=C grep -c -a -F 'explorer https' "$GEXE")
[ "$n" = 1 ] && [ "$m" = 0 ] && ok "after the rebuild the game keeps its own help text; M1 is gone" || bad "after the rebuild: own text $n, explorer $m"
for f in METALSTO.chm MVIEWER2.EXE MVIEWER2.EXE.orig RBXIT-HELP-LICENSE.txt RBXIT-HELP-README.txt help-topics.txt; do [ -s "$G/game/MANUAL/$f" ] && ok "MANUAL\\$f" || bad "no MANUAL\\$f"; done
lane_finish "upgrade from $(basename "$(dirname "$OLD")")"
