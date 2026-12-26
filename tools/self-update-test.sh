#!/usr/bin/env bash
# self-update-test.sh - prove Revival's own update end to end under
# Wine, with no person at the keyboard: the version check is off until the player turns it on,
# then runs; an update from a release folder is checked against its hash list, put in place, and
# started; the new copy deletes the old file and rebuilds a game folder an older Revival built; a
# wrong hash list and a folder Revival cannot write to change nothing; Uninstall takes the
# update choice away.
#
# Usage: DISPLAY=:96 tools/self-update-test.sh
#   Needs the lane prefix from `tools/wine-lane.sh setup` (disc on D:), Wine's own desktop OFF
#   (`tools/wine-lane.sh desktop off`), a virtual screen with a window manager on $DISPLAY (Xvfb
#   plus openbox), xdotool, ImageMagick's import, and a built launcher. Refuses to run over an
#   existing Revival install, its data folder or C:\Games in the prefix.
#   Revival runs from the lane's own copy (wine-lane.sh's launcher folder), never from the build
#   output, so the update replaces only that copy.
# The release folder: the update hook (--update-from) reads CyberStormRevival.exe,
# SHA256SUMS and VERSION from a folder instead of GitHub; every check a real update makes still
# runs. The "new version" is this build with 64 marker bytes appended, so its fingerprint differs
# and the swap can be seen, while it still runs.
# Checks (each prints ok or FAIL):
#   1. Install from the disc; Finish on the last page leaves the check off: no update.toml, and
#      no "update check" line in the log (off means no request at all).
#   2. Settings: tick "Automatically check for new versions of Revival" (Alt+U, on the Updates tab) and Save: update.toml says check = true.
#      Start again: the log has an "update check:" line within 60 s.
#   3. Start with --update-from <good folder>: the offer is logged; the install record is then
#      made to say Revival 0.0.1 built the game; the notice link (Shift+Tab, Enter) starts
#      the update. Within 60 s: a new Revival process, its file is the marked build, no
#      .old.exe or .new.exe is left, the log says the old file was deleted and the game program
#      was rebuilt (was 0.0.1), the record says this version again, and the game program equals
#      the one before (same settings, same build).
#   4. Negative control: --update-from a folder whose hash list names another fingerprint: the
#      log says the file is not the one the list describes, the box appears, Revival's file is
#      unchanged, no .new.exe is left, and the same process is still running.
#   5. Negative control: the launcher folder made read-only: the log names the folder Revival
#      could not write to, and nothing was renamed.
#   6. Uninstall: update.toml is gone.
# Exit: 0 pass; 1 a check failed; 2 bad set-up. Leaves the prefix clean on a pass.
# The game copy: set CYBERSTORM_GAME_DIR (default $HOME/games/cyberstorm) once to the folder
# holding it; every default path here comes from it (tools/game-dir.sh lists the layout and the
# variables that still override it).
set -euo pipefail
CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=game-dir.sh
source "$(dirname "${BASH_SOURCE[0]}")/game-dir.sh"
export WINEDEBUG=${WINEDEBUG:--all}
: "${DISPLAY:?set DISPLAY to a virtual screen with a window manager, e.g. DISPLAY=:96}"
EXE="$CRATE/target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe"
C="$WINEPREFIX/drive_c"; U="$C/users/$USER"; DATA="$U/AppData/Local/CyberStormRevival"
G="$C/Games/CyberStorm"; TOML="$G/launcher.toml"; RECORD="$DATA/install.toml"; CHOICE="$DATA/update.toml"
RUN="$WINEPREFIX/../launcher"
WELCOME="MissionForce: CyberStorm Revival [0-9]+\\.[0-9]+\\.[0-9]+"; INSTALL="Install CyberStorm"; SETTINGS="Game settings"
revival_run_dir
SHOTS=${SHOTS:-$REVIVAL_RUN_DIR/self-update-shots}
VER=$(sed -n 's/^version = "\(.*\)"/\1/p' "$CRATE/Cargo.toml" | head -1)
work=$(mktemp -d); trap 'chmod -R u+w "$RUN" 2>/dev/null || true; rm -rf "$work"' EXIT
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
# Focus the newest window titled exactly $1 (waiting up to 60 s for it), then press keys $2...
keys() {
  local title=$1; shift
  wait_for 60 has "$title" || { echo "no window titled $title"; return 1; }
  xdotool search --name "^$title\$" | tail -1 | xargs -I{} xdotool windowactivate --sync {} 2>/dev/null || true
  pause 0.5
  [ $# -eq 0 ] || xdotool key --delay 250 "$@"
  pause 1
}
log() { cat "$DATA"/logs/*.log 2>/dev/null; }
mark() { M=$(log | wc -l); }
since() { log | tail -n +"$((M + 1))"; }
in_log() { since | grep -q -F "$1"; }
stop() { wineserver -k 2>/dev/null || true; pause 1; }
revival_pids() { pgrep -f -i 'CyberStormRevival\.exe' || true; }
sha() { sha256sum "$1" | cut -c1-64; }
# Wine sees the Linux file system as drive Z:.
z() { echo "Z:$(readlink -f "$1" | tr / '\\')"; }
# Start Revival from the lane's copy with arguments, as wine-lane.sh start does without them.
start_with() { (cd "$RUN" && setsid nohup wine CyberStormRevival.exe "$@" >"$REVIVAL_RUN_DIR/wine-lane.log" 2>&1 &); }
# A release folder for version $2 holding program $1, with a hash list whose fingerprint is $3
# (the program's own when empty).
release() {
  local dir="$work/release-$4"; mkdir -p "$dir"
  cp "$1" "$dir/CyberStormRevival.exe"
  local h=${3:-$(sha "$dir/CyberStormRevival.exe")}
  printf '%s  CyberStormRevival.exe\n' "$h" > "$dir/SHA256SUMS"
  echo "$2" > "$dir/VERSION"
  echo "$dir"
}
# Press the notice line's link: from Play, the first row, Shift+Tab reaches the notice.
press_notice() { keys "$WELCOME" shift+Tab Return; }

echo "== 0. set-up"
[ -f "$EXE" ] || { echo "no launcher at $EXE; build it first"; exit 2; }
[ ! -e "$DATA" ] || { echo "Revival's data folder is already in the prefix; run Uninstall or move it aside first"; exit 2; }
[ ! -e "$C/Games" ] || { echo "C:\\Games already exists in the prefix; remove it first"; exit 2; }
mkdir -p "$SHOTS"
cp "$EXE" "$work/new.exe"; head -c 64 /dev/zero | tr '\0' 'U' >> "$work/new.exe"
NEW_SHA=$(sha "$work/new.exe")
stop
bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1
wait_for 60 has "$WELCOME" || { echo "Revival did not start"; exit 2; }
pause 3

echo "== 1. install; the check stays off"
mark
keys "$WELCOME" alt+i; keys "$INSTALL" Return
pause 1; xdotool key ctrl+a; xdotool type --delay 30 'C:\Games\CyberStorm'
pause 1; xdotool key Return; pause 1.5; xdotool key Up; pause 0.5; xdotool key alt+i
wait_for 180 test -f "$TOML" && ok "installed" || { bad "the install did not finish"; stop; exit 1; }
pause 3; import -window root "$SHOTS/done-page.png" 2>/dev/null || true
keys "$INSTALL" Return   # Finish (it has the focus), with the version check box left as it is
wait_for 20 bash -c "! xdotool search --name '^$INSTALL\$' >/dev/null 2>&1" || true
[ ! -e "$CHOICE" ] && ok "no update.toml: the check is off by default" || bad "update.toml exists after an install left the box alone"
in_log "update check" && bad "an update check ran although it is off" || ok "no update check while it is off"

echo "== 2. turn it on in Settings"
keys "$WELCOME" alt+s
wait_for 20 has "$SETTINGS" || bad "no Settings window"
import -window root "$SHOTS/settings.png" 2>/dev/null || true
keys "$SETTINGS" alt+u alt+s
wait_for 120 bash -c "! xdotool search --name '^$SETTINGS\$' >/dev/null 2>&1" || bad "Settings is still open after Save"
grep -q -x 'check = true' "$CHOICE" 2>/dev/null && ok "update.toml: check = true" || bad "update.toml does not say check = true"
stop; mark
bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1
wait_for 60 bash -c "cat '$DATA'/logs/*.log | tail -n +$((M + 1)) | grep -q 'update check:'" \
  && ok "the check ran: $(since | grep -o 'update check:.*' | head -1)" || bad "no update check line within 60 s"
stop

echo "== 3. update from a release folder"
GAME_BEFORE=$(sha "$G/game/CSTORM.exe")
good=$(release "$work/new.exe" 9.9.9 "" good)
mark
start_with --update-from "$(z "$good")"
wait_for 60 has "$WELCOME" || bad "Revival did not start with the release folder"
pause 3
in_log "offers version 9.9.9" && ok "the release folder's version is offered" || bad "no offer in the log"
import -window root "$SHOTS/notice-newer.png" 2>/dev/null || true
OLD_PID=$(revival_pids | head -1)
# The new copy reads the record when it starts: say an older Revival built the game folder.
python3 -I -c 'import re, sys; p = sys.argv[1]; t = open(p, newline="").read()
open(p, "w", newline="").write(re.sub(r"(?m)^launcher_version = \"[^\"]*\"", "launcher_version = \"0.0.1\"", t))' "$RECORD"
grep -q '^launcher_version = "0.0.1"' "$RECORD" || bad "the record could not be set to 0.0.1"
press_notice
wait_for 60 in_log "the previous version's file was deleted" && ok "the new copy deleted the old file" || bad "no 'deleted' line from a new copy"
NEW_PID=$(revival_pids | head -1)
[ -n "$NEW_PID" ] && [ "$NEW_PID" != "$OLD_PID" ] && ok "a new Revival process is running ($OLD_PID -> $NEW_PID)" || bad "no new process (was $OLD_PID, now ${NEW_PID:-none})"
[ "$(sha "$RUN/CyberStormRevival.exe")" = "$NEW_SHA" ] && ok "Revival's file is now the new version" || bad "Revival's file is not the new version"
[ ! -e "$RUN/CyberStormRevival.old.exe" ] && [ ! -e "$RUN/CyberStormRevival.new.exe" ] && ok "no old or new copy is left beside it" || bad "a .old.exe or .new.exe was left: $(ls "$RUN")"
wait_for 120 in_log "game program rebuilt for Revival $VER (was 0.0.1)" && ok "the game folder was rebuilt for $VER" || bad "no rebuild line"
pause 2; import -window root "$SHOTS/notice-rebuilt.png" 2>/dev/null || true
grep -q "^launcher_version = \"$VER\"" "$RECORD" && ok "the record says $VER again" || bad "the record still says: $(grep launcher_version "$RECORD")"
[ "$(sha "$G/game/CSTORM.exe")" = "$GAME_BEFORE" ] && ok "the rebuilt game program equals the one before" || bad "the rebuilt game program differs"
stop

echo "== 4. a wrong hash list changes nothing"
wrong=$(release "$EXE" 9.9.9 "$(printf '0%.0s' $(seq 64))" wrong)
before=$(sha "$RUN/CyberStormRevival.exe")
mark
start_with --update-from "$(z "$wrong")"
wait_for 60 has "$WELCOME" || bad "Revival did not start"
pause 3; PID=$(revival_pids | head -1)
press_notice
wait_for 30 in_log "is not the one the release's hash list describes" && ok "refused: the file is not the one the list describes" || bad "no refusal in the log"
pause 1; import -window root "$SHOTS/update-failed-box.png" 2>/dev/null || true
xdotool key Escape; pause 2
[ "$(sha "$RUN/CyberStormRevival.exe")" = "$before" ] && ok "Revival's file is unchanged" || bad "Revival's file changed"
[ ! -e "$RUN/CyberStormRevival.new.exe" ] && ok "no .new.exe is left" || bad "a .new.exe was left"
[ "$(revival_pids | head -1)" = "$PID" ] && ok "the same Revival is still running" || bad "Revival restarted or closed"
pause 1; import -window root "$SHOTS/notice-fallback.png" 2>/dev/null || true
stop

echo "== 5. a folder Revival cannot write to changes nothing"
good=$(release "$work/new.exe" 9.9.9 "" good2)
before=$(sha "$RUN/CyberStormRevival.exe")
mark
chmod a-w "$RUN"
start_with --update-from "$(z "$good")"
wait_for 60 has "$WELCOME" || bad "Revival did not start"
pause 3
press_notice
wait_for 30 in_log "could not be written to" && ok "refused: the folder could not be written to" || bad "no refusal in the log"
xdotool key Escape; pause 2
chmod u+w "$RUN"
[ "$(sha "$RUN/CyberStormRevival.exe")" = "$before" ] && [ ! -e "$RUN/CyberStormRevival.old.exe" ] && ok "nothing was renamed" || bad "files changed in the launcher folder"
stop

echo "== 6. Uninstall takes the update choice away"
bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1
wait_for 60 has "$WELCOME" || bad "Revival did not start"
pause 3
keys "$WELCOME" alt+u
wait_for 20 has "Uninstall CyberStorm" || bad "no Uninstall dialog"
keys "Uninstall CyberStorm" alt+u
pause 3; xdotool key Return
wait_for 30 bash -c '[ -z "$(pgrep -f -i "CyberStormRevival\.exe" || true)" ]' || true
[ ! -e "$CHOICE" ] && ok "update.toml is gone" || bad "update.toml is still there"

stop
if [ $fail -eq 0 ]; then
  rm -rf "$C/Games" "$DATA" "$U/Desktop/MissionForce CyberStorm Revival.lnk" "$U/Documents/CyberStorm saved games"
fi
[ $fail -eq 0 ] && echo "self-update-test: pass" || echo "self-update-test: FAILED"
exit $fail
