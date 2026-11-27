#!/usr/bin/env bash
# review-shots.sh - screenshots for a UI review of the screens design leg 12 touched: Install's
# last page (with the version-check box), Welcome with a newer version on offer (the notice line
# and every row), and Settings, at one display scale. Run it at 96 and at 144 (150 %) and look at
# every shot at full size before asking anyone to approve a screen.
#
# Usage: DISPLAY=:96 tools/review-shots.sh <dpi: 96 or 144> <out folder>
#   Needs the lane prefix from `tools/wine-lane.sh setup` (disc on D:), Wine's own desktop OFF, a
#   virtual screen with a window manager on $DISPLAY, xdotool, ImageMagick, and a built launcher
#   (build with CYBERSTORM_LAUNCHER_MUSIC set to see the Music row). Installs into
#   C:\Games\CyberStorm, offers "version 9.9.9" through the --update-from test hook (design leg 12,
#   D14) from a scratch folder holding this build (9.9.9 so the offer is always newer than the
#   build under review, whatever its own version), and leaves the prefix clean and back at 96 dpi.
#   Shots: <out>/done-page.png, welcome-offer.png, settings.png, each trimmed to the window.
# Exit: 0 always once it ran; look at the shots (a missing one means its window never opened).
set -uo pipefail
CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export WINEPREFIX=${WINEPREFIX:-$HOME/games/cyberstorm/wineprefix} WINEDEBUG=-all
: "${DISPLAY:?set DISPLAY to a virtual screen with a window manager, e.g. DISPLAY=:96}"
[ $# -eq 2 ] || { echo "usage: tools/review-shots.sh <96|144> <out folder>"; exit 2; }
C="$WINEPREFIX/drive_c"; DATA="$C/users/$USER/AppData/Local/CyberStormRevival"; RUN="$WINEPREFIX/../launcher"
WELCOME="MissionForce: CyberStorm Revival [0-9]+\\.[0-9]+\\.[0-9]+"; INSTALL="Install CyberStorm"; SETTINGS="Game settings"
dpi=$1; out=$2; mkdir -p "$out"
# pause N: wait N seconds (bash's sleep can return at once on some Linux hosts).
pause() { python3 -c "import time; time.sleep($1)"; }
has() { xdotool search --name "^$1\$" >/dev/null 2>&1; }
wait_for() { local s=$1; shift; for _ in $(seq "$s"); do "$@" >/dev/null 2>&1 && return 0; pause 1; done; return 1; }
# Focus the newest window titled exactly $1, then press keys $2...
keys() { local t=$1; shift; wait_for 60 has "$t" || return 1; xdotool search --name "^$t\$" | tail -1 | xargs -I{} xdotool windowactivate --sync {} 2>/dev/null; pause 0.5; [ $# -eq 0 ] || xdotool key --delay 250 "$@"; pause 1; }
shot() { pause 1.5; import -window root "$out/$1.png"; convert "$out/$1.png" -trim +repage "$out/$1.png"; }
set_dpi() { wineserver -k 2>/dev/null; pause 1; wine reg add 'HKCU\Control Panel\Desktop' /v LogPixels /t REG_DWORD /d "$1" /f >/dev/null 2>&1; wineserver -k 2>/dev/null; pause 1; }
[ ! -e "$DATA" ] && [ ! -e "$C/Games" ] || { echo "the prefix already holds an install or Revival's data; clean it first"; exit 2; }
set_dpi "$dpi"
rel=$(mktemp -d); trap 'rm -rf "$rel"' EXIT
cp "$CRATE/target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe" "$rel/"
(cd "$rel" && sha256sum CyberStormRevival.exe > SHA256SUMS); echo 9.9.9 > "$rel/VERSION"
bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1
wait_for 60 has "$WELCOME"; pause 3
keys "$WELCOME" alt+i; keys "$INSTALL" Return
pause 1; xdotool key ctrl+a; xdotool type --delay 30 'C:\Games\CyberStorm'
pause 1; xdotool key Return; pause 1.5; xdotool key Up; pause 0.5; xdotool key alt+i
wait_for 180 test -f "$C/Games/CyberStorm/launcher.toml"; pause 3
shot done-page
keys "$INSTALL" Escape; pause 2
wineserver -k 2>/dev/null; pause 1
z="Z:$(readlink -f "$rel" | tr / '\\')"
(cd "$RUN" && setsid nohup wine CyberStormRevival.exe --update-from "$z" >/tmp/wine-lane.log 2>&1 &)
wait_for 60 has "$WELCOME"; pause 3
shot welcome-offer
keys "$WELCOME" alt+s; wait_for 20 has "$SETTINGS"; shot settings
keys "$SETTINGS" Escape
wineserver -k 2>/dev/null; pause 1
rm -rf "$C/Games" "$DATA"
set_dpi 96
echo "shots in $out"
