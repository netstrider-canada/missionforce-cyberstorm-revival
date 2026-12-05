#!/usr/bin/env bash
# review-shots.sh - screenshots for a UI review of the screens design leg 12 touched: Install's
# last page (with the version-check box), Welcome with a newer version on offer (the notice line
# and every row), and Settings, at one display scale. Run it at 96 and at 144 (150 %) and look at
# every shot at full size before asking anyone to approve a screen. 120 (125 %) works the same
# way and is the scale the 728 px check matters most at (a 1366 x 768 laptop).
#
# Usage: DISPLAY=:96 tools/review-shots.sh <dpi: 96, 120 or 144> <out folder>
#   Needs the lane prefix from `tools/wine-lane.sh setup` (disc on D:), Wine's own desktop OFF, a
#   virtual screen with a window manager on $DISPLAY, xdotool, ImageMagick, and a built launcher
#   (build with CYBERSTORM_LAUNCHER_MUSIC set to see the Music row). Installs into
#   C:\Games\CyberStorm, offers "version 9.9.9" through the --update-from test hook (design leg 12,
#   D14) from a scratch folder holding this build (9.9.9 so the offer is always newer than the
#   build under review, whatever its own version), and leaves the prefix clean and back at 96 dpi.
#   Shots: <out>/done-page.png, welcome-offer.png, settings.png, each trimmed to the window.
#   Settings' Cybrid choices (design leg 19), each state set by its Alt letter and shot, for a
#   person to read the boxes at full size:
#   settings-cybrid-off.png (both unticked, the second greyed), settings-cybrid-shop.png (Alt+C:
#   first ticked), settings-cybrid-both.png (Alt+L: both), settings-cybrid-recommended.png (Alt+R:
#   both cleared again), settings-cybrid-shop-off.png (Alt+C, Alt+L, Alt+C: unticking the first
#   clears and greys the second), and the keyboard walk settings-tab-NN.png (focus after each Tab
#   from the Cybrid box to Cancel and round to the top). Esc closes Settings without saving.
#   The window's size is printed (a dialog taller than 728 px, a 768 px screen less its taskbar,
#   is flagged TOO TALL). LAUNCHER picks another build.
# Exit: 0 always once it ran; look at the shots (a missing one means its window never opened).
set -uo pipefail
CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export WINEPREFIX=${WINEPREFIX:-$HOME/games/cyberstorm/wineprefix} WINEDEBUG=-all
: "${DISPLAY:?set DISPLAY to a virtual screen with a window manager, e.g. DISPLAY=:96}"
[ $# -eq 2 ] || { echo "usage: tools/review-shots.sh <96|120|144> <out folder>"; exit 2; }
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
cp "${LAUNCHER:-$CRATE/target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe}" "$rel/"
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
# The Settings window's outer size, against a 768 px screen less a 40 px taskbar.
eval "$(xdotool search --name "^$SETTINGS\$" | tail -1 | xargs xdotool getwindowgeometry --shell)"
[ "$HEIGHT" -le 728 ] && echo "settings window ${WIDTH} x ${HEIGHT} px: fits a 768 px screen" || echo "settings window ${WIDTH} x ${HEIGHT} px: TOO TALL for a 768 px screen"
cp "$out/settings.png" "$out/settings-cybrid-off.png"
keys "$SETTINGS" alt+c; shot settings-cybrid-shop
keys "$SETTINGS" alt+l; shot settings-cybrid-both
keys "$SETTINGS" alt+r; shot settings-cybrid-recommended
keys "$SETTINGS" alt+c alt+l alt+c; shot settings-cybrid-shop-off
# Keyboard walk: Alt+C puts the focus on the first Cybrid box; each Tab then moves it on.
keys "$SETTINGS" alt+c
for i in 1 2 3 4 5; do keys "$SETTINGS" Tab; shot "settings-tab-0$i"; done
keys "$SETTINGS" Escape
wineserver -k 2>/dev/null; pause 1
rm -rf "$C/Games" "$DATA"
set_dpi 96
echo "shots in $out"
