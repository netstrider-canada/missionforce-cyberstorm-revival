/*
 * csfit_core.h - the pure arithmetic and the two renderers of CSFIT.DLL, Revival's fit-zoom
 * helper (design leg 14, sections D2 and D3: docs/investigation/leg14-fit-zoom.md), with the
 * battle bar's continuation and the tall battle's left column end (design leg 18:
 * docs/investigation/leg18-wide-battle-bar.md, D1 to D5 and D7).
 *
 * Nothing here includes a Windows header or calls the C library, so the same file is built
 * into the 32-bit DLL and into the host unit test (tools/csfit-test.sh).
 *
 * Names: CW = client width, AH = client height minus the hint height, BW x BH = the game's
 * buffer, DW x DH = the drawn size, (DX, DY) = where it is drawn in the client.
 *
 * MIT licence, as the rest of MissionForce: CyberStorm Revival.
 */
#ifndef CSFIT_CORE_H
#define CSFIT_CORE_H

#include <stdint.h>

/* The widest battle buffer core_size gives, and the row limit the game itself clamps to. */
#define CORE_MAX_BW 5120
#define CORE_MIN_BW 640
#define CORE_MIN_BH 480
#define CORE_MAX_BH 1200

/*
 * The battle's bottom control bar (design leg 18, docs/investigation/leg18-wide-battle-bar.md,
 * D1, measured 2026-12-02 on the game's own 8-bit buffer at 1792 x 480). The game draws the bar
 * as six fixed pieces on the last CORE_BAR_ROWS rows, ending at column CORE_BAR_END - 1 whatever
 * the buffer's width, and leaves palette index CORE_BAR_EMPTY in the columns after it. The plain
 * hatch at the bar's right end repeats exactly at CORE_BAR_PERIOD columns (columns 1046..1174
 * equal 1477..1605 on every bar row), so the band [CORE_BAR_END - CORE_BAR_PERIOD,
 * CORE_BAR_END - 1] = [1175, 1605], repeated, continues the bar with no joint. The band held
 * the same hatch with a selected Herc, two other units and after End Turn.
 */
#define CORE_BAR_END 1606
#define CORE_BAR_ROWS 86
#define CORE_BAR_PERIOD 431
#define CORE_BAR_EMPTY 0

/*
 * The battle's left column on a tall buffer (design leg 18, decision D7, measured 2026-12-02 on
 * the game's own 8-bit buffer at 640 x 1102 and 640 x 1200). The game draws the column in
 * columns 0 .. CORE_COL_W - 1 as fixed art ending at row CORE_COL_END - 1 whatever the buffer's
 * height, and leaves CORE_COL_EMPTY below it. Its art is shaded, not repeated, and ends in an
 * end piece: corner brackets and the green border's last mark, rows CORE_COL_TOP .. 1022. From
 * CORE_COL_FULL the piece spans every column; above that (rows 1012..1015) the column's last hex
 * strokes still run, in columns 38..102, so there the piece is only the columns left of
 * CORE_COL_HEX_X0 and from CORE_COL_HEX_X1 on (the brackets: 3..8 and 135..138; the border mark:
 * 141..145). Around the brackets the column is one plain colour per column, the colour the
 * fade ends on: CORE_COL_FILL (8, 8, 8), the green border line CORE_COL_BORDER (8, 16, 8) in
 * columns CORE_COL_BORDER_X0 .. CORE_COL_BORDER_X1, and CORE_COL_EDGE (0, 0, 11) in column
 * CORE_COL_EDGE_X.
 *
 * When the buffer is taller than CORE_COL_END rows and rows CORE_COL_TOP .. CORE_COL_END - 1 of
 * the column hold exactly that end piece (FNV-1a of those 11 x 148 bytes = CORE_COL_PIECE_FNV,
 * the same in every battle dump at both heights), CSFIT shows the end piece on the buffer's last
 * rows and the plain colours between: the maintainer's choice A of 2026-12-02.
 */
#define CORE_COL_W 148
#define CORE_COL_END 1023
#define CORE_COL_TOP 1012
#define CORE_COL_FULL 1016
#define CORE_COL_HEX_X0 20
#define CORE_COL_HEX_X1 130
#define CORE_COL_EMPTY 0
#define CORE_COL_FILL 65
#define CORE_COL_BORDER 63
#define CORE_COL_BORDER_X0 141
#define CORE_COL_BORDER_X1 145
#define CORE_COL_EDGE 67
#define CORE_COL_EDGE_X 147
#define CORE_COL_PIECE_FNV 0x0824beebu

/* The host unit test sets the end piece's expected FNV-1a to that of its own generated buffer
 * (no game art is ever committed); the DLL is built without CSFIT_TEST and uses the constant. */
#ifdef CSFIT_TEST
extern uint32_t core_col_expect;
#endif

/* The widest drawn picture the smoothed renderer handles; wider falls back to sharp. */
#define CORE_MAX_DW 16384

/* uint16_t entries of scratch the smoothed renderer needs per destination column: two cached
 * rows of three channels, and each column's left source pixel and blend weight. */
#define CORE_SCRATCH_PER_COL 8

/* A rectangle in destination pixels: x, y, width, height. */
typedef struct core_rect {
    int32_t x, y, w, h;
} core_rect;

/*
 * core_size - the battle's buffer when it is the whole client (D2).
 *   cw, ah   client width, and client height minus the hint line
 *   bw, bh   out: the buffer width (a multiple of 4, 640..5120) and height (480..1200)
 */
void core_size(int32_t cw, int32_t ah, int32_t *bw, int32_t *bh);

/*
 * core_place - where buffer bw x bh is drawn in a client cw x ah (D2): as large as fits with
 * the shape kept, an axis within 2 % of the client's snapped to fill it, centred.
 *   dx, dy, dw, dh   out: the draw rectangle
 *   scaled           out: 1 when the drawn size differs from the buffer, else 0
 * Returns 1 when the outputs were written, 0 when a size was below 1 (nothing written: the
 * game's own placement stands).
 */
int core_place(int32_t cw, int32_t ah, int32_t bw, int32_t bh,
               int32_t *dx, int32_t *dy, int32_t *dw, int32_t *dh, int32_t *scaled);

/*
 * core_scale - a buffer coordinate v in drawn pixels, v * d / b (floor), for the right-click
 * menu. b below 1 gives v unchanged.
 */
int32_t core_scale(int32_t v, int32_t d, int32_t b);

/*
 * core_dest_span - the destination pixels [*d0, *d1) that show source pixels [s, s + n) when
 * a source of length b is drawn d long: [ceil(s * d / b), ceil((s + n) * d / b)) (D2, the map).
 */
void core_dest_span(int32_t s, int32_t n, int32_t b, int32_t d, int32_t *d0, int32_t *d1);

/*
 * core_bar_src - the source column to sample for buffer pixel (x, y) (design leg 18, D2): the bar
 * band's column 1606 - P + ((x - 1606) mod P) when bw > 1606, y is one of the last CORE_BAR_ROWS
 * rows, x >= 1606 and src_index (the game's own pixel at (x, y)) is CORE_BAR_EMPTY; otherwise x.
 * Anything the game draws in those columns (any other index) still shows.
 * Built with -DCSFIT_BAR_OFF (the unit test's negative control only) it always returns x.
 */
int32_t core_bar_src(int32_t x, int32_t y, int32_t bw, int32_t bh, uint8_t src_index);

/*
 * core_bar_dirty - the extra rectangle to render after a dirty rectangle (design leg 18, D4): when
 * (sx, sy, w, h), clipped to the buffer, touches the bar rows and overlaps the band
 * [1606 - P, 1605] of a buffer wider than 1606, the part of the bar rows it covers, from column
 * 1606 to the buffer's right edge, so the copied hatch redraws whenever its source does.
 *   ex, ey, ew, eh   out: that rectangle in source pixels (written only when 1 is returned)
 * Returns 1 when there is one, else 0.
 */
int core_bar_dirty(int32_t bw, int32_t bh, int32_t sx, int32_t sy, int32_t w, int32_t h,
                   int32_t *ex, int32_t *ey, int32_t *ew, int32_t *eh);

/*
 * core_col_active - 1 when the left column's end piece is to be moved (design leg 18, D7): the
 * buffer is taller than CORE_COL_END rows, at least CORE_COL_W wide, and rows CORE_COL_TOP ..
 * CORE_COL_END - 1 of columns 0 .. CORE_COL_W - 1 hash to the game's own end piece. Anything the
 * game draws over that piece (another index there) turns it off for that frame. src and stride
 * as core_render_nearest. Built with -DCSFIT_COL_OFF (the unit test's negative control only) it
 * always returns 0.
 */
int core_col_active(const uint8_t *src, int32_t stride, int32_t bw, int32_t bh);

/*
 * core_col_src - the source row to sample at column x for buffer pixel (x, y) of a frame where
 * core_col_active holds (D7), or -1 when the pixel takes core_col_fill(x). With D = bh -
 * CORE_COL_END, a pixel is replaced when x < CORE_COL_W and either it is part of the end piece
 * at its own place (rows CORE_COL_TOP .. CORE_COL_END - 1, the piece's columns) or it lies below
 * the column and src_index (the game's own pixel there) is CORE_COL_EMPTY; it then shows row
 * y - D when that is a pixel of the end piece, else the plain colour. Every other pixel returns y.
 * Built with -DCSFIT_COL_OFF it always returns y.
 */
int32_t core_col_src(int32_t x, int32_t y, int32_t bh, uint8_t src_index);

/* core_col_fill - the plain colour of column x of the left column (D7): CORE_COL_BORDER on the
 * border line, CORE_COL_EDGE on the edge column, else CORE_COL_FILL. */
uint8_t core_col_fill(int32_t x);

/*
 * core_col_dirty - the extra rectangle to render after a dirty rectangle (D7, as leg 18 D4): when
 * (sx, sy, w, h), clipped to the buffer, touches columns 0 .. CORE_COL_W - 1 from row CORE_COL_TOP
 * down on a buffer taller than CORE_COL_END rows, the whole of that region (columns 0 ..
 * CORE_COL_W - 1, rows CORE_COL_TOP .. bh - 1), so the moved piece and the plain rows follow any
 * change to the piece or below it.
 *   ex, ey, ew, eh   out: that rectangle in source pixels (written only when 1 is returned)
 * Returns 1 when there is one, else 0.
 */
int core_col_dirty(int32_t bw, int32_t bh, int32_t sx, int32_t sy, int32_t w, int32_t h,
                   int32_t *ex, int32_t *ey, int32_t *ew, int32_t *eh);

/*
 * core_render_nearest - the sharp look (D2). Each destination pixel of the dirty range takes
 * the palette colour of the source pixel the map gives it, its column taken through core_bar_src
 * (leg 18 D3: the bar continued past the game's last column on a buffer wider than 1606), and,
 * on a frame where core_col_active holds, the left column's pixels from row CORE_COL_TOP down
 * through core_col_src and core_col_fill (leg 18 D7).
 *   src, stride   source row 0 and the signed byte distance from one row to the next (negative
 *                 for a bottom-up bitmap, with src pointing at the top row)
 *   bw, bh        the buffer size (the source holds at least that many pixels)
 *   pal           256 colours, 0x00RRGGBB
 *   dst           top-down dw x dh 32-bit pixels, rows dw apart
 *   sx, sy, w, h  the dirty source rectangle; clipped to the buffer
 *   out           out: the destination range written (empty when nothing was)
 * Returns 1 when something was written, else 0. Touches nothing outside *out.
 */
int core_render_nearest(const uint8_t *src, int32_t stride, int32_t bw, int32_t bh,
                        const uint32_t pal[256], uint32_t *dst, int32_t dw, int32_t dh,
                        int32_t sx, int32_t sy, int32_t w, int32_t h, core_rect *out);

/*
 * core_render_bilinear - the smoothed look (D2): the dirty rectangle grown by one source pixel
 * on every side, each destination pixel centre the 16.16 fixed-point bilinear blend of its four
 * neighbouring source colours, per channel, each neighbour's column taken through core_bar_src
 * (leg 18 D3) and each left-column neighbour through core_col_src (leg 18 D7), as the sharp look.
 * Arguments as core_render_nearest, plus
 *   scratch   at least CORE_SCRATCH_PER_COL * dw entries
 * When dw < bw, dh < bh or dw > CORE_MAX_DW this is core_render_nearest.
 */
int core_render_bilinear(const uint8_t *src, int32_t stride, int32_t bw, int32_t bh,
                         const uint32_t pal[256], uint32_t *dst, int32_t dw, int32_t dh,
                         int32_t sx, int32_t sy, int32_t w, int32_t h, core_rect *out,
                         uint16_t *scratch);

#endif /* CSFIT_CORE_H */
