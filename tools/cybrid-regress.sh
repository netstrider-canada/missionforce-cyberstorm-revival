#!/usr/bin/env bash
# cybrid-regress.sh - check T10, a pixel comparison: with both Cybrid choices off (as
# installed), a human Herc's Herc Upgrade screen and a human Herc's Shields panel in battle must
# look exactly as they do on release 0.2.2, under Wine, with no person at the keyboard. The other
# half of T10 (save, fit, settings, install-flow, dialogs, remove and update tests passing as
# before) is those scripts, run on their own.
#
# Usage: DISPLAY=:96 tools/cybrid-regress.sh
#        DISPLAY=:96 OLD_LAUNCHER=<0.2.2 exe> LAUNCHER=<build under test> tools/cybrid-regress.sh
#   OLD_LAUNCHER defaults to target/release-0.2.2/CyberStormRevival.exe, LAUNCHER to the release
#   build in target/. Needs what tools/cybrid-test.sh needs (the lane prefix from
#   `tools/wine-lane.sh setup`, the disc on D:, Wine's own desktop off, a 1920 x 1080 screen with
#   openbox on $DISPLAY, xdotool, xwininfo, ImageMagick, Python 3.11+ with Pillow) and refuses to
#   run over an existing install. The disc (1.00) only.
# Steps: install the disc with the build under test, check launcher.toml holds neither Cybrid
#   choice switched on, start a career and save it at the Herc Base (BASE.CBS, kept in the work
#   folder), then for each build in turn (under test, then 0.2.2; the 0.2.2 build installs into a
#   fresh C:\Games\CyberStorm): load BASE.CBS, Herc Bay > Manage Hercs > Seiki SunFire (a Remora)
#   > its Herc Upgrade screen, shot twice; Cancel, Done, back to the base; Launch Mission (the Training
#   mission the new career starts with), past the turn 1 screen, Units > Fast Shadow (a Shadow) >
#   Shields, shot. The same save is used for both builds, so the career is identical.
# Checks (each prints ok or FAIL; screenshots in $SHOTS, default $REVIVAL_RUN_DIR/regress-shots, named
#   regress-<build>-<screen>.png; a difference image regress-diff-<screen>.png is written):
#   R1 the upgrade screen's left panel (the part rows, name, buttons; x 0 to 819) is identical
#      between the builds: no pixel differs by more than 40 in any channel. The turning wireframe
#      (x 820 and right) moves between frames, so it is checked only to be drawn on both (over
#      20,000 blue or green pixels), as tools/cybrid-test.sh's T2 does.
#   R2 the Shields panel (x 0 to 309, y 590 to 899 of the screen, the area tools/cybrid-test.sh's
#      T7 compares) is identical between the builds by the same rule, leaving out the grey box
#      round the centre crosshair (x 127 to 174, y 722 to 770 of the screen), which the game draws
#      at one of two sizes per launch. The Herc's facing at the mission's start also changes from
#      launch to launch and the panel's silhouette turns with it, so 0.2.2's battle is launched
#      again (up to R2_TRIES launches in all, default 6) until one matches exactly; none matching
#      is a FAIL.
#   No error box comes at any step on either build.
# Screen positions are those of tools/cybrid-test.sh (read 2026-12-03 under openbox, disc 1.00);
#   copied here rather than sourced, because that script runs its checks when sourced.
# Exit: 0 pass; 1 a check failed; 2 bad set-up. Leaves the prefix clean on a pass.
# Written 2026-12-03. Checks T1 to T8, T11 and T12 are in tools/cybrid-test.sh.
# The game copy: set CYBERSTORM_GAME_DIR (default $HOME/games/cyberstorm) once to the folder
# holding it; every default path here comes from it (tools/game-dir.sh lists the layout and the
# variables that still override it).
set -euo pipefail
LANE_NAME=regress
SOURCE=disc
source "$(dirname "${BASH_SOURCE[0]}")/lane-lib.sh"
NEW_EXE=$EXE
OLD_EXE=${OLD_LAUNCHER:-$CRATE/target/release-0.2.2/CyberStormRevival.exe}
[ -f "$OLD_EXE" ] || { echo "no 0.2.2 launcher at $OLD_EXE"; exit 2; }

# --- probes (as tools/cybrid-test.sh) -------------------------------------------------------------
# wire NAME: bright green or blue pixels right of the list (a picture is over 20,000).
# rows NAME: green text pixels in the left panel (the Herc Upgrade screen: over 15,000).
# dark NAME: near-black pixels right of centre (the "Starting turn" screen: over 140,000).
# equal NAME: green pixels of the Equalize button (over 1,000 when the Shields panel is open).
probe() {
  python3 -I - "$1" "$(S "$2")" <<'PY'
import sys
from PIL import Image
kind, f = sys.argv[1], sys.argv[2]
im = Image.open(f).convert('RGB')
if kind == 'wire':
    print(sum(1 for p in im.crop((820, 200, 1640, 1000)).getdata()
              if (p[1] > 200 and p[0] < 120 and p[2] < 120) or (p[2] > 200 and p[0] < 120 and p[1] < 120)))
elif kind == 'rows':
    print(sum(1 for p in im.crop((300, 120, 770, 1000)).getdata() if p[1] > 150 and p[0] < 120 and p[2] < 120))
elif kind == 'dark':
    print(sum(1 for p in im.crop((1300, 100, 1600, 600)).getdata() if sum(p) < 60))
elif kind == 'equal':
    print(sum(1 for p in im.crop((40, 930, 260, 1000)).getdata() if p[1] > 150 and p[0] < 120 and p[2] < 120))
PY
}
# compare A B X0 Y0 X1 Y1 OUT [MX0 MY0 MX1 MY1]: the number of pixels differing by more than 40 in
#   any channel in the box (X0, Y0)-(X1, Y1) of shots A and B, leaving out the optional mask box
#   (MX0, MY0)-(MX1, MY1) (screen positions; blacked out in both before comparing); writes the
#   difference image to shot OUT.
compare() {
  python3 -I - "$(S "$1")" "$(S "$2")" "$3" "$4" "$5" "$6" "$(S "$7")" "${@:8}" <<'PY'
import sys
from PIL import Image, ImageChops, ImageDraw
a, b = sys.argv[1], sys.argv[2]
box = tuple(int(v) for v in sys.argv[3:7])
ims = [Image.open(f).convert('RGB') for f in (a, b)]
if len(sys.argv) >= 12:
    mask = tuple(int(v) for v in sys.argv[8:12])
    for im in ims:
        ImageDraw.Draw(im).rectangle(mask, fill=(0, 0, 0))
ia, ib = (im.crop(box) for im in ims)
d = ImageChops.difference(ia, ib)
d.point(lambda v: 255 if v > 40 else 0).save(sys.argv[7])
print(sum(1 for p in d.getdata() if max(p) > 40))
PY
}
# The grey box round the Shields panel's centre crosshair: drawn at one of two sizes per launch
#   (seen 2026-12-04: 574 px between two launches with the same facing, all inside panel x 129
#   to 172, y 134 to 178), so R2 leaves it out, with a pixel or two to spare.
R2_MASK="127 722 174 770"
boxes() { xdotool search --onlyvisible --name '^Problem!$' 2>/dev/null | wc -l || true; }
# noboxes WHAT: FAIL if a "Problem!" box is on screen (closing it with Enter), ok otherwise.
noboxes() {
  pause 1
  if [ "$(boxes)" -eq 0 ]; then ok "$1: no error box"; return; fi
  bad "$1: an error box came"
  local id; for id in $(xdotool search --onlyvisible --name '^Problem!$'); do xdotool windowactivate --sync "$id" 2>/dev/null || true; xdotool key Return; pause 1; done
}
gload() {
  geom "load-$1-pre"
  menu 47
  wait_for 15 has "Open" || { shot "load-$1-noopen"; return 1; }
  keys "Open"; xdotool key End shift+Home Delete; xdotool type --delay 40 "C:\\Games\\CyberStorm\\game\\$1"; pause 0.5; xdotool key Return; pause 10
  shot "load-$1"; local n; n=$(loaded "load-$1")
  focus_game; xdotool key Return; pause 3
  [ "$n" -ge 20000 ] && alive
}
herc_bay() { clickb 60 341; pause 5; }
manage() { clickb 70 402; pause 6; }
to_base_from_bay() { clickb 101 422; pause 6; }
ROW2="58 64"; CANCEL="295 461"
unit() { menuitem 160 "$1"; pause 3; }
SHIELDS="230 414"

# install BUILD_EXE: a fresh disc install with that build.
install_with() {
  stop; rm -rf "$C/Games" "$DATA" "$U/Desktop/MissionForce CyberStorm Revival.lnk"
  EXE=$1; lane_install
}
# screens TAG: from BASE.CBS, shoot the human upgrade screen and the human Shields panel.
screens() {
  local t=$1
  stop; start_game; running || { bad "$t: the game did not start"; return; }
  gload BASE.CBS || { bad "$t: BASE.CBS did not load; $(S load-BASE.CBS)"; return; }
  herc_bay; manage; geom "$t-mh"
  [ "$(probe rows "$t-mh")" -lt 5000 ] || { note "$t: Manage Hercs not open at the first try; trying again"; herc_bay; manage; geom "$t-mh"; }
  clickb $ROW2; pause 8; shot "$t-up"; pause 0.7; shot "$t-up2"
  noboxes "$t: the Remora's Herc Upgrade screen"
  local w r; w=$(probe wire "$t-up"); r=$(probe rows "$t-up")
  [ "$w" -gt 20000 ] && [ "$r" -gt 15000 ] && ok "$t: the Remora's upgrade screen is up with its wireframe ($r row px, $w wireframe px)" \
    || bad "$t: upgrade screen rows $r, wireframe $w; $(S "$t-up")"
  clickb $CANCEL; pause 4; clickb $CANCEL; pause 4; to_base_from_bay   # Cancel, then Manage Hercs' Done
  launch_shields "$t"
}
# battle TAG: restart, load BASE.CBS and shoot the Shields panel (a new battle, a new facing).
battle() {
  stop; start_game; running || { bad "$1: the game did not start"; return; }
  gload BASE.CBS || { bad "$1: BASE.CBS did not load; $(S load-BASE.CBS)"; return; }
  launch_shields "$1"
}
# launch_shields TAG: from the Herc Base, Launch Mission, past the turn 1 screen, Units > Fast
#   Shadow > Shields, shot TAG-shields; then stop the game.
launch_shields() {
  local t=$1
  geom "$t-base"; clickb 85 402; pause 20
  noboxes "$t: Launch Mission"
  shot "$t-turn1"
  [ "$(probe dark "$t-turn1")" -gt 140000 ] || { bad "$t: no turn 1 screen; $(S "$t-turn1")"; return; }
  focus_game; xdotool key Return; pause 8
  unit 30; click $SHIELDS; pause 4; shot "$t-shields"
  noboxes "$t: the Shadow's Shields panel"
  [ "$(probe equal "$t-shields")" -gt 1000 ] && ok "$t: the Shields panel is open" || bad "$t: the Shields panel did not open; $(S "$t-shields")"
  alive || bad "$t: the game ended"
  stop
}

echo "== 0. set-up: the build under test, both Cybrid choices off"
lane_preflight
install_with "$NEW_EXE"
if grep -Eq '^(cybrids_for_sale|cybrid_refit) *= *true' "$TOML"; then bad "launcher.toml has a Cybrid choice on"; lane_finish cybrid-regress; fi
ok "launcher.toml has neither Cybrid choice on"
echo "== 1. a career saved at the Herc Base"
start_game; running || { bad "the game did not start"; lane_finish cybrid-regress; }
to_base base
menu 30
if wait_for 15 has "Save As"; then
  keys "Save As"; xdotool key End shift+Home Delete; xdotool type --delay 40 'C:\Games\CyberStorm\game\BASE.CBS'; pause 0.5; xdotool key Return; pause 6
fi
BASE=$(find "$G/game" -maxdepth 1 -iname BASE.CBS | head -1)
[ -n "$BASE" ] && [ -s "$BASE" ] && ok "BASE.CBS saved" || { bad "no BASE.CBS; $(S base-base)"; lane_finish cybrid-regress; }
cp "$BASE" "$work/BASE.CBS"
stop

echo "== 2. the build under test"
screens new
echo "== 3. release 0.2.2"
install_with "$OLD_EXE"
cp "$work/BASE.CBS" "$G/game/BASE.CBS"
screens old

echo "== 4. R1, R2: the pixel comparison"
if [ -f "$(S new-up)" ] && [ -f "$(S old-up)" ]; then
  n=$(compare new-up old-up 0 0 820 1080 diff-up)
  [ "$n" -eq 0 ] && ok "R1: the Remora's upgrade screen (left panel) is identical to 0.2.2" \
    || bad "R1: $n pixels differ from 0.2.2 in the upgrade screen's left panel; $(S diff-up)"
  note "R1: the wireframe side differs by $(compare new-up old-up 820 0 1920 1080 diff-up-wire) px between the builds and by $(compare new-up new-up2 820 0 1920 1080 diff-up-frames) px between two frames of the same build (it turns)"
else
  bad "R1: an upgrade screen shot is missing"
fi
if [ -f "$(S new-shields)" ] && [ -f "$(S old-shields)" ]; then
  n=$(compare new-shields old-shields 0 590 310 900 diff-shields $R2_MASK); o=old; try=1
  # The centre crosshair's box is left out (R2_MASK). The Herc's facing at the start of the
  #   Training mission also changes from launch to launch, and the
  #   panel's silhouette turns with it (seen 2026-12-03: one launch of each build differed from
  #   another launch of the same build by 3,460 and 4,071 px). So 0.2.2's battle is launched
  #   again, up to R2_TRIES times in all, until one launch shows the same facing; any exact match
  #   proves the same drawing, and no match in R2_TRIES launches fails.
  while [ "$n" -ne 0 ] && [ "$try" -lt "${R2_TRIES:-6}" ]; do
    note "R2: launch $try of 0.2.2 differs by $n px (another facing?); launching its battle again"
    try=$((try + 1)); o="old-r$try"; battle "$o"
    [ -f "$(S "$o-shields")" ] || continue
    n=$(compare new-shields "$o-shields" 0 590 310 900 diff-shields $R2_MASK)
  done
  [ "$n" -eq 0 ] && ok "R2: the Shadow's Shields panel is identical to 0.2.2 (0.2.2 launch $try)" \
    || bad "R2: $n pixels differ from 0.2.2 in the Shields panel after $try launches; $(S diff-shields)"
  note "R2: the whole battle screen differs by $(compare new-shields "$o-shields" 0 0 1920 1080 diff-battle) px (the map's water and lights move)"
else
  bad "R2: a Shields panel shot is missing"
fi
lane_finish cybrid-regress
