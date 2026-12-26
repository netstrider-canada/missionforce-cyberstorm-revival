#!/usr/bin/env bash
# cybrid-test.sh - prove a player's Cybrid no longer brings an error box or a crash on the Herc
# Bay screens and in battle (group F: patches Y1 to Y5 and Y7), that the shop offers a
# Cybrid only when asked and earned (group S), and that a Cybrid's parts are locked, or with refit
# all but its battery free (group L), and that a Cybrid's upgrade screen is cleaned as a human
# Herc's is (Y7), under Wine, with no person at the keyboard. Its checks are named T1 to T8,
# T11 and T12 below (T10 is tools/cybrid-regress.sh).
#
# Usage: DISPLAY=:96 tools/cybrid-test.sh                           the disc (1.00)
#        DISPLAY=:96 CYBRID_UPDATE=1 tools/cybrid-test.sh           Sierra's 1.1 update (downloads it)
#        DISPLAY=:96 CYBRID_GOG=<GOG folder> tools/cybrid-test.sh   a GOG copy
#   Needs what tools/save-test.sh needs (the lane prefix from `tools/wine-lane.sh setup`, Wine's
#   own desktop off, a 1920 x 1080 screen with openbox on $DISPLAY, xdotool, xwininfo, ImageMagick,
#   Python 3.11+ with Pillow, a built launcher) and refuses to run over an existing install.
#   CYBRID_ONLY=t1,t2,t7,t12,t3,t4,t5,t6,t11,t8 runs only the named checks (default all ten; t6 turns the
#   refit on, so it runs after t5; t11 turns it on itself when it is off; t8 checks the shop listing
#   only when t4 has turned the shop on). T11_CONTROL=1 adds T11's negative control (see T11 below).
#   T8_FIRE=1 also opens the Fire panel of the first unit at each turn of T8's fight and shoots it
#   (t8-fire-t<turn>): the target view with the enemy it picked, for T12 (d).
#   T8_CAREERS, T8_TRIES and T8_TURNS bound T8's search for a Quick Assault and its fight (see T8 below).
#   T8_FROM=<T8R.CBS> skips that search and uses a mission an earlier run accepted (see T8 below).
# The saves: a new career is started and saved at the Herc Base (BASE.CBS); tools/cybrid-save.py
#   then writes copies with a Herc's chassis changed
#   (Fast Shadow is a Shadow, Seiki SunFire a Remora). Every save lives only in the game folder of
#   the test install and is deleted with it; nothing from the game is committed.
# Every scripted step is confirmed before its result counts: a load by the game's teal "Game
#   loaded successfully" box, a screen by a probe of its screenshot (the upgrade screen's list of
#   part rows; the Shields panel's silhouette; the dark "Starting turn" screen), and every
#   "Problem!" box is closed with Enter and counted only once its window is seen gone.
# Checks (each prints ok or FAIL; screenshots in $SHOTS, default $REVIVAL_RUN_DIR/cybrid-shots). T3
#   and T4 (2026-12-03) count the rows of Purchase New Herc's list from its screenshot (green
#   text bands); a row is told to be a Cybrid design by comparing with the same save without the
#   defeat bit, so the human rows a save's part bits allow cancel out:
#   T1 negative control: a copy of the installed exe with Y2a's original bytes put back (from this
#      edition's patch table). Herc Bay > Manage Hercs > click a Specter must bring the game's
#      error box (the upgrade screen's). Passes only if the box comes: that proves T2 reaches the fixed code.
#   T2 Manage Hercs with Fast Shadow made each chassis 9 to 17 in turn: the screen opens, hover and
#      click bring no box, the click opens the Herc Upgrade screen with no wireframe, Cancel and
#      Done return; then a human Herc (Seiki SunFire) still shows its list picture and wireframe.
#   T7 battle (the Training mission): Fast Shadow as chassis 9, 10, 13, 14, 16 and 17 beside the
#      Remora, and an all-Cybrid force (Specter and Genocite): Launch Mission brings no box and the
#      turn 1 screen; for the Specter beside the Remora and for the all-Cybrid force the Shields
#      panel opens for each unit with no box, its values move when the hexagon is clicked and
#      Equalize puts them back; the all-Cybrid force ends turn 1 and reaches turn 2.
#   T3 shop with cybrids_for_sale off (as installed): a save with every defeat bit (items 1 to 9),
#      every Cybrid chassis and battery bit and the parts of five Cybrid designs lists exactly the
#      rows of the same save without the defeat bits; later, with the shop on, the same save lists
#      more rows (so the save would have shown Cybrids).
#   Then launcher.toml gets cybrids_for_sale = true and Settings > Save rebuilds the game: the log
#      says so and the exe is the pinned shop-on build (1.00; the others are printed).
#   T4 (a) the Specter v1 parts and the Specter's defeat bit (item 2): one row more than (b), the
#      same save without the defeat bit; hover, click (its Herc Configuration), Cancel; Purchase it,
#      Done, save: the save holds a third Herc of chassis 10 and credits 1,000,000 less its price
#      (32,600 on 1.00); the save loads. (c) the defeat bit but one part bit (553) clear: the same
#      rows as without the defeat bit. (d) the defeat bits of 9, 13, 14 and 17 with the parts of one
#      design each: at least four rows more than without them; every row hovered, clicked and
#      Cancelled with no box. Linking a pilot is not driven.
#   T5 the parts lock as installed (refit off): L5.CBS is V10.CBS with 1,000,000 credits; on
#      the Specter's Herc Upgrade screen each of the 23 part rows is clicked and none opens
#      Available Components (its red Component Description stays away; the parts list stays);
#      Repair and its Repair Herc, Sell and its Cancel work with no box; Seiki SunFire's rows 2, 3
#      and 12 open the list (Cancel closes it); saved as L5B.CBS: credits and the Specter's parts unchanged; then
#      Sell Herc: saved as L5C.CBS, the Specter is gone and the game's resale value is paid (16,461
#      on 1.00: L5's Specter carries Fast Shadow's parts).
#   T6 refit on, set through the real Settings window by keyboard: Alt+E ticks Cybrids for
#      sale, Tab moves to the refit box, Space ticks it (when the shop is already on, as after T4,
#      Alt+C ticks it), Enter presses Save; the log says
#      the game was rebuilt, launcher.toml holds both choices and the exe is the pinned refit build
#      (1.00). Then on the Specter's screen the battery row (row 7, slot 6) opens nothing, the
#      chassis row (row 1) opens nothing as in the game for every Herc, and every other row opens
#      Available Components (Cancel closes each; each list is shot for a person:
#      the game's own builder offers only parts the rank covers, and no Cybrid battery can appear
#      because only the battery row could hold one); an empty weapon row (row 16) is fitted with
#      the list's SE400 Laser and Purchase: saved as L6.CBS, the credits fell by exactly its price
#      (750 on 1.00 at the career's start rank) and the Specter's row 16 holds a part.
#   T8 a real mission won: new careers are started (up to T8_CAREERS, default
#      8) until Select Mission's rows 5 to 8 are a Quick Assault (read from the row's text); one is
#      accepted (T8R.CBS); the force is QS013's Shamrock and DOOM made a Nihilus at part health 60
#      (T8S.CBS); launch, then Defend both units and End Turn until "Cybrid threat eliminated"
#      (up to T8_TURNS, default 15, a launch; up to T8_TRIES, default 3, launches) with no box; Yes, the debriefing, Done and the promotion screens
#      with no box; saved (T8K.CBS): at least one new defeat item and not the player's Nihilus's;
#      the Nihilus's Herc Upgrade screen, Repair, Repair Herc: every part 100 (T8P.CBS); restart,
#      load, its screen opens, saved again (T8L.CBS) equal to T8P in both Hercs, the availability
#      set and the credits; with the shop on (after t4) and a Specter killed, the Specter row shows.
#   T12 (the Cybrid ring pictures) the fitted pictures in battle's bottom bar: the
#      game folder's CYBDATA1.RBX is the edition's pinned fitted archive; then for the Arachnus
#      (V13), Nihilus (V17), Verminius (V9) and Specter (V10), each beside the Remora: Remora,
#      Cybrid, Remora, Cybrid are selected in turn and shot. (a) with the Cybrid selected, the bar
#      right of the 80 x 80 cell (the arrow buttons and Defend) equals the Remora's shot pixel for
#      pixel, and the cell holds the Cybrid's picture; (b) it stays clean at each later selection;
#      (c) the Cybrid's Shields panel opens with no box, and its picture is green like the Remora's
#      (the green Shields pictures, 6 to 11 of the fitted set): no pixel of the panel's centre has
#      one of the battle palette's Cybrid whites (indices 16 to 21), over 1,000 have its human
#      greens (234 to 245), and each of those greens also shows in the Remora's own Shields panel,
#      shot in the Arachnus's fight. (e) negative control: the game folder's
#      CYBDATA1.RBX swapped for the pristine one (the game folder of 0.3.0, whose exe, DLL and
#      sound archives are the same files): with the Arachnus selected the same probe must FAIL
#      (its picture runs over the buttons), and its Shields panel must show the white; passes
#      only if both do. The Remora's cell is also
#      compared with the control's (the human picture unchanged). (d), the target view with an
#      enemy Cybrid, is not driven here. Cell and bar positions are screen pixels of the 1920 x 1080
#      lane (picture about 2.33 wide and 2.10 high per game pixel; the cell at x 609-795,
#      y 879-1046, measured from the ring's teal sides, 2026-12-07). T12_BEFORE="V17 V9 V10"
#      also shoots those kinds with the unfitted archive during the control, for a person.
# Screen positions are game pixels of the 640 x 480 picture (clickb) at the Herc Base and Herc Bay,
#   and screen pixels of the 1920 x 1080 lane in battle, where the picture fills the window (read
#   2026-12-03 under openbox, disc 1.00).
# Exit: 0 pass; 1 a check failed; 2 bad set-up. Leaves the prefix clean on a pass.
# Never edit this script while a run is executing it: bash reads a script as it goes.
# The game copy: set CYBERSTORM_GAME_DIR (default $HOME/games/cyberstorm) once to the folder
# holding it; every default path here comes from it (tools/game-dir.sh lists the layout and the
# variables that still override it).
set -euo pipefail
LANE_NAME=cybrid
CYBRID_GOG=${CYBRID_GOG:-${CYBERSTORM_GOG:-}}; SOURCE=disc; [ "${CYBRID_UPDATE:-0}" = 1 ] && SOURCE=update; [ -n "${CYBRID_GOG:-}" ] && { SOURCE=gog; GOG_SRC=$CYBRID_GOG; }
ONLY=${CYBRID_ONLY:-t1,t2,t7,t12,t3,t4,t5,t6,t11,t8}
# Install, the base, menus, shots and crash detection: tools/lane-lib.sh.
source "$(dirname "${BASH_SOURCE[0]}")/lane-lib.sh"
SAVE_TOOL="python3 -I $CRATE/tools/cybrid-save.py"
want() { [[ ",$ONLY," == *",$1,"* ]]; }

# --- probes of a screenshot --------------------------------------------------------------------
# probe KIND NAME: one number read from shot NAME.
#   wire   bright green or bright blue pixels right of the list (a Herc's list picture is green,
#          its turning wireframe on the upgrade screen blue; under 10,000 is the bare grid, a
#          picture is over 20,000)
#   rows   green text pixels in the left panel (Manage Hercs under 5,000; the Herc Upgrade screen,
#          with its 23 part rows, over 15,000)
#   panel  picture pixels in the Shields panel's centre: off-white (a Cybrid's silhouette) or the
#          panel's green (a human Herc's); the empty hexagon's crosshair is under 300
#   equal  green pixels of the Equalize button (over 1,000 when the Shields panel is open; 0 on the
#          Move panel)
#   config yellow text pixels in the left panel (a Herc Configuration page, its name and parts in
#          yellow: over 12,000; the Purchase list, all green: 0)
#   dark   near-black pixels of a 300 x 500 patch right of centre (the "Starting turn" screen
#          over 140,000; the battle map well under)
#   comp   red text pixels in the left panel's lower half (Available Components' Component
#          Description is red: over 3,000; the Herc Upgrade screen's parts list: a few specks)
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
elif kind == 'panel':
    print(sum(1 for p in im.crop((90, 680, 230, 800)).getdata() if min(p) > 200 or (p[1] > 120 and p[0] < 40 and p[2] < 40)))
elif kind == 'equal':
    print(sum(1 for p in im.crop((40, 930, 260, 1000)).getdata() if p[1] > 150 and p[0] < 120 and p[2] < 120))
elif kind == 'config':
    print(sum(1 for p in im.crop((300, 190, 770, 680)).getdata() if p[0] > 180 and p[1] > 180 and p[2] < 100))
elif kind == 'list':
    # Purchase New Herc's list: bands of green text rows; prints the count then each band's centre.
    box = im.crop((300, 130, 770, 690))
    w, h = box.size
    px = box.load()
    on = [sum(1 for x in range(w) if px[x, y][1] > 150 and px[x, y][0] < 150 and px[x, y][2] < 150) > 3 for y in range(h)]
    bands, start = [], None
    for y, v in enumerate(on + [False]):
        if v and start is None:
            start = y
        elif not v and start is not None:
            if y - start >= 6:
                bands.append(130 + (start + y) // 2)
            start = None
    print(len(bands), *bands)
elif kind == 'dark':
    print(sum(1 for p in im.crop((1300, 100, 1600, 600)).getdata() if sum(p) < 60))
elif kind == 'cell':
    # T12: the picture's green inside the 80 x 80 cell, clear of the ring.
    print(sum(1 for p in im.crop((637, 904, 767, 1039)).getdata() if p[1] > 120 and p[0] < 60 and p[2] < 60))
elif kind in ('white', 'green'):
    # T12 (c): the Shields panel's centre, counted in the battle palette's Cybrid whites (SIMGUI.PLX
    # 16 to 21) or its human greens (234 to 245); 'green' also prints the greens seen.
    whites = {(236, 237, 231), (217, 217, 203), (207, 205, 186), (192, 190, 171), (175, 174, 162), (160, 159, 145)}
    greens = {(2, 179, 2), (2, 169, 2), (2, 143, 2), (2, 116, 2), (2, 94, 2), (2, 79, 2), (2, 73, 2), (2, 62, 2), (2, 55, 2), (2, 45, 2), (2, 40, 2), (2, 30, 2)}
    box = [p for p in im.crop((90, 680, 230, 800)).getdata()]
    if kind == 'white':
        print(sum(1 for p in box if p in whites))
    else:
        seen = sorted({p for p in box if p in greens and p[1] >= 55})
        print(sum(1 for p in box if p in greens and p[1] >= 55), ' '.join('%d.%d.%d' % p for p in seen))
elif kind == 'comp':
    print(sum(1 for p in im.crop((300, 480, 770, 1000)).getdata() if p[0] > 180 and p[1] < 90 and p[2] < 90))
PY
}
# differ A B: the number of differing pixels between the Shields panel area of shots A and B.
differ() {
  python3 -I - "$(S "$1")" "$(S "$2")" <<'PY'
import sys
from PIL import Image, ImageChops
a, b = (Image.open(f).convert('RGB').crop((0, 590, 310, 900)) for f in sys.argv[1:3])
print(sum(1 for p in ImageChops.difference(a, b).getdata() if max(p) > 40))
PY
}
# barcmp A B [cell]: the number of differing pixels between shots A and B in the bottom bar right
#   of the 80 x 80 cell (T12: the arrow buttons and Defend), or with `cell` inside the cell.
barcmp() {
  python3 -I - "$(S "$1")" "$(S "$2")" "${3:-right}" <<'PY'
import sys
from PIL import Image, ImageChops
box = (609, 879, 796, 1047) if sys.argv[3] == 'cell' else (800, 879, 920, 1047)
a, b = (Image.open(f).convert('RGB').crop(box) for f in sys.argv[1:3])
print(sum(1 for p in ImageChops.difference(a, b).getdata() if max(p) > 40))
PY
}

# --- the game's error boxes ----------------------------------------------------------------------
# boxes: the number of "Problem!" boxes on screen now.
boxes() { xdotool search --onlyvisible --name '^Problem!$' 2>/dev/null | wc -l || true; }
# drain TAG: close every "Problem!" box with Enter, each counted only when its window is gone
#   (its File line is shot to TAG-f<n>); sets CLOSED and STUCK. Waits up to WAIT s for the first.
drain() {
  CLOSED=0; STUCK=0
  local id still first=${WAIT:-8}
  while [ $((CLOSED + STUCK)) -lt 12 ]; do
    wait_for "$first" bash -c "xdotool search --onlyvisible --name '^Problem!\$' >/dev/null" || break
    first=8
    id=$(xdotool search --onlyvisible --name '^Problem!$' | tail -1)
    eval "$(xdotool getwindowgeometry --shell "$id")"
    import -window root -crop "436x30+${X}+$((Y + 44))" +repage "$(S "$1-f$((CLOSED + STUCK))")" 2>/dev/null || true
    xdotool windowactivate --sync "$id" 2>/dev/null || true; pause 0.3; xdotool key Return; pause 1.5
    still=$(xdotool search --onlyvisible --name '^Problem!$' 2>/dev/null | grep -cx "$id" || true)
    if [ "$still" = 0 ]; then CLOSED=$((CLOSED + 1)); else STUCK=$((STUCK + 1)); break; fi
  done
}
# noboxes WHAT TAG: FAIL if any box came (closing them first), ok otherwise.
noboxes() {
  WAIT=2 drain "$2"
  if [ $((CLOSED + STUCK)) -eq 0 ]; then ok "$1: no error box"; else bad "$1: $CLOSED error box(es) closed, $STUCK would not close; $(S "$2-f0")"; fi
}

# --- moving about the game --------------------------------------------------------------------------
# hover BX BY: rest the mouse on game pixel (BX, BY) for 3 s.
hover() { focus_game; xdotool mousemove $((CX + DX + (2 * $1 + 1) * DW / 1280)) $((CY + DY + (2 * $2 + 1) * DH / 960)); pause 3; }
# gload SAVE: Game > Load Game of SAVE (in the game folder), confirmed by the loaded box, which is
#   then dismissed. Returns 1 when the box does not come.
gload() {
  geom "load-$1-pre"
  menu 47
  wait_for 15 has "Open" || { shot "load-$1-noopen"; return 1; }
  keys "Open"; xdotool key End shift+Home Delete; xdotool type --delay 40 "C:\\Games\\CyberStorm\\game\\$1"; pause 0.5; xdotool key Return; pause 10
  shot "load-$1"; local n; n=$(loaded "load-$1")
  # 6 s, not 3: on 1.10 the Herc Base sometimes ignored the next click for a few seconds after the
  # loaded box closed (2026-12-08, two lanes only: Herc Bay and Launch Mission clicks lost).
  focus_game; xdotool key Return; pause 6
  [ "$n" -ge 20000 ] && alive
}
# fresh_load SAVE: restart the game and load SAVE from the main menu.
fresh_load() { stop; start_game; running && gload "$1"; }
# Herc Base and Herc Bay menu items, in game pixels.
herc_bay() { clickb 60 341; pause 5; }
manage() { clickb 70 402; pause 6; }
to_base_from_bay() { clickb 101 422; pause 6; }
ROW1="58 46"; ROW2="58 64"            # Manage Hercs: Fast Shadow, Seiki SunFire
CANCEL="295 461"; DONE_UP="295 439"   # Herc Upgrade screen buttons; Manage Hercs' Done is at CANCEL's place
# battle (screen pixels): Units > first unit / second unit, Shields, Move, the hexagon's left side,
#   Equalize, End Turn.
unit() { menuitem 160 "$1"; pause 3; }
SHIELDS="230 414"; FIRE="80 414"; MOVE="80 366"; HEX_LEFT="30 740"; EQUALIZE="150 966"; END_TURN="1225 1035"

echo "== 0. set-up ($SOURCE)"
lane_preflight
lane_install
GEXE=$(find "$G/game" -maxdepth 1 -iname 'cstorm.exe' | head -1)
[ -n "$GEXE" ] || { bad "no CSTORM.exe in the game folder"; lane_finish cybrid-test; }
cp "$GEXE" "$work/real.exe"; EXE_PIN=$(sha "$GEXE")
note "the installed CSTORM.exe is $EXE_PIN"
TABLE=$CRATE/patches/$(case $SOURCE in update) echo cstorm-1.10a-en.toml ;; gog) echo cstorm-gog-1.1-en.toml ;; *) echo cstorm-1.00a-en.toml ;; esac)

echo "== 1. a career saved at the Herc Base, and the edited copies"
start_game; running || { bad "the game did not start"; lane_finish cybrid-test; }
to_base base
menu 30
if wait_for 15 has "Save As"; then
  keys "Save As"; xdotool key End shift+Home Delete; xdotool type --delay 40 'C:\Games\CyberStorm\game\BASE.CBS'; pause 0.5; xdotool key Return; pause 6
fi
BASE=$(find "$G/game" -maxdepth 1 -iname BASE.CBS | head -1)
[ -n "$BASE" ] && [ -s "$BASE" ] && ok "BASE.CBS saved at the Herc Base ($(stat -c %s "$BASE") bytes)" || { bad "no BASE.CBS after Save; $(S base-base)"; lane_finish cybrid-test; }
$SAVE_TOOL show "$BASE" | grep -q $'^Fast Shadow\t.*chassis 1$' && $SAVE_TOOL show "$BASE" | grep -q $'^Seiki SunFire\t.*chassis 2$' \
  && ok "the save holds Fast Shadow (Shadow) and Seiki SunFire (Remora)" || { bad "the save's Hercs are not the new career's two"; lane_finish cybrid-test; }
for c in 9 10 11 12 13 14 15 16 17; do $SAVE_TOOL set "$BASE" "$G/game/V$c.CBS" "Fast Shadow=$c" >/dev/null; done
$SAVE_TOOL set "$BASE" "$G/game/ALL.CBS" "Fast Shadow=10" "Seiki SunFire=14" >/dev/null
[ "$($SAVE_TOOL show "$G/game/V13.CBS" | grep -c 'chassis 13$')" = 1 ] && ok "edited saves written (V9 to V17, ALL)" || bad "the edited saves are not as asked"
stop

if want t1; then
  echo "== T1 (negative control): Y2a undone, the upgrade screen for a Specter must box"
  python3 -I - "$TABLE" "$work/no-y2a.exe" "$work/real.exe" <<'PY' || bad "T1: could not undo Y2a in a copy of CSTORM.exe"
import struct, sys, tomllib
table, out, src = sys.argv[1:4]
p = next(p for p in tomllib.load(open(table, 'rb'))['patch'] if p['id'] == 'Y2a')
orig, new = bytes.fromhex(p['original']), bytes.fromhex(p['new'])
d = bytearray(open(src, 'rb').read())
pe = struct.unpack_from('<I', d, 0x3c)[0]
n, opt = struct.unpack_from('<H', d, pe + 6)[0], struct.unpack_from('<H', d, pe + 20)[0]
for i in range(n):
    _, vs, rva, rs, raw = struct.unpack_from('<8sIIII', d, pe + 24 + opt + 40 * i)
    if rva <= p['va'] - 0x400000 < rva + max(vs, rs):
        off = p['va'] - 0x400000 - rva + raw
        break
assert d[off:off + len(new)] == new, 'the installed exe does not carry Y2a'
d[off:off + len(orig)] = orig
open(out, 'wb').write(d)
PY
  cp "$work/no-y2a.exe" "$GEXE"
  if fresh_load V10.CBS; then
    herc_bay; manage; geom t1-mh
    clickb $ROW1; WAIT=15 drain t1
    [ "$CLOSED" -ge 1 ] && ok "T1: with Y2a undone the upgrade screen brought $CLOSED error box(es), as the unpatched game does; $(S t1-f0)" \
      || bad "T1: with Y2a undone no error box came, so the route does not reach the fixed code; $(S t1-mh)"
  else
    bad "T1: V10.CBS did not load; $(S load-V10.CBS)"
  fi
  stop; cp "$work/real.exe" "$GEXE"
  [ "$(sha "$GEXE")" = "$EXE_PIN" ] && ok "the installed CSTORM.exe is back" || bad "CSTORM.exe is not the installed one after T1"
fi

if want t2; then
  echo "== T2: Manage Hercs and the Herc Upgrade screen with each Cybrid"
  stop; start_game
  for c in 9 10 11 12 13 14 15 16 17; do
    if ! gload "V$c.CBS"; then bad "T2 $c: V$c.CBS did not load; $(S "load-V$c.CBS")"; break; fi
    herc_bay; manage; geom "t2-$c-mh"
    rows=$(probe rows "t2-$c-mh")
    # A click can be lost while the host is busy (seen 2026-12-03 on the 1.10 and GOG runs, three
    # lanes side by side: the shot still showed the Herc Base): one more try, still from the base.
    if [ "$rows" -ge 5000 ]; then
      note "T2 $c: Manage Hercs not open at the first try; trying again"
      herc_bay; manage; geom "t2-$c-mh"; rows=$(probe rows "t2-$c-mh")
    fi
    [ "$rows" -lt 5000 ] || { bad "T2 $c: Manage Hercs did not open; $(S "t2-$c-mh")"; break; }
    noboxes "T2 $c: Manage Hercs opens with the Cybrid highlighted" "t2-$c-open"
    hover $ROW1; shot "t2-$c-hover"
    noboxes "T2 $c: hover" "t2-$c-hov"
    [ "$(probe wire "t2-$c-hover")" -lt 10000 ] && ok "T2 $c: no list picture" || bad "T2 $c: a list picture was drawn; $(S "t2-$c-hover")"
    clickb $ROW1; pause 6; shot "t2-$c-up"
    noboxes "T2 $c: click (the Herc Upgrade screen)" "t2-$c-clk"
    up=$(probe rows "t2-$c-up"); wire=$(probe wire "t2-$c-up")
    [ "$up" -gt 15000 ] && [ "$wire" -lt 10000 ] && ok "T2 $c: the Herc Upgrade screen opened with no wireframe" \
      || bad "T2 $c: upgrade screen rows $up (over 15000 expected), wireframe $wire (under 10000 expected); $(S "t2-$c-up")"
    clickb $CANCEL; pause 4; shot "t2-$c-cancel"
    noboxes "T2 $c: Cancel" "t2-$c-can"
    [ "$(probe rows "t2-$c-cancel")" -lt 5000 ] && ok "T2 $c: Cancel returned to Manage Hercs" || bad "T2 $c: Cancel did not return; $(S "t2-$c-cancel")"
    clickb $ROW1; pause 6; clickb $DONE_UP; pause 4; shot "t2-$c-done"
    noboxes "T2 $c: reopen and Done" "t2-$c-don"
    [ "$(probe rows "t2-$c-done")" -lt 5000 ] && ok "T2 $c: Done returned to Manage Hercs" || bad "T2 $c: Done did not return; $(S "t2-$c-done")"
    alive || { bad "T2 $c: the game ended; $(S "t2-$c-done")"; break; }
    clickb $CANCEL; pause 4; to_base_from_bay
  done
  # A human Herc still shows its pictures (the last save loaded holds the Remora).
  if alive; then
    herc_bay; manage; hover $ROW2; shot t2-human-hover
    w=$(probe wire t2-human-hover)
    [ "$w" -gt 50000 ] && ok "T2 human: Seiki SunFire's list picture is drawn ($w px)" || bad "T2 human: no list picture for the Remora ($w px); $(S t2-human-hover)"
    clickb $ROW2; pause 8; shot t2-human-up
    w=$(probe wire t2-human-up); up=$(probe rows t2-human-up)
    [ "$w" -gt 20000 ] && [ "$up" -gt 15000 ] && ok "T2 human: its upgrade screen shows the turning wireframe ($w px)" || bad "T2 human: upgrade rows $up, wireframe $w; $(S t2-human-up)"
    clickb $CANCEL; pause 4
    noboxes "T2 human" t2-human
  fi
  stop
fi

if want t7; then
  echo "== T7: battle set-up and the Shields panel"
  # shields TAG UNIT_ITEM WHAT: open the Shields panel for the unit at Units menu item UNIT_ITEM.
  shields() {
    unit "$2"; click $SHIELDS; pause 4; shot "$1-a"
    noboxes "T7 $3: Shields panel" "$1-sh"
    local w e; w=$(probe panel "$1-a"); e=$(probe equal "$1-a")
    [ "$e" -gt 1000 ] && [ "$w" -gt 1000 ] && ok "T7 $3: the Shields panel opened with the unit's picture ($w px)" \
      || bad "T7 $3: Shields panel $e px (over 1000 expected), picture $w px (over 1000 expected); $(S "$1-a")"
    click $HEX_LEFT; pause 1.5; click $HEX_LEFT; pause 2; shot "$1-b"
    click $EQUALIZE; pause 2; shot "$1-c"
    local ab ac; ab=$(differ "$1-a" "$1-b"); ac=$(differ "$1-a" "$1-c")
    [ "$ab" -gt 200 ] && [ "$ac" -lt "$ab" ] && ok "T7 $3: the values moved ($ab px) and Equalize put them back ($ac px left)" \
      || bad "T7 $3: values moved $ab px, after Equalize $ac px; $(S "$1-a") $(S "$1-b") $(S "$1-c")"
    noboxes "T7 $3: hexagon and Equalize" "$1-eq"
  }
  for s in V9 V10 V13 V14 V16 V17 ALL; do
    if ! fresh_load "$s.CBS"; then bad "T7 $s: $s.CBS did not load; $(S "load-$s.CBS")"; continue; fi
    geom "t7-$s-base"; clickb 85 402; pause 20
    WAIT=10 drain "t7-$s-launch"
    [ $((CLOSED + STUCK)) -eq 0 ] && ok "T7 $s: Launch Mission brought no error box" || bad "T7 $s: $CLOSED box(es) at launch, $STUCK stuck; $(S "t7-$s-launch-f0")"
    shot "t7-$s-turn1"
    [ "$(probe dark "t7-$s-turn1")" -gt 140000 ] && alive && ok "T7 $s: the turn 1 screen came" || { bad "T7 $s: no turn 1 screen; $(S "t7-$s-turn1")"; continue; }
    focus_game; xdotool key Return; pause 8; shot "t7-$s-map"
    [ "$(probe dark "t7-$s-map")" -lt 100000 ] && ok "T7 $s: the battle map is up" || bad "T7 $s: the battle map did not come; $(S "t7-$s-map")"
    case $s in
      V10) shields t7-v10-cy 30 "Specter beside a Remora, the Specter"; shields t7-v10-hu 47 "Specter beside a Remora, the Remora"; click $MOVE; pause 2 ;;
      ALL)
        shields t7-all-1 30 "all-Cybrid, the Specter"; shields t7-all-2 47 "all-Cybrid, the Genocite"; click $MOVE; pause 2
        click $END_TURN
        t2=0
        for _ in $(seq 40); do
          pause 3
          [ "$(boxes)" -gt 0 ] && break
          shot t7-all-wait; [ "$(probe dark t7-all-wait)" -gt 140000 ] && { t2=1; break; }
          alive || break
        done
        noboxes "T7 all-Cybrid: End Turn and the enemy turn" t7-all-end
        [ $t2 = 1 ] && alive && ok "T7 all-Cybrid: turn 1 ended and the next turn's screen came (not a lost mission)" \
          || bad "T7 all-Cybrid: no next turn screen within two minutes; $(S t7-all-wait)" ;;
    esac
    noboxes "T7 $s: end of the check" "t7-$s-last"
    alive || bad "T7 $s: the game ended; $(S "t7-$s-map")"
  done
  stop
fi

if want t12; then
  echo "== T12: the fitted Cybrid pictures in battle's bottom bar"
  CY1=$(find "$G/game" -maxdepth 1 -iname cybdata1.rbx | head -1)
  read -r PIN1 FIT1 < <(python3 -I -c 'import sys, tomllib; e = next(e for e in tomllib.load(open(sys.argv[1], "rb"))["edition"] if e["id"] == sys.argv[2]); print(e["cybdata1_sha256"], e["cybdata1_fitted_sha256"])' "$CRATE/patches/editions.toml" "$EDITION")
  [ "$(sha "$CY1")" = "$FIT1" ] && ok "T12: the game folder's CYBDATA1.RBX is the pinned fitted archive (${FIT1:0:12}...)" || bad "T12: CYBDATA1.RBX is $(sha "$CY1"), expected $FIT1"
  # bar_fight TAG SAVE: launch SAVE's Training mission and shoot Remora, Cybrid, Remora, Cybrid as
  #   TAG-h0, TAG-c1, TAG-h1, TAG-c2. Returns 1 when the battle map does not come.
  bar_fight() {
    fresh_load "$2.CBS" || { bad "T12 $1: $2.CBS did not load; $(S "load-$2.CBS")"; return 1; }
    geom "$1-base"; clickb 85 402; pause 20
    WAIT=10 drain "$1-launch"
    [ $((CLOSED + STUCK)) -eq 0 ] || bad "T12 $1: $CLOSED box(es) at launch; $(S "$1-launch-f0")"
    shot "$1-turn1"
    # A click can be lost while the host is busy (seen 2026-12-08, nine lanes at once: the shot
    # still showed the Herc Base): Launch Mission once more, as T2 retries Manage Hercs.
    if [ "$(probe dark "$1-turn1")" -le 140000 ] && alive; then
      note "T12 $1: no turn 1 screen at the first click; launching again"
      geom "$1-base2"; clickb 85 402; pause 20; WAIT=10 drain "$1-launch2"; shot "$1-turn1"
    fi
    [ "$(probe dark "$1-turn1")" -gt 140000 ] && alive || { bad "T12 $1: no turn 1 screen; $(S "$1-turn1")"; return 1; }
    focus_game; xdotool key Return; pause 8
    unit 47; shot "$1-h0"; unit 30; shot "$1-c1"; unit 47; shot "$1-h1"; unit 30; shot "$1-c2"
    noboxes "T12 $1: selecting the units" "$1-sel"
    alive || { bad "T12 $1: the game ended; $(S "$1-c2")"; return 1; }
  }
  HUMAN_GREENS=""
  for k in "V13 Arachnus" "V17 Nihilus" "V9 Verminius" "V10 Specter"; do
    s=${k%% *}; name=${k#* }; t="t12-$s"
    bar_fight "$t" "$s" || continue
    d=$(barcmp "$t-h0" "$t-c1"); c=$(probe cell "$t-c1"); h=$(probe cell "$t-h0")
    [ "$d" -le 20 ] && [ "$c" -gt 400 ] && ok "T12 (a) $name: nothing drawn right of the cell ($d px differ from the Remora's shot), the cell holds its picture ($c px; the Remora's $h)" \
      || bad "T12 (a) $name: $d px differ right of the cell (20 at most), $c picture px in the cell (over 400 expected); $(S "$t-c1")"
    d1=$(barcmp "$t-h0" "$t-h1"); d2=$(barcmp "$t-h0" "$t-c2")
    [ "$d1" -le 20 ] && [ "$d2" -le 20 ] && ok "T12 (b) $name: the bar right of the cell stays clean (Remora again $d1 px, $name again $d2 px)" \
      || bad "T12 (b) $name: right of the cell $d1 px (Remora again), $d2 px ($name again); $(S "$t-h1") $(S "$t-c2")"
    unit 30; click $SHIELDS; pause 4; shot "$t-shields"
    noboxes "T12 (c) $name: Shields panel" "$t-sh"
    e=$(probe equal "$t-shields")
    [ "$e" -gt 1000 ] && ok "T12 (c) $name: the Shields panel opened; $(S "$t-shields")" || bad "T12 (c) $name: no Shields panel ($e px); $(S "$t-shields")"
    if [ "$s" = V13 ]; then
      click $MOVE; pause 2; unit 47; click $SHIELDS; pause 4; shot t12-human-shields
      HUMAN_GREENS=$(probe green t12-human-shields); HUMAN_GREENS=${HUMAN_GREENS#* }
      note "T12 (c): the Remora's Shields picture shows the greens $HUMAN_GREENS; $(S t12-human-shields)"
      unit 30; click $SHIELDS; pause 4
    fi
    w=$(probe white "$t-shields"); read -r gn gs < <(probe green "$t-shields")
    extra=""; for g in $gs; do [[ " $HUMAN_GREENS " == *" $g "* ]] || extra="$extra $g"; done
    [ "$w" = 0 ] && [ "$gn" -gt 1000 ] && [ -z "$extra" ] && ok "T12 (c) $name: its Shields picture is green like the Remora's ($gn px in its greens, none white)" \
      || bad "T12 (c) $name: white $w px (0 expected), green $gn px (over 1000 expected), greens the Remora does not show:${extra:- none}; $(S "$t-shields")"
    click $MOVE; pause 2
  done
  stop
  # (e) the negative control: the pristine archive, as 0.3.0 installs it.
  # The update layer's archive when Sierra's update is applied, else the disc's or GOG's (the
  #   layer folder is absent then, so find's failure must not stop the script under pipefail).
  LAYER1=$(find "$G/pristine/update-1.10" -maxdepth 1 -iname cybdata1.rbx 2>/dev/null | head -1 || true)
  [ -n "$LAYER1" ] || LAYER1=$(find "$G/pristine/CSTORM" -maxdepth 1 -iname cybdata1.rbx | head -1)
  cp "$CY1" "$work/fitted1.rbx"; cp "$LAYER1" "$CY1"
  if [ "$(sha "$CY1")" = "$PIN1" ] && [ "$(sha "$GEXE")" = "$EXE_PIN" ]; then
    for s in ${T12_BEFORE:-}; do
      # Pictures of the other kinds with the unfitted archive, for a person to compare (no check).
      bar_fight "t12-e-$s" "$s" && note "T12 before: $s with the unfitted archive, $(barcmp "t12-e-$s-h0" "t12-e-$s-c1") px differ right of the cell; $(S "t12-e-$s-c1")"
    done
    if bar_fight t12-e V13; then
      d=$(barcmp t12-e-h0 t12-e-c1)
      [ "$d" -gt 200 ] && ok "T12 (e) control: with the unfitted pictures the Arachnus runs past the cell ($d px differ), as on 0.3.0; $(S t12-e-c1)" \
        || bad "T12 (e) control: with the unfitted pictures only $d px differ right of the cell, so the probe cannot see the defect; $(S t12-e-c1)"
      unit 30; click $SHIELDS; pause 4; shot t12-e-shields; w=$(probe white t12-e-shields)
      [ "$w" -gt 1000 ] && ok "T12 (e) control: with the unfitted pictures the Arachnus's Shields picture is white ($w px), so (c)'s probe can fail; $(S t12-e-shields)" \
        || bad "T12 (e) control: with the unfitted pictures only $w white px in the Shields panel; $(S t12-e-shields)"
      hc=$(barcmp t12-V13-h0 t12-e-h0 cell)
      [ "$hc" -le 20 ] && ok "T12: the Remora's cell is the same as with the unfitted archive ($hc px differ)" || bad "T12: the Remora's cell differs from the unfitted archive's by $hc px; $(S t12-V13-h0) $(S t12-e-h0)"
    fi
  else
    bad "T12 (e) control: the swapped CYBDATA1.RBX is $(sha "$CY1") (expected $PIN1) or CSTORM.exe changed"
  fi
  stop; cp "$work/fitted1.rbx" "$CY1"
  [ "$(sha "$CY1")" = "$FIT1" ] && ok "T12: the fitted CYBDATA1.RBX is back" || bad "T12: CYBDATA1.RBX is not the fitted one after the control"
fi

# --- the shop (T3, T4) ---------------------------------------------------------------------------
# purchase: Herc Base > Herc Bay > Purchase New Herc. done_purchase: Done, back to the Herc Base.
purchase() { herc_bay; clickb 75 382; pause 6; xdotool mousemove 0 0; pause 1; }
done_purchase() { clickb $DONE_UP; pause 4; to_base_from_bay; }
# shop_rows SAVE TAG: load SAVE, open Purchase New Herc, shoot TAG; sets ROWS (the row count) and
#   BANDS (the rows' screen y); leaves the Purchase screen open. Returns 1 when the load fails.
shop_rows() {
  gload "$1" || { bad "$2: $1 did not load; $(S "load-$1")"; return 1; }
  purchase; shot "$2"
  local r; r=$(probe list "$2"); ROWS=${r%% *}; BANDS=${r#* }; [ "$ROWS" = 0 ] && BANDS=""
  noboxes "$2: Purchase New Herc opens" "$2-open"
  alive || { bad "$2: the game ended"; return 1; }
}
# ITEMS ID: the items of enemy design ID (hex) in this edition, from the pristine copy's tables.
ENEMY=$(python3 -I -c 'import sys, tomllib; print("%x" % tomllib.load(open(sys.argv[1], "rb"))["cybrid"]["enemy_table"])' "$TABLE")
SLOTS=$([ "$SOURCE" = disc ] && echo 48d6f0 || echo 493d94)
ITEMS() { $SAVE_TOOL parts "$work/real.exe" "$ENEMY" "$SLOTS" "$1"; }
plus() { local o=""; for i in "$@"; do o="$o +$i"; done; echo "$o"; }
seq_plus() { plus $(seq "$1" "$2"); }

if want t3 || want t4; then
  echo "== the shop saves"
  SPEC=$(ITEMS 353); D4=$(for d in 383 365 36b 37d; do ITEMS $d; done | tr '\n' ' ')
  [ -n "$SPEC" ] && [ -n "$D4" ] && ok "design parts read from the game: Specter v1 $SPEC" || bad "could not read the design parts"
  ed() { local out=$1; shift; $SAVE_TOOL avail "$BASE" "$G/game/$out" credits=1000000 "$@" >/dev/null; }
  ed A4.CBS $(plus $SPEC) +2
  ed B4.CBS $(plus $SPEC)
  ed C4.CBS $(plus $SPEC) +2 -553
  ed C40.CBS $(plus $SPEC) -553
  ed D4.CBS $(plus $D4) +1 +5 +6 +9
  ed D40.CBS $(plus $D4)
  ed T3.CBS $(plus $SPEC $D4) $(seq_plus 1 9) $(seq_plus 160 168) $(seq_plus 426 433)
  ed T30.CBS $(plus $SPEC $D4) $(seq_plus 160 168) $(seq_plus 426 433)
  $SAVE_TOOL bits "$G/game/A4.CBS" | grep -q '^credits 1000000$' && [[ " $($SAVE_TOOL bits "$G/game/A4.CBS" | sed -n 2p) " == *" 2 "*" 161 "*" 553 "* ]] \
    && [[ " $($SAVE_TOOL bits "$G/game/C4.CBS" | sed -n 2p) " != *" 553 "* ]] && ok "shop saves written (A4, B4, C4, C40, D4, D40, T3, T30) and read back" || bad "the shop saves are not as asked"
fi

if want t3; then
  echo "== T3: the shop with cybrids_for_sale off"
  grep -q '^cybrids_for_sale = false$' "$TOML" && ok "launcher.toml: cybrids_for_sale = false (the default)" || bad "launcher.toml does not say cybrids_for_sale = false"
  stop; start_game
  if shop_rows T3.CBS t3-all; then
    n1=$ROWS; done_purchase
    if shop_rows T30.CBS t3-none; then
      [ "$n1" -ge 1 ] && [ "$n1" = "$ROWS" ] && ok "T3: every defeat bit set lists the same $n1 rows as none (no Cybrid design); $(S t3-all)" \
        || bad "T3: $n1 rows with the defeat bits, $ROWS without; $(S t3-all) $(S t3-none)"
      T3_ROWS=$n1; done_purchase
    fi
  fi
  stop
fi

if want t4; then
  echo "== the shop turned on: launcher.toml, then Settings > Save rebuilds the game"
  stop
  python3 -I - "$TOML" <<'PY'
import re, sys
p = sys.argv[1]; t = open(p).read()
t = re.sub(r'(?m)^cybrids_for_sale = .*$', 'cybrids_for_sale = true', t) if 'cybrids_for_sale' in t else t + 'cybrids_for_sale = true\n'
open(p, 'w').write(t)
PY
  logs() { cat "$DATA"/logs/*.log 2>/dev/null; }
  before=$(logs | wc -l)
  restart
  keys "$WELCOME" alt+s
  wait_for 20 has "Game settings" || bad "no Settings window"
  keys "Game settings" alt+s
  wait_for 120 bash -c "! xdotool search --name '^Game settings\$' >/dev/null 2>&1" && ok "Settings > Save closed" || bad "Settings is still open after Save"
  logs | tail -n +"$((before + 1))" | grep -q 'settings saved and the game folder rebuilt' && ok "the log says the game folder was rebuilt" || bad "no rebuilt line in the log"
  grep -q '^cybrids_for_sale = true$' "$TOML" && ok "launcher.toml keeps cybrids_for_sale = true after Save" || bad "launcher.toml lost cybrids_for_sale"
  stop
  SHOP_PIN_100="c52ad5d3d3777efa1518225e6c498d01fa449634aa7305971815d5501db1ad37"
  got=$(sha "$GEXE")
  # The 1.10 and GOG shop-on pins (tests/install_pure.rs), first checked on the lane.
  # GOG's shop-on and refit pins are the build carrying the offline help, with G3 (added
  # 2026-12-08; without it 0486af8e... and 2fd7d798...; tests/install_pure.rs pins both).
  case $SOURCE in update) SHOP_PIN=d433cca50a323503060a670886344b9a371e792254f766105eee117f48cbf0ce ;;
    gog) SHOP_PIN=aec9479e74c8622dec7464cd312c5045d4fa0b2e16bb58075d7526e6b6e9516a ;; *) SHOP_PIN=$SHOP_PIN_100 ;; esac
  [ "$got" = "$SHOP_PIN" ] && ok "the rebuilt CSTORM.exe is the pinned shop-on build (${SHOP_PIN:0:12}...)" || bad "the rebuilt CSTORM.exe is $got, expected $SHOP_PIN"
  cp "$GEXE" "$work/shop.exe"

  echo "== T4: the shop with cybrids_for_sale on"
  start_game
  # (a) and (b)
  if shop_rows B4.CBS t4-b; then nb=$ROWS; done_purchase; fi
  if shop_rows A4.CBS t4-a; then
    na=$ROWS
    [ -n "${nb:-}" ] && [ "$na" = $((nb + 1)) ] && ok "T4a: the Specter's defeat bit adds one row ($nb -> $na); T4b: without it, not listed" \
      || bad "T4a/b: $na rows with the defeat bit, ${nb:-?} without (one more expected); $(S t4-a) $(S t4-b)"
    y=$(echo "$BANDS" | awk '{print $NF}')
    xdotool mousemove 420 "$y"; pause 3; shot t4-a-hover
    noboxes "T4a: hover the Specter row" t4-a-hov
    click 420 "$y"; pause 6; shot t4-a-config
    noboxes "T4a: click the Specter row" t4-a-clk
    [ "$(probe config t4-a-config)" -gt 5000 ] && ok "T4a: its Herc Configuration page opened; $(S t4-a-config)" || bad "T4a: no configuration page; $(S t4-a-config)"
    clickb $CANCEL; pause 4; shot t4-a-cancel
    noboxes "T4a: Cancel on the configuration page" t4-a-can
    [ "$(probe list t4-a-cancel | cut -d' ' -f1)" = "$na" ] && ok "T4a: Cancel returned to the list" || bad "T4a: Cancel did not return to the list; $(S t4-a-cancel)"
    click 420 "$y"; pause 6; clickb $DONE_UP; pause 6; shot t4-a-bought
    noboxes "T4a: Purchase" t4-a-buy
    done_purchase
    menu 30
    if wait_for 15 has "Save As"; then
      keys "Save As"; xdotool key End shift+Home Delete; xdotool type --delay 40 'C:\Games\CyberStorm\game\S4A.CBS'; pause 0.5; xdotool key Return; pause 6
    fi
    S4A=$(find "$G/game" -maxdepth 1 -iname S4A.CBS | head -1)
    if [ -n "$S4A" ]; then
      herc=$($SAVE_TOOL show "$S4A" | awk -F'\t' '$4 == "chassis 10" {print $1}' | head -1)
      cr=$($SAVE_TOOL bits "$S4A" | sed -n 's/^credits //p')
      [ -n "$herc" ] && ok "T4a: the save holds the bought Herc \"$herc\" (chassis 10)" || bad "T4a: no chassis-10 Herc in the save; $(S t4-a-bought)"
      [ "$SOURCE" != disc ] || { [ "$cr" = 967400 ] && ok "T4a: credits 1,000,000 -> 967,400 (the game's price, 32,600)" || bad "T4a: credits $cr after the purchase"; }
      [ "$SOURCE" = disc ] || note "T4a: credits after the purchase $cr"
      gload S4A.CBS && ok "T4a: S4A.CBS loads" || bad "T4a: S4A.CBS did not load; $(S load-S4A.CBS)"
      noboxes "T4a: load" t4-a-load
    else
      bad "T4a: no S4A.CBS after Save"
    fi
  fi
  # (c)
  if shop_rows C40.CBS t4-c0; then nc0=$ROWS; done_purchase; fi
  if shop_rows C4.CBS t4-c; then
    [ -n "${nc0:-}" ] && [ "$ROWS" = "$nc0" ] && ok "T4c: with part 553 clear the Specter is not listed ($ROWS rows, as without the defeat bit)" || bad "T4c: $ROWS rows, ${nc0:-?} without the defeat bit; $(S t4-c)"
    done_purchase
  fi
  # T3's save, now with the shop on: more rows than with it off.
  if [ -n "${T3_ROWS:-}" ] && shop_rows T3.CBS t4-t3; then
    [ "$ROWS" -gt "$T3_ROWS" ] && ok "T3 control: the same save lists $ROWS rows with the shop on ($T3_ROWS off)" || bad "T3 control: $ROWS rows on, $T3_ROWS off; $(S t4-t3)"
    done_purchase
  fi
  # (d)
  if shop_rows D40.CBS t4-d0; then nd0=$ROWS; done_purchase; fi
  if shop_rows D4.CBS t4-d; then
    nd=$ROWS
    [ -n "${nd0:-}" ] && [ "$nd" -ge $((nd0 + 4)) ] && ok "T4d: the four kinds' defeat bits add $((nd - nd0)) rows ($nd0 -> $nd)" || bad "T4d: $nd rows, ${nd0:-?} without the defeat bits; $(S t4-d)"
    k=0
    for y in $BANDS; do
      k=$((k + 1))
      xdotool mousemove 420 "$y"; pause 2
      noboxes "T4d row $k: hover" "t4-d-$k-hov"
      click 420 "$y"; pause 5; shot "t4-d-$k-config"
      noboxes "T4d row $k: click" "t4-d-$k-clk"
      [ "$(probe config "t4-d-$k-config")" -gt 5000 ] && ok "T4d row $k: its Herc Configuration page opened" || bad "T4d row $k: no configuration page; $(S "t4-d-$k-config")"
      clickb $CANCEL; pause 4
      noboxes "T4d row $k: Cancel" "t4-d-$k-can"
      alive || { bad "T4d row $k: the game ended"; break; }
    done
    done_purchase
  fi
  stop
fi

# --- the parts lock (T5, T6) -----------------------------------------------------------------------
# The Herc Upgrade screen's 23 part rows, screen y (x 440), read 2026-12-03 at 1920 x
#   1080; row 7 is the battery (slot 6). Its Repair and Sell buttons, and Available Components'
#   first lines and Purchase button, in screen pixels.
UP_ROWS="156 190 224 258 292 326 400 434 468 502 536 610 644 678 712 748 782 816 850 884 920 954 988"
BATTERY_ROW=7; EMPTY_ROW=16
REPAIR="916 896"; SELL="916 944"; PURCHASE="916 990"
# Their sub-menus: Repair's Repair Herc; Sell's Sell Herc; either's Cancel (read 2026-12-03).
REPAIR_HERC="936 942"; SELL_HERC="936 990"; SUB_CANCEL="936 1038"
LIST_LINE() { echo "440 $((176 + 34 * ($1 - 1)))"; }
# rowy N: the screen y of part row N.
rowy() { echo "$UP_ROWS" | cut -d' ' -f"$1"; }
# herc_parts SAVE NAME: the (slot, value) bytes of the named Herc's 23 part records, as hex.
herc_parts() {
  python3 -I - "$1" "$2" <<'PY'
import sys
d = open(sys.argv[1], 'rb').read(); n = sys.argv[2].encode()
i = d.find(n + b'\0')
print('none' if i < 0 else ''.join(d[i + 17 + 8 * k:i + 19 + 8 * k].hex() for k in range(23)))
PY
}
credits() { $SAVE_TOOL bits "$1" | sed -n 's/^credits //p'; }
# gsave NAME: Game > Save Game as NAME in the game folder; prints the file's path (empty if none).
gsave() {
  menu 30
  if wait_for 15 has "Save As"; then
    keys "Save As"; xdotool key End shift+Home Delete; xdotool type --delay 40 "C:\\Games\\CyberStorm\\game\\$1"; pause 0.5; xdotool key Return; pause 6
  fi
  find "$G/game" -maxdepth 1 -iname "$1" | head -1
}
# upgrade_of ROW TAG [retry]: from the Herc Base, Herc Bay > Manage Hercs > the Herc at ROW: the
#   Herc Upgrade screen, confirmed by its parts list (shot TAG). Returns 1 when it did not open.
#   With "retry", a Manage Hercs that did not open is tried once more from the base, as T2 does: a
#   click can be lost while the host is busy (T6 on 1.10, 2026-12-04: the Herc Base still showed).
upgrade_of() {
  herc_bay; manage; geom "$2-mh"
  if [ "${3:-}" = retry ] && [ "$(probe rows "$2-mh")" -ge 5000 ]; then
    note "$2: Manage Hercs not open at the first try; trying again"
    herc_bay; manage; geom "$2-mh"
  fi
  clickb $1; pause 6; shot "$2"
  [ "$(probe rows "$2")" -gt 15000 ] && [ "$(probe comp "$2")" -lt 1000 ]
}

if want t5; then
  echo "== T5: the parts lock (refit off)"
  grep -q '^cybrid_refit = false$' "$TOML" && ok "launcher.toml: cybrid_refit = false" || bad "launcher.toml does not say cybrid_refit = false"
  $SAVE_TOOL avail "$G/game/V10.CBS" "$G/game/L5.CBS" credits=1000000 >/dev/null
  P0=$(herc_parts "$G/game/L5.CBS" "Fast Shadow"); C0=$(credits "$G/game/L5.CBS")
  [ "$P0" != none ] && [ "$C0" = 1000000 ] && ok "L5.CBS: the Specter and 1,000,000 credits" || bad "L5.CBS is not as asked"
  stop; start_game
  if gload L5.CBS && upgrade_of "$ROW1" t5-up; then
    ok "T5: the Specter's Herc Upgrade screen is open; $(S t5-up)"
    opened=0
    for i in $(seq 23); do
      click 440 "$(rowy "$i")"; pause 2.5; shot "t5-r$i"
      c=$(probe comp "t5-r$i"); r=$(probe rows "t5-r$i")
      if [ "$c" -gt 3000 ] || [ "$r" -lt 15000 ]; then opened=$((opened + 1)); bad "T5 row $i: the screen changed (red $c, rows $r); $(S "t5-r$i")"; clickb $CANCEL; pause 3; fi
      noboxes "T5 row $i: click" "t5-r$i-box"
    done
    [ $opened = 0 ] && ok "T5: none of the 23 rows opened Available Components; the parts list stayed"
    alive || bad "T5: the game ended after the row clicks"
    click $REPAIR; pause 3; shot t5-repair
    noboxes "T5: Repair" t5-rep
    click $REPAIR_HERC; pause 3; shot t5-repair-herc
    noboxes "T5: Repair Herc" t5-reph
    [ "$(probe rows t5-repair-herc)" -gt 15000 ] && ok "T5: Repair, then Repair Herc, back on the parts list; $(S t5-repair)" || bad "T5: not back on the parts list after Repair Herc; $(S t5-repair) $(S t5-repair-herc)"
    click $SELL; pause 3; shot t5-sell
    noboxes "T5: Sell" t5-sel
    click $SUB_CANCEL; pause 3; shot t5-sell-cancel
    noboxes "T5: Sell's Cancel" t5-selc
    [ "$(probe rows t5-sell-cancel)" -gt 15000 ] && ok "T5: Sell, then its Cancel, back on the parts list; $(S t5-sell)" || bad "T5: not back on the parts list after Sell and Cancel; $(S t5-sell) $(S t5-sell-cancel)"
    clickb $DONE_UP; pause 4
    noboxes "T5: Done" t5-done
    # A human Herc's rows still open the list.
    clickb $ROW2; pause 6; shot t5-human-up
    hum=0
    for i in 2 3 12; do
      click 440 "$(rowy "$i")"; pause 3; shot "t5-human-r$i"
      if [ "$(probe comp "t5-human-r$i")" -gt 3000 ]; then hum=$((hum + 1)); else bad "T5 human row $i: no Available Components; $(S "t5-human-r$i")"; fi
      clickb $CANCEL; pause 3
      noboxes "T5 human row $i" "t5-human-r$i-box"
    done
    [ $hum = 3 ] && ok "T5 human: Seiki SunFire's rows 2, 3 and 12 open Available Components; $(S t5-human-r12)"
    clickb $CANCEL; pause 4; clickb $CANCEL; pause 4; to_base_from_bay
    f=$(gsave L5B.CBS)
    if [ -n "$f" ]; then
      [ "$(credits "$f")" = "$C0" ] && ok "T5: credits unchanged ($C0)" || bad "T5: credits $(credits "$f"), were $C0"
      [ "$(herc_parts "$f" "Fast Shadow")" = "$P0" ] && ok "T5: the Specter's 23 parts unchanged" || bad "T5: the Specter's parts changed"
    else bad "T5: no L5B.CBS after Save"; fi
    # Sell Herc.
    if upgrade_of "$ROW1" t5-up2; then
      click $SELL; pause 3; shot t5-sell2; click $SELL_HERC; pause 5; shot t5-sold
      noboxes "T5: Sell Herc" t5-sold
      clickb $CANCEL; pause 4; to_base_from_bay
      f=$(gsave L5C.CBS)
      if [ -n "$f" ]; then
        [ "$(herc_parts "$f" "Fast Shadow")" = none ] && ok "T5: Sell Herc: the Specter left the force" || bad "T5: the Specter is still in L5C.CBS; $(S t5-sold)"
        cr=$(credits "$f")
        # The resale value the game showed for this Herc (Fast Shadow's parts on a Specter
        # chassis) on 1.00: 16,461 (read 2026-12-03).
        if [ "$SOURCE" = disc ]; then [ "$cr" = 1016461 ] && ok "T5: Sell Herc paid the resale value the game showed (1,000,000 -> 1,016,461)" || bad "T5: credits $cr after Sell Herc; $(S t5-sell2)"
        else [ "$cr" -gt "$C0" ] && ok "T5: Sell Herc paid $((cr - C0))" || bad "T5: credits $cr after Sell Herc"; fi
      else bad "T5: no L5C.CBS after Save"; fi
    else bad "T5: the Specter's upgrade screen did not open again; $(S t5-up2)"; fi
  else
    bad "T5: L5.CBS did not load or the Specter's upgrade screen did not open; $(S t5-up)"
  fi
  stop
fi

if want t6; then
  echo "== T6: refit on, set in the Settings window"
  restart
  keys "$WELCOME" alt+s
  wait_for 20 has "Game settings" || bad "no Settings window"
  logs() { cat "$DATA"/logs/*.log 2>/dev/null; }
  before=$(logs | wc -l)
  if grep -q '^cybrids_for_sale = true$' "$TOML"; then keys "Game settings" alt+c
  else keys "Game settings" alt+e Tab space; fi
  wshot t6-settings "Game settings"
  keys "Game settings" Return
  wait_for 120 bash -c "! xdotool search --name '^Game settings\$' >/dev/null 2>&1" && ok "T6: Enter pressed Save and Settings closed; $(S t6-settings)" || bad "T6: Settings is still open after Enter"
  logs | tail -n +"$((before + 1))" | grep -q 'settings saved and the game folder rebuilt' && ok "T6: the log says the game folder was rebuilt" || bad "T6: no rebuilt line in the log"
  grep -q '^cybrids_for_sale = true$' "$TOML" && grep -q '^cybrid_refit = true$' "$TOML" && ok "T6: launcher.toml holds cybrids_for_sale = true and cybrid_refit = true" || bad "T6: launcher.toml: $(grep cybrid "$TOML" | tr '\n' ' ')"
  stop
  REFIT_PIN_100="71c90eed5e31619e3a6d9debe562cfded7b7e2048a04479dd26dd9f6bf0901d6"
  got=$(sha "$GEXE")
  case $SOURCE in update) REFIT_PIN=25f8199b9cf54b6577c72d63f8ebc9e65ac1f9ef2932dd202c63f259202b574f ;;
    gog) REFIT_PIN=c04f84d654760bf4a7aa54425b832c3879246adde4272e8bf7acb9e1f8039037 ;; *) REFIT_PIN=$REFIT_PIN_100 ;; esac
  [ "$got" = "$REFIT_PIN" ] && ok "T6: the rebuilt CSTORM.exe is the pinned refit build (${REFIT_PIN:0:12}...)" || bad "T6: the rebuilt CSTORM.exe is $got, expected $REFIT_PIN"
  [ -f "$G/game/L5.CBS" ] || $SAVE_TOOL avail "$G/game/V10.CBS" "$G/game/L5.CBS" credits=1000000 >/dev/null
  C0=$(credits "$G/game/L5.CBS")
  start_game
  if gload L5.CBS && upgrade_of "$ROW1" t6-up retry; then
    lists=0
    for i in $(seq 23); do
      click 440 "$(rowy "$i")"; pause 3; shot "t6-r$i"
      c=$(probe comp "t6-r$i")
      if [ "$i" = 1 ]; then
        # The chassis row opens nothing in the game itself, for a human Herc too (seen 2026-12-03).
        [ "$c" -lt 1000 ] && ok "T6: the chassis row (row 1) opens nothing, as for a human Herc" || { bad "T6: the chassis row opened something (red $c); $(S "t6-r$i")"; clickb $CANCEL; pause 3; }
      elif [ "$i" = $BATTERY_ROW ]; then
        [ "$c" -lt 1000 ] && [ "$(probe rows "t6-r$i")" -gt 15000 ] && ok "T6: the battery row (row $i) opens nothing" || { bad "T6: the battery row opened something (red $c); $(S "t6-r$i")"; clickb $CANCEL; pause 3; }
      elif [ "$c" -gt 3000 ]; then
        lists=$((lists + 1)); clickb $CANCEL; pause 3
      else
        bad "T6 row $i: no Available Components (red $c); $(S "t6-r$i")"
      fi
      noboxes "T6 row $i" "t6-r$i-box"
    done
    [ $lists = 21 ] && ok "T6: every other row (21) opened Available Components and Cancel closed it; lists in $(S t6-r2) ... $(S t6-r23)"
    # Fit the empty weapon row with the list's SE400 Laser (line 6 at the start rank).
    click 440 "$(rowy $EMPTY_ROW)"; pause 3; shot t6-fit-list
    click $(LIST_LINE 6); pause 2; shot t6-fit-line
    click $PURCHASE; pause 4; shot t6-fit-bought
    noboxes "T6: Purchase" t6-fit
    clickb $DONE_UP; pause 4; clickb $CANCEL; pause 4; to_base_from_bay
    f=$(gsave L6.CBS)
    if [ -n "$f" ]; then
      cr=$(credits "$f"); parts=$(herc_parts "$f" "Fast Shadow"); p0=$(herc_parts "$G/game/L5.CBS" "Fast Shadow")
      [ "$parts" != "$p0" ] && ok "T6: the Specter's parts changed (a part was fitted)" || bad "T6: the Specter's parts are unchanged; $(S t6-fit-line) $(S t6-fit-bought)"
      if [ "$SOURCE" = disc ]; then [ $((C0 - cr)) = 750 ] && ok "T6: the fit cost the game's price, 750 (credits $C0 -> $cr)" || bad "T6: credits $C0 -> $cr ($((C0 - cr))), 750 expected; $(S t6-fit-list)"
      else note "T6: the fit cost $((C0 - cr))"; fi
      gload L6.CBS && ok "T6: L6.CBS loads" || bad "T6: L6.CBS did not load"
      noboxes "T6: load" t6-load
    else bad "T6: no L6.CBS after Save"; fi
  else
    bad "T6: L5.CBS did not load or the Specter's upgrade screen did not open; $(S t6-up)"
  fi
  stop
fi

# --- the upgrade screen's repaint (T11) -----------------------------------------------------------
# T11 (the upgrade screen's repaint for a Herc with no picture; patches Y7a, Y7b):
#   the right-hand part of a Cybrid's Herc Upgrade screen (game x 248 to 639) is compared, pixel by
#   pixel, with a clean shot of the same screen taken when it opened. A pixel counts when one of its
#   colours differs by more than 40. Masked in every compare, because they legitimately change: the
#   Credits box (game x 478 to 632, y 10 to 36: a repair pays) and the four short buttons
#   (game x 262 to 328 inclusive, y 383 to 476: the button last pressed keeps its highlight, whose
#   right edge was seen at game x 328). Over 200 pixels
#   is a leftover. The ends of the wide Repair buttons (game x 329 to 352, y 383 to 476) and the
#   box's right-hand part (game x 248 to 420, y 215 to 369) are also counted on their own.
#   (a) T11L.CBS (Fast Shadow made a Nihilus, row 1; both Hercs at part health 60;
#       credits 1): Repair, Repair Herc brings the game's own not-enough-credits box; OK: the
#       box's right-hand part is gone (counted above the button column, the sub-menu is up); the
#       sub-menu's Cancel: the whole right-hand part clean.
#   (b) T11M.CBS (the same with 1,000,000 credits): Repair, Repair Herc succeeds (the left panel's
#       part health changes): clean, no button ends.
#   (c) the same screen: Repair, Repair Fleet; Sell, then its Cancel; a part row clicked: clean
#       each time, no error box. Then with refit on (turned on through launcher.toml and
#       Settings > Save when it is off, the exe checked against the refit pin): a weapon row opens
#       Available Components, Cancel closes it: clean, no error box.
#   (d) a human Herc (Seiki SunFire, row 2, in T11L.CBS): its wireframe turns (two shots 0.5 s
#       apart differ in over 20,000 pixels of the right-hand part); Repair Herc brings the box
#       (over 20,000 pixels of its teal (0, 33, 24) in the box's area); after OK and Cancel the
#       box's teal is under 1,000 pixels.
#   T11_CONTROL=1 (never in the default run) first runs (a) on a copy of the installed exe with
#   Y7a's and Y7b's original bytes put back, and passes only if the compare reports the leftover:
#   proof that the compare can fail.
# g2s GX GY: the screen point of game pixel (GX, GY) (after geom).
g2s() { echo "$((CX + DX + $1 * DW / 640)) $((CY + DY + $2 * DH / 480))"; }
# rect GX0 GY0 GX1 GY1: a screen rectangle "x0,y0,x1,y1" for a game rectangle.
rect() { local a b; a=$(g2s "$1" "$2"); b=$(g2s "$3" "$4"); echo "${a% *},${a#* },${b% *},${b#* }"; }
# t11_rects: set the compare rectangles for this window (after geom).
t11_rects() {
  R_RIGHT=$(rect 248 0 640 480); R_BOX=$(rect 248 215 420 369); R_ENDS=$(rect 329 383 352 476)
  R_MASK="$(rect 478 10 632 36);$(rect 262 383 329 476)"; R_LEFT=$(rect 0 40 245 470)
}
# rdiff A B RECT [MASKS]: differing pixels of shots A and B inside RECT, outside every MASK rect.
rdiff() {
  python3 -I - "$(S "$1")" "$(S "$2")" "$3" "${4:-}" <<'PY'
import sys
from PIL import Image
a, b = (Image.open(f).convert('RGB') for f in sys.argv[1:3])
x0, y0, x1, y1 = map(int, sys.argv[3].split(','))
masks = [tuple(map(int, m.split(','))) for m in sys.argv[4].split(';') if m]
pa, pb = a.load(), b.load()
n = 0
for y in range(y0, y1):
    for x in range(x0, x1):
        if any(m[0] <= x < m[2] and m[1] <= y < m[3] for m in masks):
            continue
        p, q = pa[x, y], pb[x, y]
        if max(abs(p[0] - q[0]), abs(p[1] - q[1]), abs(p[2] - q[2])) > 40:
            n += 1
print(n)
PY
}
# boxteal NAME: pixels of the box's own teal, (0, 33, 24) within 3, in the box's area.
boxteal() {
  python3 -I - "$(S "$1")" "$(rect 170 220 420 369)" <<'PY'
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert('RGB')
x0, y0, x1, y1 = map(int, sys.argv[2].split(','))
print(sum(1 for p in im.crop((x0, y0, x1, y1)).getdata() if abs(p[0]) <= 3 and abs(p[1] - 33) <= 3 and abs(p[2] - 24) <= 3))
PY
}
REPAIR_FLEET="936 990"
# t11_clean WHAT REF NAME: ok when shot NAME's right-hand part matches REF (masks above) and has
#   no button ends; prints the counts.
t11_clean() {
  local r e; r=$(rdiff "$2" "$3" "$R_RIGHT" "$R_MASK"); e=$(rdiff "$2" "$3" "$R_ENDS")
  [ "$r" -le 200 ] && [ "$e" -le 20 ] && ok "T11 $1: the right-hand part is clean ($r px differ, button ends $e px); $(S "$3")" \
    || bad "T11 $1: the right-hand part differs from the clean shot in $r px (button ends $e px); $(S "$2") $(S "$3")"
}
# t11a TAG: (a) on the Nihilus in T11L.CBS from a fresh start; sets A_OK (the box's right-hand
#   part after OK), A_CAN (the right-hand part after the Cancel), A_ENDS (the button ends then),
#   A_RH (the box's teal at Repair Herc). Returns 1 when the screen did not open.
t11a() {
  fresh_load T11L.CBS || { bad "T11 $1: T11L.CBS did not load"; return 1; }
  upgrade_of "$ROW1" "$1-up" retry || { bad "T11 $1: the Nihilus's upgrade screen did not open; $(S "$1-up")"; return 1; }
  t11_rects; pause 1; shot "$1-clean"
  click $REPAIR; pause 3; shot "$1-repair"
  click $REPAIR_HERC; pause 5; shot "$1-rh"; A_RH=$(boxteal "$1-rh")
  click 903 789; pause 4; shot "$1-ok"           # the box's OK
  click $SUB_CANCEL; pause 4; shot "$1-cancel"
  A_OK=$(rdiff "$1-clean" "$1-ok" "$R_BOX"); A_CAN=$(rdiff "$1-clean" "$1-cancel" "$R_RIGHT" "$R_MASK"); A_ENDS=$(rdiff "$1-clean" "$1-cancel" "$R_ENDS")
  note "T11 $1: box teal at Repair Herc $A_RH px; after OK the box's area differs in $A_OK px; after the Cancel the right-hand part $A_CAN px, the button ends $A_ENDS px"
}

if want t11; then
  echo "== T11: the Herc Upgrade screen is cleaned for a Cybrid as for a human Herc"
  $SAVE_TOOL health "$G/game/V17.CBS" "$work/t11h.CBS" "Fast Shadow=60" "Seiki SunFire=60" >/dev/null
  $SAVE_TOOL avail "$work/t11h.CBS" "$G/game/T11L.CBS" credits=1 >/dev/null
  $SAVE_TOOL avail "$work/t11h.CBS" "$G/game/T11M.CBS" credits=1000000 >/dev/null
  [ "$(credits "$G/game/T11L.CBS")" = 1 ] && [ "$(credits "$G/game/T11M.CBS")" = 1000000 ] && $SAVE_TOOL show "$G/game/T11L.CBS" | grep -q $'^Fast Shadow\t.*chassis 17$' \
    && ok "T11 saves written (T11L: a Nihilus and the Remora at part health 60, 1 credit; T11M: 1,000,000 credits)" || bad "T11: the saves are not as asked"
  if [ "${T11_CONTROL:-0}" = 1 ]; then
    echo "== T11 negative control: Y7a and Y7b undone"
    python3 -I - "$TABLE" "$work/no-y7.exe" "$work/real.exe" <<'PY' || bad "T11 control: could not undo Y7 in a copy of CSTORM.exe"
import struct, sys, tomllib
table, out, src = sys.argv[1:4]
d = bytearray(open(src, 'rb').read())
pe = struct.unpack_from('<I', d, 0x3c)[0]
n, opt = struct.unpack_from('<H', d, pe + 6)[0], struct.unpack_from('<H', d, pe + 20)[0]
def off(va):
    for i in range(n):
        _, vs, rva, rs, raw = struct.unpack_from('<8sIIII', d, pe + 24 + opt + 40 * i)
        if rva <= va - 0x400000 < rva + max(vs, rs):
            return va - 0x400000 - rva + raw
for p in tomllib.load(open(table, 'rb'))['patch']:
    if p['id'] in ('Y7a', 'Y7b'):
        o, orig, new = off(p['va']), bytes.fromhex(p['original']), bytes.fromhex(p['new'])
        assert d[o:o + len(new)] == new, 'the installed exe does not carry ' + p['id']
        d[o:o + len(orig)] = orig
open(out, 'wb').write(d)
PY
    stop; cp "$work/no-y7.exe" "$GEXE"
    if t11a t11c; then
      [ "$A_CAN" -gt 200 ] || [ "$A_ENDS" -gt 20 ] \
        && ok "T11 control: with Y7 undone the compare reports the leftover ($A_CAN px, button ends $A_ENDS px; after OK $A_OK px); $(S t11c-cancel)" \
        || bad "T11 control: with Y7 undone the compare saw no leftover ($A_CAN px, ends $A_ENDS px), so it cannot fail; $(S t11c-cancel)"
    fi
    noboxes "T11 control" t11c-box
    stop; cp "$work/real.exe" "$GEXE"
    [ "$(sha "$GEXE")" = "$EXE_PIN" ] && ok "the installed CSTORM.exe is back" || bad "CSTORM.exe is not the installed one after the T11 control"
  fi
  # (a)
  if t11a t11a; then
    [ "$A_RH" -gt 20000 ] && ok "T11 (a): Repair Herc with 1 credit brought the game's box ($A_RH px of its teal); $(S t11a-rh)" || bad "T11 (a): no box at Repair Herc ($A_RH px); $(S t11a-rh)"
    [ "$A_OK" -le 200 ] && ok "T11 (a): after OK the box's right-hand part is gone ($A_OK px differ); $(S t11a-ok)" || bad "T11 (a): after OK the box's area differs in $A_OK px; $(S t11a-ok)"
    t11_clean "(a) after the Repair sub-menu's Cancel" t11a-clean t11a-cancel
    noboxes "T11 (a)" t11a-box
    # (d) the human Herc in the same save.
    clickb $CANCEL; pause 4
    clickb $ROW2; pause 8; shot t11d-up; python3 -I -c "import time; time.sleep(0.5)"; shot t11d-up2
    w=$(rdiff t11d-up t11d-up2 "$R_RIGHT" "$R_MASK")
    [ "$w" -gt 20000 ] && ok "T11 (d): the human Herc's wireframe turns ($w px differ in 0.5 s); $(S t11d-up)" || bad "T11 (d): the human Herc's picture does not turn ($w px); $(S t11d-up) $(S t11d-up2)"
    click $REPAIR; pause 3; click $REPAIR_HERC; pause 5; shot t11d-rh; t1=$(boxteal t11d-rh)
    click 903 789; pause 4; click $SUB_CANCEL; pause 4; shot t11d-cancel; t2=$(boxteal t11d-cancel)
    [ "$t1" -gt 20000 ] && [ "$t2" -lt 1000 ] && ok "T11 (d): the human Herc's box came ($t1 px) and cleared after OK and Cancel ($t2 px); $(S t11d-cancel)" \
      || bad "T11 (d): the box's teal $t1 px at Repair Herc, $t2 px after OK and Cancel; $(S t11d-rh) $(S t11d-cancel)"
    noboxes "T11 (d)" t11d-box
  fi
  # (b) and (c)
  stop; start_game
  if gload T11M.CBS && upgrade_of "$ROW1" t11b-up retry; then
    t11_rects; pause 1; shot t11b-clean
    click $REPAIR; pause 3; click $REPAIR_HERC; pause 5; shot t11b-rh
    l=$(rdiff t11b-clean t11b-rh "$R_LEFT")
    [ "$l" -gt 500 ] && ok "T11 (b): Repair Herc succeeded (the parts list changed in $l px)" || bad "T11 (b): the parts list did not change ($l px), so the repair did not happen; $(S t11b-rh)"
    t11_clean "(b) after a successful Repair Herc" t11b-clean t11b-rh
    noboxes "T11 (b)" t11b-box
    click $REPAIR; pause 3; click $REPAIR_FLEET; pause 5; shot t11c-fleet
    noboxes "T11 (c): Repair Fleet" t11c-fl
    t11_clean "(c) after Repair Fleet" t11b-clean t11c-fleet
    click $SELL; pause 3; click $SUB_CANCEL; pause 4; shot t11c-sell
    noboxes "T11 (c): Sell, Cancel" t11c-se
    t11_clean "(c) after Sell and its Cancel" t11b-clean t11c-sell
    click 440 "$(rowy 2)"; pause 3; shot t11c-row
    if [ "$(probe comp t11c-row)" -gt 3000 ]; then clickb $CANCEL; pause 3; shot t11c-row; fi
    noboxes "T11 (c): a part row" t11c-ro
    t11_clean "(c) after a part row's click" t11b-clean t11c-row
  else
    bad "T11 (b): T11M.CBS did not load or the Nihilus's upgrade screen did not open; $(S t11b-up)"
  fi
  # (c) with refit on: Available Components open and closed.
  if ! grep -q '^cybrid_refit = true$' "$TOML"; then
    stop
    python3 -I - "$TOML" <<'PY'
import re, sys
p = sys.argv[1]; t = open(p).read()
for k in ('cybrids_for_sale', 'cybrid_refit'):
    t = re.sub(r'(?m)^%s = .*$' % k, '%s = true' % k, t) if re.search(r'(?m)^%s = ' % k, t) else t + '%s = true\n' % k
open(p, 'w').write(t)
PY
    restart; keys "$WELCOME" alt+s
    wait_for 20 has "Game settings" || bad "T11: no Settings window"
    keys "Game settings" alt+s
    wait_for 120 bash -c "! xdotool search --name '^Game settings\$' >/dev/null 2>&1" || bad "T11: Settings is still open after Save"
    stop
    case $SOURCE in update) RP=25f8199b9cf54b6577c72d63f8ebc9e65ac1f9ef2932dd202c63f259202b574f ;;
      gog) RP=c04f84d654760bf4a7aa54425b832c3879246adde4272e8bf7acb9e1f8039037 ;; *) RP=71c90eed5e31619e3a6d9debe562cfded7b7e2048a04479dd26dd9f6bf0901d6 ;; esac
    [ "$(sha "$GEXE")" = "$RP" ] && ok "T11: refit turned on, the rebuilt CSTORM.exe is the pinned refit build (${RP:0:12}...)" || bad "T11: the rebuilt CSTORM.exe is $(sha "$GEXE"), expected the refit pin $RP"
  fi
  stop; start_game
  if gload T11M.CBS && upgrade_of "$ROW1" t11r-up retry; then
    t11_rects; pause 1; shot t11r-clean
    click 440 "$(rowy $EMPTY_ROW)"; pause 3; shot t11r-list
    c=$(probe comp t11r-list)
    [ "$c" -gt 3000 ] && ok "T11 (c): with refit on a weapon row opened Available Components ($c px); $(S t11r-list)" || bad "T11 (c): no Available Components ($c px); $(S t11r-list)"
    clickb $CANCEL; pause 4; shot t11r-closed
    noboxes "T11 (c): Available Components open and closed" t11r-box
    t11_clean "(c) after Available Components closed" t11r-clean t11r-closed
  else
    bad "T11 (c): T11M.CBS did not load or the upgrade screen did not open with refit on; $(S t11r-up)"
  fi
  stop
fi

# --- a real fight (T8) -------------------------------------------------------------------------------
# Screen points read 2026-12-03 (disc 1.00, 1920 x 1080 under openbox): the Herc Command
#   Center's Select Mission (game y 382), the mission rows (screen y 176 + 43 per row), the fifth
#   row, its briefing's Accept; in battle the Defend button; the debriefing's Done.
# The list is made per career: rows 1 to 4 are always Training and three Mine ore, row 9 Destroy
#   Cybrid CC, and rows 5 to 8 are four missions of ONE kind drawn per career. Seen so far
#   (2026-12-03): Reconnaissance (no enemy may come in 18 turns), Destroy Base, Secure area (Specters
#   came by turn 8 to 15; it does not end while its "mobile defense node" lives) and Quick Assault
#   ("we will hot drop you in the middle of them", goal "Destroy all of the Cybrids": the enemy is in
#   sight at turn 2 and Defend fire wins it in about 5 to 12 turns). T8 therefore starts new careers
#   (up to T8_CAREERS, default 8) until rows 5 to 8 are a Quick Assault, told by the row's text:
#   mission_kind reads the widths of the letter runs of row 5's green text (colour 2,169,2 exactly,
#   which the globe's grid lines never use) and compares them with the runs measured on each kind.
HCC="80 381"; SELECT_MISSION="80 382"; MISSION5="410 346"; ACCEPT="1550 965"
DEFEND="868 1023"; DEBRIEF_DONE="1533 1020"
# Leave Battle's Yes: at y 565 in the plain question, at y 600 when it first lists the bioderms to be
#   lost (after the carrier has gone); both are clicked, the second lands on the leaving screen. The
#   won mission's "Cybrid threat eliminated, leave the map?" has its Yes at the same place (827 566).
LEAVE_YES="818 565"; LEAVE_YES_LIST="818 600"
# dark_turn: the next turn's "Starting turn" screen is up (the shot is TAG).
dark_turn() { shot "$1"; [ "$(probe dark "$1")" -gt 140000 ]; }
# mission_kind TAG: the kind of mission row 5 in shot TAG (the Select Mission list): quick, recon,
#   base or other:<runs> (other includes Secure area, whose runs were not yet measured).
mission_kind() {
  python3 -I - "$(S "$1")" <<'PY'
import sys
from PIL import Image
px = Image.open(sys.argv[1]).convert('RGB').load()
yc = 176 + 43 * 4
on = [sum(1 for y in range(yc - 16, yc + 16) if px[x, y] == (2, 169, 2)) >= 2 for x in range(300, 800)]
runs, s = [], None
for x, v in enumerate(on + [False]):
    if v and s is None:
        s = x
    elif not v and s is not None:
        runs.append(x - s)
        s = None
known = {'quick': [15, 13, 3, 9, 11, 17, 11, 11, 13, 13, 2, 4],
         'recon': [15, 13, 9, 13, 13, 12, 13, 2, 11, 11, 13, 13, 8, 13],
         'base': [15, 13, 11, 4, 6, 12, 13, 15, 13, 11, 13]}
print(next((k for k, v in known.items() if v == runs), 'other:' + ','.join(map(str, runs))))
PY
}
# herc_health SAVE NAME: the health bytes of the named Herc's 23 part records.
herc_health() {
  python3 -I - "$1" "$2" <<'PY'
import sys
d = open(sys.argv[1], 'rb').read(); i = d.find(sys.argv[2].encode() + b'\0')
print(' '.join(str(d[i + 17 + 8 * k + 2]) for k in range(23)) if i >= 0 else 'none')
PY
}
# same_state A B: the two saves hold the same Herc records (both Hercs, 0x10b bytes each) and the
#   same availability set and credits (file 0x7003 to 0x7107).
same_state() {
  python3 -I - "$1" "$2" <<'PY'
import sys
a, b = (open(f, 'rb').read() for f in sys.argv[1:3])
def hercs(d):
    out = b''
    for n in (b'Fast Shadow', b'Seiki SunFire'):
        i = d.find(n + b'\0'); out += d[i:i + 0x10b] if i >= 0 else b'?'
    return out
sys.exit(0 if hercs(a) == hercs(b) and a[0x7003:0x7107] == b[0x7003:0x7107] else 1)
PY
}

if want t8; then
  echo "== T8: a real mission; the player's force destroys enemy Cybrids and wins"
  stop; start_game
  # A career whose missions 5 to 8 are a Quick Assault, one of them accepted, saved at the Herc Base.
  f=""
  # T8_FROM=<a T8R.CBS saved by an earlier run> skips the search and uses that accepted mission.
  # No relaunch of a lost T8S.CBS has yet won (0 of 7, 2026-12-03 to 12-08), while both wins came
  # at a first launch, so the map seems to follow the save: a save whose mission was once won is
  # the short route to the repair, save and load checks.
  if [ -n "${T8_FROM:-}" ]; then
    cp "$T8_FROM" "$G/game/T8R.CBS" && f="$G/game/T8R.CBS"
    [ -n "$f" ] && ok "T8: the accepted Quick Assault taken from T8_FROM ($T8_FROM)" || bad "T8: T8_FROM could not be copied ($T8_FROM)"
  fi
  [ -n "$f" ] || for career in $(seq "${T8_CAREERS:-8}"); do
    if [ "$career" = 1 ]; then
      gload BASE.CBS || { bad "T8: BASE.CBS did not load"; break; }
    else
      stop; start_game; running || { bad "T8: the game did not start for career $career"; break; }
      to_base "t8-c$career"
    fi
    geom t8-base; clickb $HCC; pause 5; clickb $SELECT_MISSION; pause 6; shot "t8-missions-$career"
    kind=$(mission_kind "t8-missions-$career")
    note "T8: career $career, missions 5 to 8 are: $kind"
    if [ "$kind" = quick ]; then
      click $MISSION5; pause 4; shot t8-briefing
      click $ACCEPT; pause 6; geom t8-accepted
      f=$(gsave T8R.CBS)
      [ -n "$f" ] && ok "T8: a Quick Assault accepted and saved (T8R.CBS, career $career); $(S t8-briefing)" || bad "T8: no T8R.CBS after accepting the mission; $(S t8-accepted)"
      break
    fi
  done
  [ -n "$f" ] || bad "T8: no Quick Assault in ${T8_CAREERS:-8} careers; $(S t8-missions-1)"
  QS=$(find "$G/game" -maxdepth 2 -ipath '*qstart/qs013.cbs' | head -1)
  if [ -n "${f:-}" ] && [ -n "$QS" ]; then
    # The force: Fast Shadow takes QS013's Shamrock (a Juggernaut with rank-13 weapons) and Seiki
    # SunFire takes QS013's DOOM made a Nihilus (chassis 17) with every part's health 60, so the
    # Cybrid comes home needing repair: a mixed force whose Defend fire wins a Quick Assault.
    $SAVE_TOOL graft "$f" "$work/t8a.cbs" "Fast Shadow=$QS:Shamrock" "Seiki SunFire=$QS:DOOM" >/dev/null
    $SAVE_TOOL set "$work/t8a.cbs" "$work/t8b.cbs" "Seiki SunFire=17" >/dev/null
    # 1,000,000 credits, so the repair after the mission is always affordable (2026-12-08: a career
    # with 40,033 credits met a repair of 80,787, the game's "not enough credits" box took the
    # script's clicks, and no T8P.CBS was written).
    $SAVE_TOOL health "$work/t8b.cbs" "$work/t8c.cbs" "Seiki SunFire=60" >/dev/null
    $SAVE_TOOL avail "$work/t8c.cbs" "$G/game/T8S.CBS" credits=1000000 >/dev/null
    [ "$($SAVE_TOOL show "$G/game/T8S.CBS" | awk -F'\t' '{print $4}' | tr '\n' ' ')" = "chassis 8 chassis 17 " ] \
      && ok "T8S.CBS: Fast Shadow a Juggernaut, Seiki SunFire a Nihilus at health 60, both on QS013's parts" || bad "T8S.CBS is not as asked"
    before=$($SAVE_TOOL bits "$G/game/T8S.CBS" | sed -n 2p)
    # A Quick Assault's map is drawn afresh at each launch; some draws leave an enemy standing out
    # of range of Defend fire (seen 2026-12-03: won at turn 5 in one draw, one enemy never came in
    # 16 turns in the next), so an unwon fight is given up after T8_TURNS and T8S.CBS is launched
    # again, up to T8_TRIES (default 3) launches.
    tries=0; won=0; boxes_seen=0; turns=0; loaded=0
    for try in $(seq "${T8_TRIES:-3}"); do
      if [ "$try" -gt 1 ]; then note "T8: launch $((try - 1)) not won in ${T8_TURNS:-15} turns; launching T8S.CBS again"; stop; start_game; fi
      gload T8S.CBS || break
      loaded=1; tries=$try
      geom t8-pre; clickb 85 402; pause 20
      WAIT=10 drain t8-launch
      [ $((CLOSED + STUCK)) -eq 0 ] && ok "T8: Launch Mission brought no error box" || bad "T8: $CLOSED box(es) at launch, $STUCK stuck; $(S t8-launch-f0)"
      dark_turn t8-turn1 && ok "T8: the turn 1 screen came" || bad "T8: no turn 1 screen; $(S t8-turn1)"
      focus_game; xdotool key Return; pause 8
      for turn in $(seq 2 "${T8_TURNS:-15}"); do
        # Both units on Defend (they fire at any enemy that comes in range), then End Turn; then
        # the next turn's screen, or the won mission's teal "leave the map?" question.
        if [ "${T8_FIRE:-0}" = 1 ]; then
          # T12 (d): the Fire panel picks an enemy in sight as its target by itself and
          # shows its picture in the target view; shot for a person, then back to Move.
          unit 30; click $FIRE; pause 3; shot "t8-fire-t$turn"; click $MOVE; pause 2
        fi
        unit 30; click $DEFEND; pause 2; unit 47; click $DEFEND; pause 2
        click $END_TURN
        got=0
        for _ in $(seq 60); do
          pause 3
          [ "$(boxes)" -gt 0 ] && break
          alive || break
          dark_turn t8-wait && { got=1; break; }
          [ "$(teal t8-wait)" -gt 20000 ] && { won=1; break; }
        done
        [ "$(boxes)" -gt 0 ] && { WAIT=2 drain "t8-turn$turn"; boxes_seen=$((boxes_seen + CLOSED + STUCK)); }
        [ $won = 1 ] && { cp "$(S t8-wait)" "$(S t8-won)"; turns=$turn; break; }
        [ $got = 1 ] && alive || { shot "t8-turn$turn-end"; break; }
        turns=$turn; focus_game; xdotool key Return; pause 6
      done
      [ $won = 1 ] && break
    done
    if [ $loaded = 1 ]; then
      shot t8-last
      [ $boxes_seen = 0 ] && ok "T8: $turns turns played with no error box" || bad "T8: $boxes_seen error box(es) during the fight; $(S t8-turn2-f0)"
      if [ $won = 1 ]; then
        ok "T8: the Quick Assault was won at turn $turns of launch $tries (Cybrid threat eliminated); $(S t8-won)"
        click $LEAVE_YES; pause 30; shot t8-debrief
      else
        bad "T8: the mission was not won in $tries launches of ${T8_TURNS:-15} turns; leaving the battle; $(S t8-last)"
        menuitem 73 151; pause 3; shot t8-leave; click $LEAVE_YES; pause 1; click $LEAVE_YES_LIST; pause 30; shot t8-debrief
      fi
      noboxes "T8: the debriefing" t8-deb
      # Done, then the promotion and new-Herc screens that follow a win (Enter past each), back at
      # the Herc Base.
      click $DEBRIEF_DONE; pause 8
      for _ in 1 2 3 4 5 6; do focus_game; xdotool key Return; pause 6; done
      GWIN=$(xdotool search --onlyvisible --pid "${GPID:-0}" 2>/dev/null | head -1 || true); geom t8-back
      noboxes "T8: Done, back at the Herc Base" t8-back
      f=$(gsave T8K.CBS)
      if [ -n "$f" ]; then
        after=$($SAVE_TOOL bits "$f" | sed -n 2p)
        kinds=$(python3 -I -c 'import sys; a=set(sys.argv[1].split()[1:]); b=set(sys.argv[2].split()[1:]); print(" ".join(sorted((i for i in b - a if 1 <= int(i) <= 9), key=int)))' "$before" "$after")
        # Quick Assault's enemies seen so far are Specter v1 (item 2) and Arachnus (item 5); the
        # player's own Nihilus (item 9) must not be set by the mission.
        if [ -n "$kinds" ] && [[ " $kinds " != *" 9 "* ]]; then ok "T8: after the fight and the save, new defeat items: $kinds (none for the player's Nihilus, 9); $(S t8-debrief)"
        else bad "T8: new defeat items after the fight: '${kinds:-none}' (at least one, and not 9, expected); $(S t8-last)"; fi
        h=$(herc_health "$f" "Seiki SunFire")
        note "T8: the Nihilus's part health after the mission: $h"
        # Repair the Cybrid on its Herc Upgrade screen, then save (T8P), restart, load and save
        # again (T8L): the Cybrid, its repair and the defeat items must come back unchanged.
        if [ $won = 1 ] && upgrade_of "$ROW2" t8-up; then
          noboxes "T8: the Nihilus's Herc Upgrade screen after the mission" t8-upb
          click $REPAIR; pause 3; shot t8-repair; click $REPAIR_HERC; pause 3; shot t8-repaired
          noboxes "T8: Repair, Repair Herc" t8-rep
          clickb $DONE_UP; pause 4; clickb $CANCEL; pause 4; to_base_from_bay
          p=$(gsave T8P.CBS)
          if [ -n "$p" ]; then
            hp=$(herc_health "$p" "Seiki SunFire"); crp=$(credits "$p"); crk=$(credits "$f")
            [ "$hp" = "$(printf '100 %.0s' $(seq 23) | sed 's/ $//')" ] && [ "$crp" -le "$crk" ] \
              && ok "T8: the repair set every part of the Nihilus to 100 (credits $crk -> $crp); $(S t8-repaired)" \
              || bad "T8: after Repair the Nihilus's health is '$hp', credits $crk -> $crp; $(S t8-repaired)"
            stop; start_game
            if running && gload T8P.CBS; then
              upgrade_of "$ROW2" t8-up-loaded && ok "T8: after a restart and load, the Nihilus's Herc Upgrade screen opens; $(S t8-up-loaded)" || bad "T8: the Nihilus's upgrade screen did not open after the load; $(S t8-up-loaded)"
              noboxes "T8: after the load" t8-ldb
              clickb $CANCEL; pause 4; to_base_from_bay
              l=$(gsave T8L.CBS)
              [ -n "$l" ] && same_state "$p" "$l" && [ "$($SAVE_TOOL show "$l" | awk -F'\t' '{print $4}' | tr '\n' ' ')" = "chassis 8 chassis 17 " ] \
                && ok "T8: saved again after the load (T8L.CBS): both Hercs, the repair, the defeat items and the credits are as saved" \
                || bad "T8: T8L.CBS differs from T8P.CBS (or is missing)"
            else bad "T8: T8P.CBS did not load after a restart; $(S load-T8P.CBS)"; fi
          else bad "T8: no T8P.CBS after the repair"; fi
        elif [ $won = 1 ]; then bad "T8: the Nihilus's upgrade screen did not open after the mission; $(S t8-up)"; fi
        # The shop with the kill: on 1.00 and up the shop is on after T4; otherwise say so.
        if [[ " $kinds " == *" 2 "* ]] && grep -q '^cybrids_for_sale = true$' "$TOML"; then
          SPEC8=$(ITEMS 353)
          $SAVE_TOOL avail "$f" "$G/game/T8KP.CBS" credits=1000000 $(plus $SPEC8) >/dev/null
          $SAVE_TOOL avail "$G/game/T8R.CBS" "$G/game/T8RP.CBS" credits=1000000 $(plus $SPEC8) >/dev/null
          if shop_rows T8RP.CBS t8-shop-before; then nr=$ROWS; done_purchase; fi
          if shop_rows T8KP.CBS t8-shop-after; then
            [ -n "${nr:-}" ] && [ "$ROWS" = $((nr + 1)) ] && ok "T8: with the shop on, the kill adds the Specter row ($nr -> $ROWS; the parts' bits given to both saves, rank 0 does not grant them)" \
              || bad "T8: $ROWS rows after the kill, ${nr:-?} before (one more expected); $(S t8-shop-before) $(S t8-shop-after)"
            done_purchase
          fi
        else note "T8: the shop is off (run with t4 first) or no Specter was killed, so the listing was not checked"; fi
      else bad "T8: no T8K.CBS after Save"; fi
    else bad "T8: T8S.CBS did not load"; fi
  else bad "T8: no mission save or no QSTART\\QS013.CBS in the game folder"; fi
  stop
  # Which picture archive T8 ran on: a pass removes the install, so it is read here (2026-12-08:
  # a T8 pass came on a lane whose archive had been swapped for the unfitted one).
  CY8=$(find "$G/game" -maxdepth 1 -iname cybdata1.rbx | head -1)
  FIT8=$(python3 -I -c 'import sys, tomllib; e = next(e for e in tomllib.load(open(sys.argv[1], "rb"))["edition"] if e["id"] == sys.argv[2]); print(e.get("cybdata1_fitted_sha256", "none"))' "$CRATE/patches/editions.toml" "$EDITION")
  [ -n "$CY8" ] && [ "$(sha "$CY8")" = "$FIT8" ] && ok "T8: ran on the pinned fitted CYBDATA1.RBX (${FIT8:0:12}...)" \
    || note "T8: CYBDATA1.RBX is ${CY8:+$(sha "$CY8")}${CY8:-missing}, not the fitted pin $FIT8 (a swap before T8?)"
fi

lane_finish cybrid-test
