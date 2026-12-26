#!/usr/bin/env bash
# music-test.sh - prove the launcher's own music end to end under
# Wine, with no person at the keyboard: it fails quietly with no sound device, really plays with
# one, Alt+M turns it off and on and the choice is remembered, it stops for the game and comes
# back after, and Uninstall takes the choice away.
#
# Usage: DISPLAY=:96 CYBERSTORM_LAUNCHER_MUSIC=<module> tools/music-test.sh
#   Needs the lane prefix from `tools/wine-lane.sh setup` (disc on D:), Wine's own desktop OFF
#   (`tools/wine-lane.sh desktop off`), a virtual screen with a window manager on $DISPLAY (Xvfb
#   plus openbox), xdotool, x86_64-w64-mingw32-gcc, and a launcher built WITH a track
#   (CYBERSTORM_LAUNCHER_MUSIC set at build time; checked first). Refuses to run over an existing
#   Revival install, its data folder or C:\Games in the prefix.
# The sound device: Wine's sound goes through ALSA, so a run started with HOME pointed at a folder
#   holding .asoundrc gets that folder's device. "No device" runs with the real HOME (the lane has
#   no sound card); "a device" uses ALSA's file plugin, which writes everything played to a raw
#   file, so the test can see real samples arrive and stop.
# Checks (each prints ok or FAIL):
#   1. No sound device: the log says so, and Alt+M does nothing (the button is disabled).
#   2. A device: the log says it is playing, and non-silent sound reaches the device.
#   3. Alt+M turns it off: the log, music.toml reads muted = true, and the sound stops.
#   4. A new start remembers it: not started; Alt+M turns it on and music.toml reads false.
#   4b. The composer's name is a link: Tab to it and Enter opens the sidecar's page and nothing
#      else (Wine's browser is pointed, for this check only, at a script that records the address).
#   5. Play: the music stops before the game and resumes after, with no sound while the stand-in
#      game runs.
#   6. Uninstall deletes music.toml with the rest of the data folder.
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
EXE="$CRATE/target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe"
C="$WINEPREFIX/drive_c"; U="$C/users/$USER"; DATA="$U/AppData/Local/CyberStormRevival"
WELCOME="MissionForce: CyberStorm Revival [0-9]+\\.[0-9]+\\.[0-9]+"; INSTALL="Install CyberStorm"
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
log() { cat "$DATA"/logs/*.log 2>/dev/null; }
# Lines of the log written since the mark (its line count when `mark` ran).
mark() { M=$(log | wc -l); }
since() { log | tail -n +"$((M + 1))"; }
size() { stat -c %s "$RAW" 2>/dev/null || echo 0; }
# Whether the device received anything but silence in the last $1 bytes.
# (Counted in python: a grep -q pipe would end early and fail the pipeline under pipefail.)
loud() { python3 -I -c 'import sys; d = open(sys.argv[1], "rb").read()[-int(sys.argv[2]):]; sys.exit(0 if d.strip(b"\0") else 1)' "$RAW" "$1"; }
stop() { wineserver -k 2>/dev/null || true; pause 1; }
# Start Revival with no sound device (the real HOME) or with the recording one.
start_silent() { bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1; wait_for 60 has "$WELCOME"; }
start_device() {
  HOME="$work/fakehome" bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1; wait_for 60 has "$WELCOME"
}

echo "== 0. set-up"
[ -f "$EXE" ] || { echo "no launcher at $EXE; build it first"; exit 2; }
music_file=${CYBERSTORM_LAUNCHER_MUSIC:?set CYBERSTORM_LAUNCHER_MUSIC to the module the launcher was built with (its sidecar gives the link)}
n=$(LC_ALL=C grep -a -c 'Extended Module: ' "$EXE" || true)
[ "$n" -ge 1 ] || { echo "this launcher has no music: build it with CYBERSTORM_LAUNCHER_MUSIC set"; exit 2; }
[ ! -e "$DATA" ] || { echo "Revival's data folder is already in the prefix; run Remove or move it aside first"; exit 2; }
[ ! -e "$C/Games" ] || { echo "C:\\Games already exists in the prefix; remove it first"; exit 2; }
mkdir -p "$work/fakehome"
printf 'pcm.!default { type file slave.pcm "null" file "%s" format "raw" }\n' "$RAW" > "$work/fakehome/.asoundrc"
stop

echo "== 1. no sound device"
start_silent
wait_for 20 bash -c "cat '$DATA'/logs/*.log | grep -q 'no sound device'" && ok "the log says there is no sound device" || bad "no 'no sound device' line"
mark; keys "$WELCOME" alt+m; pause 4
since | grep -q 'off (the' && bad "Alt+M acted on a disabled button" || ok "Alt+M does nothing while it cannot play"
stop

echo "== 2. playing"
start_device
wait_for 20 bash -c "cat '$DATA'/logs/*.log | grep -q 'INFO music playing'" && ok "the log says it is playing" || bad "no 'playing' line"
# ALSA's file device writes in chunks, so wait for it to grow rather than sample one window.
wait_for 15 bash -c "[ \$(stat -c %s '$RAW' 2>/dev/null || echo 0) -gt 176400 ]" || true
s2=$(size)
[ "$s2" -gt 176400 ] && loud "$s2" && ok "sound reaches the device ($s2 bytes, not silence)" || bad "no sound reached the device ($s2 bytes)"

echo "== 3. Alt+M turns it off"
mark; keys "$WELCOME" alt+m; pause 1
since | grep -q "off (the player's choice, saved)" && ok "the log says off" || bad "no 'off' line"
grep -q 'muted = true' "$DATA/music.toml" 2>/dev/null && ok "music.toml remembers off" || bad "music.toml does not say muted = true"
s1=$(size); pause 2; s2=$(size)
[ "$s2" -eq "$s1" ] && ok "no sound while off" || bad "sound still reaches the device while off"
stop

echo "== 4. remembered at the next start"
mark; start_device; pause 3
since | grep -q 'not started: the player turned it off earlier' && ok "not started, as chosen" || bad "the choice was not remembered"
since | grep -q 'INFO music playing' && bad "it played although turned off" || true
keys "$WELCOME" alt+m; pause 1
since | grep -q "on (the player's choice, saved)" && ok "Alt+M turns it on" || bad "no 'on' line"
grep -q 'muted = false' "$DATA/music.toml" 2>/dev/null && ok "music.toml remembers on" || bad "music.toml does not say muted = false"

echo "== 4b. the composer link"
link=$(python3 -I -c 'import sys, tomllib; print(tomllib.load(open(sys.argv[1], "rb"))["link"])' "$music_file.toml")
printf '#!/bin/sh\necho "$@" >> "%s"\n' "$work/opened.txt" > "$work/browser.sh"; chmod +x "$work/browser.sh"
wine reg add 'HKCU\Software\Wine\WineBrowser' /v Browsers /d "$work/browser.sh" /f >/dev/null 2>&1
# Install has the focus (Alt+M gave it back); not installed, so Play and Settings are skipped.
# From Install: Project page, Game manual, Uninstall, Music, then the link (Play and Settings
# are disabled with no install, so Tab skips them).
keys "$WELCOME" Tab Tab Tab Tab Tab Return; pause 3
[ "$(cat "$work/opened.txt" 2>/dev/null)" = "$link" ] && ok "Enter on the link opens $link" || bad "the link opened: $(cat "$work/opened.txt" 2>/dev/null)"
has "$INSTALL" && bad "Enter on the link also pressed Install" || ok "nothing else opened"
wine reg delete 'HKCU\Software\Wine\WineBrowser' /v Browsers /f >/dev/null 2>&1

echo "== 5. stops for the game, comes back after"
keys "$WELCOME" alt+i; keys "$INSTALL" Return
pause 1; xdotool key ctrl+a; xdotool type --delay 30 'C:\Games\CyberStorm'
pause 1; xdotool key Return; pause 1.5; xdotool key Up; pause 0.5; xdotool key alt+i
wait_for 180 test -f "$C/Games/CyberStorm/launcher.toml" && ok "installed (the music carried on: Install needs no restart)" || bad "the install did not finish"
pause 3; keys "$INSTALL" Escape
g="$C/Games/CyberStorm/game/CSTORM.exe"
printf '#include <windows.h>\nint main(void) { Sleep(4000); return 0; }\n' > "$work/wait.c"
x86_64-w64-mingw32-gcc -o "$work/wait.exe" "$work/wait.c"
cp "$g" "$work/CSTORM.exe.real"; cp "$work/wait.exe" "$g"
trap '[ -f "$work/CSTORM.exe.real" ] && cp "$work/CSTORM.exe.real" "$g"; rm -rf "$work"' EXIT
mark; keys "$WELCOME" alt+p
wait_for 10 bash -c "cat '$DATA'/logs/*.log | tail -n +$((M + 1)) | grep -q 'stopped for the game'" || true
pause 0.5; s1=$(size); pause 2; s2=$(size)
[ "$s2" -eq "$s1" ] && ok "no sound while the game runs" || bad "sound reached the device while the game ran"
wait_for 20 bash -c "cat '$DATA'/logs/*.log | tail -n +$((M + 1)) | grep -q 'resumed after the game'" || true
order=$(since | grep -o -E 'stopped for the game|resumed after the game|INFO music playing' | tr '\n' '|')
[ "$order" = "stopped for the game|resumed after the game|" ] && ok "stopped before the game, resumed after" || bad "music lines around the game: $order"
pause 2; s1=$(size); pause 2; s2=$(size)
[ "$s2" -gt "$s1" ] && ok "sound again after the game" || bad "no sound after the game"
cp "$work/CSTORM.exe.real" "$g"; trap 'rm -rf "$work"' EXIT

echo "== 6. Uninstall takes the choice away"
keys "$WELCOME" alt+u
keys "Uninstall CyberStorm" alt+u
pause 3; xdotool key Return
wait_for 30 bash -c '! pgrep -f -i "^([a-z]:\\\\.*)?CyberStormRevival\\.exe" >/dev/null' || true
wineserver -w 2>/dev/null || true
[ ! -e "$DATA/music.toml" ] && ok "music.toml is gone" || bad "music.toml is still there"
[ ! -e "$DATA" ] && ok "the data folder is gone" || bad "the data folder is still there"

stop
# On a pass, take away what the test put in the prefix (Uninstall kept the empty game folder
# only if the player had files in it; there are none).
if [ $fail -eq 0 ]; then
  rm -rf "$C/Games" "$U/Desktop/MissionForce CyberStorm Revival.lnk"
fi
[ $fail -eq 0 ] && echo "music-test: pass" || echo "music-test: FAILED"
exit $fail
