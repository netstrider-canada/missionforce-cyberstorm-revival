#!/usr/bin/env bash
# credits-test.sh - prove the Credits screen end to end under Wine,
# with no person at the keyboard: it opens from Welcome, closes every way it should and returns
# to Welcome, starts with Close focused, and leaves the launcher's music alone.
#
# Usage: DISPLAY=:96 tools/credits-test.sh
#   Needs the lane prefix from `tools/wine-lane.sh setup`, Wine's own desktop OFF
#   (`tools/wine-lane.sh desktop off`), a virtual screen with a window manager on $DISPLAY (Xvfb
#   plus openbox), xdotool, and a built launcher (with or without a track; the test says which).
#   No install is needed. Refuses to run over an existing Revival data folder.
# Checks (each prints ok or FAIL):
#   0. The first screen's title is "MissionForce: CyberStorm Revival <version>", the crate's version.
#   1. Alt+C on Welcome opens a window titled "Credits and licences".
#   2. Esc closes it and Welcome is back.
#   3. Enter closes it (Close has the focus) and Welcome is back.
#   4. Tab twice (the link, then the text box) and Enter: the box hands Enter to Close.
#   4b. Tab to the project link and Enter: Wine's browser is asked for exactly the project page,
#      and Credits stays open; Welcome's Project page button (Alt+A) opens the same page.
#   4c. Welcome's Game manual button (Alt+G): with a build carrying the offline help (the
#      built-in manual is the default), it writes the bundled copy into Revival's data
#      folder, starts the help opener there (the log says so) and asks the browser for nothing;
#      with a build without it, it opens exactly the manual's web page.
#   4d. A web address inside the text is a link: a click on the first one (the project page, found
#      on screen by its link colour) opens exactly that page; a click on plain text opens nothing.
#   5. With a music build and a sound device: no music line is logged while Credits is open, and
#      sound keeps reaching the device (Credits is not Play, so nothing stops).
# Exit: 0 pass; 1 a check failed; 2 bad set-up. Leaves the prefix clean on a pass.
# The game copy: set CYBERSTORM_GAME_DIR (default $HOME/games/cyberstorm) once to the folder
# holding it; every default path here comes from it (tools/game-dir.sh lists the layout and the
# variables that still override it).
set -euo pipefail
CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=game-dir.sh
source "$(dirname "${BASH_SOURCE[0]}")/game-dir.sh"
revival_run_dir   # this run's own folder for the Wine logs (tools/game-dir.sh)
export WINEDEBUG=${WINEDEBUG:--all}
: "${DISPLAY:?set DISPLAY to a virtual screen with a window manager, e.g. DISPLAY=:96}"
# The build under test: LAUNCHER, as tools/wine-lane.sh (which starts it) reads it.
EXE=${LAUNCHER:-$CRATE/target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe}
C="$WINEPREFIX/drive_c"; U="$C/users/$USER"; DATA="$U/AppData/Local/CyberStormRevival"
WELCOME="MissionForce: CyberStorm Revival [0-9]+\\.[0-9]+\\.[0-9]+"; CREDITS="Credits and licences"
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
RAW="$work/sound.raw"
fail=0
ok()  { echo "   ok   $1"; }
bad() { echo "   FAIL $1"; fail=1; }
# pause N: wait N seconds (bash's sleep can return at once on some Linux hosts).
pause() { python3 -c "import time; time.sleep($1)"; }
# Wait up to $1 seconds for the command in $2.. to succeed.
wait_for() {
  local secs=$1; shift
  for _ in $(seq "$secs"); do "$@" >/dev/null 2>&1 && return 0; pause 1; done
  return 1
}
has() { xdotool search --name "^$1\$" >/dev/null 2>&1; }
# Focus the window titled exactly $1 (waiting up to 60 s for it), then press keys $2...
keys() {
  local title=$1; shift
  wait_for 60 has "$title" || { echo "no window titled $title"; return 1; }
  xdotool search --name "^$title\$" | tail -1 | xargs -I{} xdotool windowactivate --sync {} 2>/dev/null || true
  pause 0.5
  [ $# -eq 0 ] || xdotool key --delay 200 "$@"
  pause 1
}
at_welcome() { has "$WELCOME" && ! has "$CREDITS"; }
log() { cat "$DATA"/logs/*.log 2>/dev/null; }
size() { stat -c %s "$RAW" 2>/dev/null || echo 0; }
stop() { wineserver -k 2>/dev/null || true; pause 1; }

echo "== 0. set-up"
[ -f "$EXE" ] || { echo "no launcher at $EXE; build it first"; exit 2; }
[ ! -e "$DATA" ] || { echo "Revival's data folder is already in the prefix; run Uninstall or move it aside first"; exit 2; }
music=0; [ "$(LC_ALL=C grep -a -c 'Extended Module: ' "$EXE" || true)" -ge 1 ] && music=1
echo "   this build $([ $music = 1 ] && echo carries || echo has no) launcher music"
stop
if [ $music = 1 ]; then
  # A sound device that writes what is played to a file (wine-lane.sh notes); WINEPREFIX is
  # exported above, so the other HOME does not make a second Wine setup.
  mkdir -p "$work/fakehome"
  printf 'pcm.!default { type file slave.pcm "null" file "%s" format "raw" }\n' "$RAW" > "$work/fakehome/.asoundrc"
  HOME="$work/fakehome" bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1
else
  bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1
fi
wait_for 60 has "$WELCOME" || { echo "Revival did not start"; exit 2; }
pause 3
marks=$(log | wc -l)

echo "== 0. the first screen's title carries the version"
# The maintainer, 2026-11-24: the version is always in sight, in the title. Exactly the crate's version
# (negative control: a title without it, or with another one, fails).
ver=$(sed -n 's/^version = "\(.*\)"/\1/p' "$CRATE/Cargo.toml" | head -1)
title=$(xdotool getwindowname "$(xdotool search --name "^$WELCOME\$" | tail -1)" 2>/dev/null || true)
[ "$title" = "MissionForce: CyberStorm Revival $ver" ] && ok "the title is \"$title\"" || bad "the title is \"$title\", expected the version $ver in it"

echo "== 1. Alt+C opens Credits"
keys "$WELCOME" alt+c
wait_for 20 has "$CREDITS" && ok "the Credits window opened" || bad "no Credits window"

echo "== 2. Esc closes it"
# The sound device file grows in chunks, so wait for growth rather than timing one window.
if [ $music = 1 ]; then s1=$(size); wait_for 15 bash -c "[ \$(stat -c %s '$RAW' 2>/dev/null || echo 0) -gt $s1 ]" || true; s2=$(size); fi
keys "$CREDITS" Escape
wait_for 10 at_welcome && ok "Esc returned to Welcome" || bad "Esc did not return to Welcome"

echo "== 3. Enter closes it (Close has the focus)"
keys "$WELCOME" alt+c; wait_for 20 has "$CREDITS" || true
keys "$CREDITS" Return
wait_for 10 at_welcome && ok "Enter returned to Welcome" || bad "Enter did not return to Welcome"

echo "== 4. Enter from the text box closes it"
keys "$WELCOME" alt+c; wait_for 20 has "$CREDITS" || true
keys "$CREDITS" Tab Tab Return
wait_for 10 at_welcome && ok "Enter in the text box returned to Welcome" || bad "Enter in the text box did not close Credits"

echo "== 4b. the project link"
# Wine's browser points, for this check only, at a script that records the address it was given.
url=$(grep -o 'PROJECT_URL: &str = "[^"]*"' "$CRATE/src/credits.rs" | cut -d'"' -f2)
printf '#!/bin/sh\necho "$@" >> "%s"\n' "$work/opened.txt" > "$work/browser.sh"; chmod +x "$work/browser.sh"
wine reg add 'HKCU\Software\Wine\WineBrowser' /v Browsers /d "$work/browser.sh" /f >/dev/null 2>&1
keys "$WELCOME" alt+c; wait_for 20 has "$CREDITS" || true
keys "$CREDITS" Tab Return; pause 3
[ -n "$url" ] && [ "$(cat "$work/opened.txt" 2>/dev/null)" = "$url" ] && ok "Enter on the link opens $url" \
  || bad "the link opened: $(cat "$work/opened.txt" 2>/dev/null) (expected $url)"
has "$CREDITS" && ok "Credits stayed open" || bad "Enter on the link also closed Credits"
keys "$CREDITS" Escape; wait_for 10 at_welcome || true
# Welcome's Project page button (Alt+A) opens the same page.
: > "$work/opened.txt"
keys "$WELCOME" alt+a; pause 3
[ -n "$url" ] && [ "$(cat "$work/opened.txt" 2>/dev/null)" = "$url" ] && ok "Project page on Welcome opens $url" \
  || bad "Project page opened: $(cat "$work/opened.txt" 2>/dev/null) (expected $url)"
echo "== 4c. the game manual"
manual=$(grep -o 'MANUAL_URL: &str = "[^"]*"' "$CRATE/src/credits.rs" | cut -d'"' -f2)
: > "$work/opened.txt"
keys "$WELCOME" alt+g; pause 3
# A build carrying the offline help holds the opener's version text (as tools/remove-test.sh reads it).
if python3 -I -c 'import sys; sys.exit("CyberStorm Revival help opener".encode("utf-16-le") not in open(sys.argv[1],"rb").read())' "$EXE"; then
  wait_for 20 test -s "$DATA/manual/METALSTO.chm" && ok "Game manual wrote the bundled copy into Revival's data folder" \
    || bad "Game manual wrote no bundled copy (no manual\\METALSTO.chm in Revival's data folder)"
  log | tail -n +"$((marks + 1))" | grep -q -F 'Game manual: the manual opener started at Contents' \
    && ok "the log says the manual opener started at Contents" || bad "no 'Game manual: the manual opener started' line in the log"
  [ ! -s "$work/opened.txt" ] && ok "the browser was asked for nothing (the built-in manual is the default)" \
    || bad "Game manual also opened in the browser: $(cat "$work/opened.txt")"
else
  [ -n "$manual" ] && [ "$(cat "$work/opened.txt" 2>/dev/null)" = "$manual" ] && ok "Game manual on Welcome opens $manual" \
    || bad "Game manual opened: $(cat "$work/opened.txt" 2>/dev/null) (expected $manual)"
fi
[ "$manual" != "$url" ] && ok "the manual and the project page are different addresses" || bad "the manual address is the project page"
echo "== 4d. web addresses inside the text are links"
keys "$WELCOME" alt+c; wait_for 20 has "$CREDITS" || true; pause 1
cw=$(xdotool search --name "^$CREDITS\$" | tail -1)
import -window "$cw" "$work/credits.png" 2>/dev/null || true
# Find the first address inside the text box by its colour: a rich edit link is pure blue
# (0,0,255), unlike the lighter blue of the link line above the box, so the click lands on it
# wherever the window manager put the window and whatever frame it drew.
at=$(python3 -I - "$work/credits.png" <<'PY'
import subprocess, sys
w, h = map(int, subprocess.check_output(["identify", "-format", "%w %h", sys.argv[1]]).split())
raw = subprocess.check_output(["convert", sys.argv[1], "-depth", "8", "rgb:-"])
for y in range(h):
    for x in range(w):
        r, g, b = raw[(y * w + x) * 3:(y * w + x) * 3 + 3]
        if r < 40 and g < 40 and b > 200:
            print(x + 40, y); sys.exit()
PY
)
if [ -z "$at" ]; then
  bad "no link-blue text found in the Credits box"
else
  set -- $at; lx=$1; ly=$2
  # Plain text first, two lines below the address (the NOT SIERRA'S heading): nothing may open.
  : > "$work/opened.txt"
  xdotool mousemove --window "$cw" 40 $((ly + 30)) click 1; pause 3
  [ ! -s "$work/opened.txt" ] && ok "a click on plain text opens nothing" || bad "a click on plain text opened: $(cat "$work/opened.txt")"
  xdotool mousemove --window "$cw" "$lx" "$ly" click 1; pause 3
  [ -n "$url" ] && [ "$(cat "$work/opened.txt" 2>/dev/null)" = "$url" ] && ok "a click on the address in the text opens $url" \
    || { bad "the address in the text opened: $(cat "$work/opened.txt" 2>/dev/null) (expected $url)"
         cp "$work/credits.png" "$REVIVAL_RUN_DIR/credits-test-link-click.png" 2>/dev/null \
           && echo "        the window before the click: $REVIVAL_RUN_DIR/credits-test-link-click.png"; }
fi
has "$CREDITS" && ok "Credits stayed open" || bad "the click closed Credits"
keys "$CREDITS" Escape; wait_for 10 at_welcome || true
wine reg delete 'HKCU\Software\Wine\WineBrowser' /v Browsers /f >/dev/null 2>&1

echo "== 5. the music is left alone"
if [ $music = 1 ]; then
  log | tail -n +"$((marks + 1))" | grep -q ' music ' && bad "a music line was logged while Credits was used" || ok "no music line while Credits was used"
  [ "${s2:-0}" -gt "${s1:-0}" ] && ok "sound kept reaching the device while Credits was open" || bad "the sound stopped while Credits was open"
else
  ok "no music in this build: nothing to check"
fi

keys "$WELCOME" alt+q
wait_for 20 bash -c '! pgrep -f -i "^([a-z]:\\\\.*)?CyberStormRevival\\.exe" >/dev/null' || true
stop
[ $fail -eq 0 ] && rm -rf "$DATA"
[ $fail -eq 0 ] && echo "credits-test: pass" || echo "credits-test: FAILED"
exit $fail
