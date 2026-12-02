#!/usr/bin/env python3
"""fit-measure.py - the arithmetic and the screenshot measurements behind tools/fit-test.sh.

Every subcommand prints plain integers on one line, separated by spaces, so the shell reads them
with `read -r`. The arithmetic copies design leg 14, section D2 (csfit/csfit_core.c) exactly.

  size CW AH                     -> BW BH          core_size: the battle's buffer for a client
  place CW AH BW BH              -> DX DY DW DH S  core_place: where a buffer is drawn (S = scaled)
  expect DX DY DW DH             -> PL PR PT BL BB where the menu's fixed art (below) must be when
                                                   the 640 x 480 menu is drawn at that rectangle,
                                                   by the D2 map (first and last pixel showing it)
  menubar SHOT WX WY WW          -> MH             rows of the white menu bar under the window top
  menu SHOT X Y W H              -> PL PR PT BL BB the main menu's fixed art inside a client rect:
                                                   the grey MISSIONFORCE plate's left, right and
                                                   top, and the left and bottom of everything lit
                                                   left of the plate's right part (the General
                                                   Menu bar); 0s when not found
  fill SHOT X Y W H              -> X0 X1 Y0 Y1    first and last column and row (client-relative)
                                                   of which more than half the pixels are not
                                                   pure black: the edges of a picture with bars
  barend SHOT X Y W H [BH]       -> X1            the battle's bottom bar inside the picture rect
                                                   (absolute X Y, size W H; BH the buffer's rows,
                                                   default 480): the last column, from the rect's
                                                   left, that is not pure black, the smallest over
                                                   the bar's rows (the buffer's last 86 rows, less
                                                   the first 6 and the last 6, design leg 18); -1
                                                   when a row is all black
  colend SHOT X Y W H            -> Y1            the battle's left column inside the picture rect
                                                   (absolute X Y, size W H; a tall battle's
                                                   buffer is always 640 wide): the last row, from
                                                   the rect's top, that is not pure black, the
                                                   smallest over the column's buffer columns
                                                   20..120 (inside its brackets and border, design
                                                   leg 18 D7); -1 when a column is all black
  lit SHOT X Y W H               -> X0 Y0 X1 Y1    the box of every pixel brighter than 24
                                                   (client-relative); 0 0 0 0 when none
  dark SHOT X Y W H              -> N              lit pixels (brighter than 24) in the rect
  diff A B X Y W H               -> PERMILLE X0 Y0 changed pixels in the rect, per thousand, and
                                                   the top-left of their box (absolute)
  popup SHOT X Y W H             -> X0 Y0          the top-left corner of the game's white popup
                                                   menu (the first row with a white run of 100
                                                   pixels or more, and where that run starts),
                                                   absolute; 0 0 when none
  dialog SHOT                    -> X Y            the Yes button of the game's teal question box
  colours SHOT X Y W H           -> N              distinct colours in the rect
  same REF X Y SHOT X2 Y2 W H    -> N              pixels of the W x H rect at (X2, Y2) in SHOT
                                                   that differ from the rect at (X, Y) in REF
                                                   enlarged twice by nearest neighbour (W, H are
                                                   the REF sizes)
"""
import sys
from PIL import Image

# The main menu's fixed art in buffer pixels (640 x 480), measured on a 1:1 capture
# (2026-11-25): the grey plate spans columns 74..333 (rows 26 on) from row 25; the lit art left of
# column 290 spans columns 1.. and rows ..470 (the General Menu bar).
PLATE_L, PLATE_R, PLATE_T, BAR_L, BAR_B = 74, 333, 25, 1, 470


def lum(p):
    return (p[0] * 299 + p[1] * 587 + p[2] * 114) // 1000


def core_size(cw, ah):
    if cw < 1 or ah < 1:
        return 640, 480
    if cw * 480 >= ah * 640:
        bw = ((cw * 480 + ah // 2) // ah + 2) & ~3
        return max(640, min(5120, bw)), 480
    bh = (ah * 640 + cw // 2) // cw
    return 640, max(480, min(1200, bh))


def core_place(cw, ah, bw, bh):
    if cw * bh <= ah * bw:
        dw = cw
        dh = max(1, (cw * bh + bw // 2) // bw)
    else:
        dh = ah
        dw = max(1, (ah * bw + bh // 2) // bh)
    if dw * 50 >= cw * 49:
        dw = cw
    if dh * 50 >= ah * 49:
        dh = ah
    return (cw - dw) // 2, (ah - dh) // 2, dw, dh, int(dw != bw or dh != bh)


def load(path):
    im = Image.open(path).convert("RGB")
    return im, im.load()


def main(a):
    cmd = a[0]
    n = [int(v) for v in a[1:] if v.lstrip("-").isdigit()]
    if cmd == "size":
        print(*core_size(n[0], n[1]))
    elif cmd == "place":
        print(*core_place(*n[:4]))
    elif cmd == "expect":
        dx, dy, dw, dh = n
        first = lambda v, d, b: (v * d + b - 1) // b          # ceil(v * D / B)
        last = lambda v, d, b: first(v + 1, d, b) - 1
        print(dx + first(PLATE_L, dw, 640), dx + last(PLATE_R, dw, 640), dy + first(PLATE_T, dh, 480),
              dx + first(BAR_L, dw, 640), dy + last(BAR_B, dh, 480))
    elif cmd == "menubar":
        im, px = load(a[1])
        x = n[0] + n[2] - 4
        y = n[1]
        while y < im.size[1] and min(px[x, y]) > 200:
            y += 1
        print(y - n[1])
    elif cmd == "menu":
        im, px = load(a[1])
        x0, y0, w, h = n
        grey = lambda p: min(p) > 150 and max(p) - min(p) < 30
        rows = [y for y in range(y0, y0 + h) if sum(1 for x in range(x0, x0 + w) if grey(px[x, y])) > w // 8]
        if not rows:
            print(0, 0, 0, 0, 0)
            return
        pt = rows[0]
        # The plate's top rows are one column wider than the rest: measure a quarter way down
        # the run of plate rows, where it is a plain rectangle at every size.
        end = pt
        while end + 1 in rows:
            end += 1
        top = pt + (end - pt) // 4
        band = range(top, top + 3)
        gx = [x for y in band for x in range(x0, x0 + w) if grey(px[x, y])]
        pl, pr = min(gx), max(gx)
        # Everything lit left of buffer column 290, from the plate's own scale.
        right = pl + (pr + 1 - pl) * (290 - PLATE_L) // (PLATE_R + 1 - PLATE_L)
        xs, ys = [], []
        for y in range(y0, y0 + h):
            for x in range(x0, min(right, x0 + w)):
                if lum(px[x, y]) > 24:
                    xs.append(x); ys.append(y)
        print(pl - x0, pr - x0, pt - y0, min(xs) - x0, max(ys) - y0)
    elif cmd == "fill":
        im, px = load(a[1])
        x0, y0, w, h = n
        lit = lambda x, y: px[x, y] != (0, 0, 0)
        cols = [x for x in range(w) if sum(1 for y in range(0, h, 2) if lit(x0 + x, y0 + y)) * 2 > h // 2]
        rows = [y for y in range(h) if sum(1 for x in range(0, w, 2) if lit(x0 + x, y0 + y)) * 2 > w // 2]
        print(cols[0] if cols else 0, cols[-1] if cols else 0, rows[0] if rows else 0, rows[-1] if rows else 0)
    elif cmd == "barend":
        im, px = load(a[1])
        x0, y0, w, h = n[:4]
        bh = n[4] if len(n) > 4 else 480
        ends = []
        # The bar is the buffer's last 86 rows; skip its edge rows (the border line and the empty
        # last row) so only the hatch and the panels are measured.
        for y in range(y0 + h * (bh - 80) // bh, y0 + h * (bh - 6) // bh):
            lit = [x for x in range(x0, x0 + w) if px[x, y] != (0, 0, 0)]
            ends.append(lit[-1] - x0 if lit else -1)
        print(min(ends) if ends else -1)
    elif cmd == "colend":
        im, px = load(a[1])
        x0, y0, w, h = n
        ends = []
        # Buffer columns 20..120 of 640, every tenth: the column's plain body, clear of the corner
        # brackets (3..8, 135..138) and the border line (141..145).
        for bx in range(20, 121, 10):
            x = x0 + (2 * bx + 1) * w // (2 * 640)
            lit = [y for y in range(y0, y0 + h) if px[x, y] != (0, 0, 0)]
            ends.append(lit[-1] - y0 if lit else -1)
        print(min(ends) if ends else -1)
    elif cmd == "lit":
        im, px = load(a[1])
        x0, y0, w, h = n
        xs, ys = [], []
        for y in range(y0, y0 + h):
            for x in range(x0, x0 + w):
                if lum(px[x, y]) > 24:
                    xs.append(x); ys.append(y)
        print(*((min(xs) - x0, min(ys) - y0, max(xs) - x0, max(ys) - y0) if xs else (0, 0, 0, 0)))
    elif cmd == "dark":
        im, px = load(a[1])
        x0, y0, w, h = n
        print(sum(1 for y in range(y0, y0 + h) for x in range(x0, x0 + w) if lum(px[x, y]) > 24))
    elif cmd == "diff":
        _, pa = load(a[1])
        _, pb = load(a[2])
        x0, y0, w, h = n
        hits = [(x, y) for y in range(y0, y0 + h) for x in range(x0, x0 + w)
                if max(abs(c - d) for c, d in zip(pa[x, y], pb[x, y])) > 24]
        if hits:
            print(len(hits) * 1000 // max(1, w * h), min(p[0] for p in hits), min(p[1] for p in hits))
        else:
            print(0, 0, 0)
    elif cmd == "popup":
        im, px = load(a[1])
        x0, y0, w, h = n
        for y in range(y0, y0 + h):
            run = 0
            for x in range(x0, x0 + w):
                run = run + 1 if min(px[x, y]) > 235 else 0
                if run >= 100:
                    print(x - run + 1, y)
                    return
        print(0, 0)
    elif cmd == "dialog":
        im, px = load(a[1])
        xs, ys = [], []
        for y in range(0, im.size[1], 2):
            for x in range(0, im.size[0], 2):
                r, g, b = px[x, y]
                if r < 40 and 100 < g < 170 and 100 < b < 170 and abs(g - b) < 20:
                    xs.append(x); ys.append(y)
        if len(xs) < 500:
            print(0, 0)
            return
        xs.sort(); ys.sort(); k = len(xs) // 200
        bx0, bx1, by0, by1 = xs[k], xs[-1 - k], ys[k], ys[-1 - k]
        # The Yes button sits at 16 % across and 74 % down the box at every size.
        print(int(bx0 + 0.16 * (bx1 - bx0)), int(by0 + 0.74 * (by1 - by0)))
    elif cmd == "colours":
        im, _ = load(a[1])
        x0, y0, w, h = n
        print(len(set(im.crop((x0, y0, x0 + w, y0 + h)).getdata())))
    elif cmd == "same":
        _, pr = load(a[1])
        _, ps = load(a[4])
        rx, ry, sx, sy, w, h = n
        print(sum(1 for y in range(2 * h) for x in range(2 * w)
                  if ps[sx + x, sy + y] != pr[rx + x // 2, ry + y // 2]))
    else:
        sys.exit("unknown subcommand " + cmd)


if __name__ == "__main__":
    main(sys.argv[1:])
