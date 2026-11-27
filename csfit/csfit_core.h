/*
 * csfit_core.h - the pure arithmetic and the two renderers of CSFIT.DLL, Revival's fit-zoom
 * helper (design leg 14, sections D2 and D3: docs/investigation/leg14-fit-zoom.md).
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
 * core_render_nearest - the sharp look (D2). Each destination pixel of the dirty range takes
 * the palette colour of the source pixel the map gives it.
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
 * neighbouring source colours, per channel. Arguments as core_render_nearest, plus
 *   scratch   at least CORE_SCRATCH_PER_COL * dw entries
 * When dw < bw, dh < bh or dw > CORE_MAX_DW this is core_render_nearest.
 */
int core_render_bilinear(const uint8_t *src, int32_t stride, int32_t bw, int32_t bh,
                         const uint32_t pal[256], uint32_t *dst, int32_t dw, int32_t dh,
                         int32_t sx, int32_t sy, int32_t w, int32_t h, core_rect *out,
                         uint16_t *scratch);

#endif /* CSFIT_CORE_H */
