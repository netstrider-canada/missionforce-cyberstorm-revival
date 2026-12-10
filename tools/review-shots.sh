#!/usr/bin/env bash
# review-shots.sh - screenshots for a UI review of the screens design leg 12 touched: Install's
# last page (with the version-check box), Welcome with a newer version on offer (the notice line
# and every row), and Settings with its six tabs (design leg 22), at one display scale. Run it at 96 and at 144 (150 %) and look at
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
#   Settings in six tabs (design leg 22), each shot for a person to read at full size:
#   - each tab: settings-your-game.png (as it opens, the focus on the tabs), settings-picture.png,
#     settings-sound.png, settings-manual.png (the built-in manual chosen),
#     settings-cybrids.png (both Cybrid boxes unticked, the second greyed), settings-updates.png;
#   - the Tab walk on each page, settings-walk-<page>-NN.png: the focus after each Tab from the
#     tabs round to the tabs again;
#   - Ctrl+Tab round the six pages and back to Your game, settings-ctrltab-N-<page>.png, then
#     Ctrl+Shift+Tab back to Updates, settings-ctrlshifttab-updates.png, then Alt+N choosing the
#     online manual, settings-manual-online.png;
#   - an Alt letter from another page: Alt+O on Picture lands on Sound with the opening movie box
#     changed, settings-alt-o-sound.png;
#   - the Cybrid choices (design leg 19), each set by its Alt letter from another page:
#     settings-cybrid-shop.png (Alt+E: first ticked), settings-cybrid-both.png (Alt+C: both),
#     settings-cybrid-recommended.png (Alt+R: both cleared again, and the built-in manual chosen
#     again),
#     settings-cybrid-shop-off.png (Alt+E, Alt+C, Alt+E: unticking the first clears and greys
#     the second);
#   - a bad volume: 500 typed on Sound, then Alt+S from Cybrids shows the warning
#     (settings-bad-volume-box.png) over the Sound page, and after Enter the focus is in the
#     volume box on Sound (settings-bad-volume-sound.png).
#   Esc then closes Settings without saving.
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
cp "$out/settings.png" "$out/settings-your-game.png"
# walk <page> <presses>: shoot the focus after each Tab, starting and ending on the tabs.
walk() { for i in $(seq -w 1 "$2"); do keys "$SETTINGS" Tab; shot "settings-walk-$1-$i"; done; }
# Each page in turn by Ctrl+Tab (the focus stays on the tabs), with its Tab walk: Your game has no
# stop of its own (only the 3 buttons), Picture 8, Sound 6, Cybrids 4 (its last two boxes are
# greyed), Manual 4 (its two choices are one stop), Updates 4; then Ctrl+Tab wraps round to Your game.
walk your-game 4
keys "$SETTINGS" ctrl+Tab; shot settings-ctrltab-1-picture; cp "$out/settings-ctrltab-1-picture.png" "$out/settings-picture.png"; walk picture 9
keys "$SETTINGS" ctrl+Tab; shot settings-ctrltab-2-sound; cp "$out/settings-ctrltab-2-sound.png" "$out/settings-sound.png"; walk sound 7
keys "$SETTINGS" ctrl+Tab; shot settings-ctrltab-3-cybrids; cp "$out/settings-ctrltab-3-cybrids.png" "$out/settings-cybrids.png"; walk cybrids 5
keys "$SETTINGS" ctrl+Tab; shot settings-ctrltab-4-manual; cp "$out/settings-ctrltab-4-manual.png" "$out/settings-manual.png"; walk manual 5
keys "$SETTINGS" ctrl+Tab; shot settings-ctrltab-5-updates; cp "$out/settings-ctrltab-5-updates.png" "$out/settings-updates.png"; walk updates 5
keys "$SETTINGS" ctrl+Tab; shot settings-ctrltab-6-your-game
keys "$SETTINGS" ctrl+shift+Tab; shot settings-ctrlshifttab-updates
# The manual choice: Alt+N picks the online manual (from Updates, so the page switches first).
keys "$SETTINGS" alt+n; shot settings-manual-online
keys "$SETTINGS" ctrl+Tab ctrl+Tab ctrl+Tab   # Manual > Updates > Your game > Picture
# An Alt letter for a box on another page switches to that page, then acts (from Picture).
keys "$SETTINGS" alt+o; shot settings-alt-o-sound
keys "$SETTINGS" alt+e; shot settings-cybrid-shop
keys "$SETTINGS" alt+c; shot settings-cybrid-both
keys "$SETTINGS" alt+r; shot settings-cybrid-recommended
keys "$SETTINGS" alt+e alt+c alt+e; shot settings-cybrid-shop-off
# A bad volume: Save shows the warning on the Sound page, then the focus is in the volume box.
keys "$SETTINGS" alt+v ctrl+a; xdotool type --delay 50 500; pause 0.5
keys "$SETTINGS" ctrl+Tab alt+s; shot settings-bad-volume-box
xdotool key Return; pause 1; shot settings-bad-volume-sound
keys "$SETTINGS" Escape
wineserver -k 2>/dev/null; pause 1
rm -rf "$C/Games" "$DATA"
set_dpi 96
echo "shots in $out"
