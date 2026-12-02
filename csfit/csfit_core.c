/*
 * csfit_core.c - the pure arithmetic and the two renderers of CSFIT.DLL (design leg 14, D2), with
 * the battle bar's continuation (design leg 18, D2 to D4) and the tall battle's left column end
 * (design leg 18, D7).
 * See csfit_core.h for each function's contract. No Windows header and no C library call: the
 * file builds into the 32-bit DLL and into the host unit test alike.
 *
 * MIT licence, as the rest of MissionForce: CyberStorm Revival.
 */
#include "csfit_core.h"

/* Smaller and larger of two values. */
static int32_t min32(int32_t a, int32_t b) { return a < b ? a : b; }
static int32_t max32(int32_t a, int32_t b) { return a > b ? a : b; }

/* Ceiling of a / b for a >= 0, b > 0. */
static int64_t ceil_div(int64_t a, int64_t b) { return (a + b - 1) / b; }

void core_size(int32_t cw, int32_t ah, int32_t *bw, int32_t *bh)
{
    if (cw < 1 || ah < 1) {
        *bw = 640;
        *bh = 480;
    } else if ((int64_t)cw * 480 >= (int64_t)ah * 640) {
        /* Wide or 4:3: 480 rows, as wide as the client at that factor, rounded to a multiple of 4. */
        int64_t w = (((int64_t)cw * 480 + ah / 2) / ah + 2) & ~(int64_t)3;
        *bh = 480;
        *bw = (int32_t)(w < CORE_MIN_BW ? CORE_MIN_BW : w > CORE_MAX_BW ? CORE_MAX_BW : w);
    } else {
        /* Tall: 640 columns, as tall as the client at that factor, within the game's row limit. */
        int64_t h = ((int64_t)ah * 640 + cw / 2) / cw;
        *bw = 640;
        *bh = (int32_t)(h < CORE_MIN_BH ? CORE_MIN_BH : h > CORE_MAX_BH ? CORE_MAX_BH : h);
    }
}

int core_place(int32_t cw, int32_t ah, int32_t bw, int32_t bh,
               int32_t *dx, int32_t *dy, int32_t *dw, int32_t *dh, int32_t *scaled)
{
    int32_t w, h;
    if (cw < 1 || ah < 1 || bw < 1 || bh < 1)
        return 0;
    if ((int64_t)cw * bh <= (int64_t)ah * bw) {
        /* The width limits: fill it, height in proportion. */
        w = cw;
        h = (int32_t)max32(1, (int32_t)(((int64_t)cw * bh + bw / 2) / bw));
    } else {
        h = ah;
        w = (int32_t)max32(1, (int32_t)(((int64_t)ah * bw + bh / 2) / bh));
    }
    /* Snap: an axis within 2 % of the client fills it. */
    if ((int64_t)w * 50 >= (int64_t)cw * 49)
        w = cw;
    if ((int64_t)h * 50 >= (int64_t)ah * 49)
        h = ah;
    *dw = w;
    *dh = h;
    *dx = (cw - w) / 2;
    *dy = (ah - h) / 2;
    *scaled = (w != bw || h != bh) ? 1 : 0;
    return 1;
}

int32_t core_scale(int32_t v, int32_t d, int32_t b)
{
    int64_t p;
    if (b < 1)
        return v;
    p = (int64_t)v * d;
    /* Floor, also for a negative v (a cursor left of the picture). */
    return (int32_t)(p >= 0 ? p / b : -ceil_div(-p, b));
}

void core_dest_span(int32_t s, int32_t n, int32_t b, int32_t d, int32_t *d0, int32_t *d1)
{
    *d0 = (int32_t)ceil_div((int64_t)s * d, b);
    *d1 = (int32_t)ceil_div((int64_t)(s + n) * d, b);
}

int32_t core_bar_src(int32_t x, int32_t y, int32_t bw, int32_t bh, uint8_t src_index)
{
#ifdef CSFIT_BAR_OFF
    (void)y;
    (void)bw;
    (void)bh;
    (void)src_index;
    return x;
#else
    if (bw > CORE_BAR_END && x >= CORE_BAR_END && y >= bh - CORE_BAR_ROWS && y < bh && src_index == CORE_BAR_EMPTY)
        return CORE_BAR_END - CORE_BAR_PERIOD + (x - CORE_BAR_END) % CORE_BAR_PERIOD;
    return x;
#endif
}

int core_bar_dirty(int32_t bw, int32_t bh, int32_t sx, int32_t sy, int32_t w, int32_t h,
                   int32_t *ex, int32_t *ey, int32_t *ew, int32_t *eh)
{
    /* The dirty rectangle clipped to the buffer, 64-bit ends so a huge w or h cannot wrap. */
    int64_t x0 = sx < 0 ? 0 : sx, y0 = sy < 0 ? 0 : sy;
    int64_t x1 = (int64_t)sx + w, y1 = (int64_t)sy + h;
    int64_t bar0 = (int64_t)bh - CORE_BAR_ROWS;
    if (bw <= CORE_BAR_END || bh < 1 || w < 1 || h < 1)
        return 0;
    if (x1 > bw)
        x1 = bw;
    if (y1 > bh)
        y1 = bh;
    if (bar0 < 0)
        bar0 = 0;
    if (y0 < bar0)
        y0 = bar0;
    /* It must reach the bar rows and the band [CORE_BAR_END - P, CORE_BAR_END - 1]. */
    if (y1 <= y0 || x1 <= CORE_BAR_END - CORE_BAR_PERIOD || x0 >= CORE_BAR_END)
        return 0;
    *ex = CORE_BAR_END;
    *ey = (int32_t)y0;
    *ew = bw - CORE_BAR_END;
    *eh = (int32_t)(y1 - y0);
    return 1;
}

#ifdef CSFIT_TEST
uint32_t core_col_expect = CORE_COL_PIECE_FNV;
#define COL_EXPECT core_col_expect
#else
#define COL_EXPECT CORE_COL_PIECE_FNV
#endif

#ifndef CSFIT_COL_OFF
/* Row r of the column holds a pixel of the end piece at column x (D7). */
static int col_in_piece(int32_t x, int32_t r)
{
    return r >= CORE_COL_TOP && r < CORE_COL_END && x >= 0 && x < CORE_COL_W
        && (r >= CORE_COL_FULL || x < CORE_COL_HEX_X0 || x >= CORE_COL_HEX_X1);
}
#endif

int core_col_active(const uint8_t *src, int32_t stride, int32_t bw, int32_t bh)
{
#ifdef CSFIT_COL_OFF
    (void)src;
    (void)stride;
    (void)bw;
    (void)bh;
    return 0;
#else
    uint32_t h = 2166136261u;
    int32_t x, y;
    if (bh <= CORE_COL_END || bw < CORE_COL_W)
        return 0;
    /* FNV-1a of the end piece's rows, row by row, as measured on the game's buffer. */
    for (y = CORE_COL_TOP; y < CORE_COL_END; y++) {
        const uint8_t *s = src + (int64_t)y * stride;
        for (x = 0; x < CORE_COL_W; x++) {
            h ^= s[x];
            h *= 16777619u;
        }
    }
    return h == COL_EXPECT;
#endif
}

int32_t core_col_src(int32_t x, int32_t y, int32_t bh, uint8_t src_index)
{
#ifdef CSFIT_COL_OFF
    (void)x;
    (void)bh;
    (void)src_index;
    return y;
#else
    int32_t r;
    if (bh <= CORE_COL_END || x < 0 || x >= CORE_COL_W || y < CORE_COL_TOP || y >= bh)
        return y;
    if (y < CORE_COL_END) {
        /* The column's own rows: only the end piece moves; the last hex strokes stay. */
        if (!col_in_piece(x, y))
            return y;
    } else if (src_index != CORE_COL_EMPTY) {
        /* Below the column: anything the game drew there still shows. */
        return y;
    }
    r = y - (bh - CORE_COL_END);
    return col_in_piece(x, r) ? r : -1;
#endif
}

uint8_t core_col_fill(int32_t x)
{
    if (x >= CORE_COL_BORDER_X0 && x <= CORE_COL_BORDER_X1)
        return CORE_COL_BORDER;
    return x == CORE_COL_EDGE_X ? CORE_COL_EDGE : CORE_COL_FILL;
}

int core_col_dirty(int32_t bw, int32_t bh, int32_t sx, int32_t sy, int32_t w, int32_t h,
                   int32_t *ex, int32_t *ey, int32_t *ew, int32_t *eh)
{
#ifdef CSFIT_COL_OFF
    (void)bw;
    (void)bh;
    (void)sx;
    (void)sy;
    (void)w;
    (void)h;
    (void)ex;
    (void)ey;
    (void)ew;
    (void)eh;
    return 0;
#else
    /* The dirty rectangle clipped to the buffer, 64-bit ends so a huge w or h cannot wrap. */
    int64_t x0 = sx < 0 ? 0 : sx, y0 = sy < 0 ? 0 : sy;
    int64_t x1 = (int64_t)sx + w, y1 = (int64_t)sy + h;
    if (bh <= CORE_COL_END || bw < CORE_COL_W || w < 1 || h < 1)
        return 0;
    if (x1 > bw)
        x1 = bw;
    if (y1 > bh)
        y1 = bh;
    if (x1 <= x0 || y1 <= y0 || x0 >= CORE_COL_W || y1 <= CORE_COL_TOP)
        return 0;
    *ex = 0;
    *ey = CORE_COL_TOP;
    *ew = CORE_COL_W;
    *eh = bh - CORE_COL_TOP;
    return 1;
#endif
}

/* The palette index shown at left-column pixel (x, y) of a frame where core_col_active holds. */
static uint8_t col_index(const uint8_t *src, int32_t stride, int32_t bh, int32_t x, int32_t y)
{
    uint8_t g = src[(int64_t)y * stride + x];
    int32_t r = core_col_src(x, y, bh, g);
    if (r == y)
        return g;
    return r < 0 ? core_col_fill(x) : src[(int64_t)r * stride + x];
}

/*
 * Clip the dirty rectangle (sx, sy, w, h) to the buffer bw x bh, optionally grow it by `grow`
 * source pixels on every side (clamped), and give the destination range it maps to, clipped to
 * dw x dh. Returns 0 when the range is empty.
 */
static int dirty_range(int32_t bw, int32_t bh, int32_t dw, int32_t dh,
                       int32_t sx, int32_t sy, int32_t w, int32_t h, int32_t grow, core_rect *out)
{
    int32_t x0 = max32(0, sx - grow), y0 = max32(0, sy - grow);
    int32_t x1, y1, X0, X1, Y0, Y1;
    /* 64-bit end so a huge w or h cannot wrap. */
    int64_t ex = (int64_t)sx + w + grow, ey = (int64_t)sy + h + grow;
    x1 = (int32_t)(ex > bw ? bw : ex);
    y1 = (int32_t)(ey > bh ? bh : ey);
    out->x = out->y = out->w = out->h = 0;
    if (w < 1 || h < 1 || x1 <= x0 || y1 <= y0 || bw < 1 || bh < 1 || dw < 1 || dh < 1)
        return 0;
    core_dest_span(x0, x1 - x0, bw, dw, &X0, &X1);
    core_dest_span(y0, y1 - y0, bh, dh, &Y0, &Y1);
    X0 = max32(0, X0);
    Y0 = max32(0, Y0);
    X1 = min32(dw, X1);
    Y1 = min32(dh, Y1);
    if (X1 <= X0 || Y1 <= Y0)
        return 0;
    out->x = X0;
    out->y = Y0;
    out->w = X1 - X0;
    out->h = Y1 - Y0;
    return 1;
}

int core_render_nearest(const uint8_t *src, int32_t stride, int32_t bw, int32_t bh,
                        const uint32_t pal[256], uint32_t *dst, int32_t dw, int32_t dh,
                        int32_t sx, int32_t sy, int32_t w, int32_t h, core_rect *out)
{
    int32_t X, Y, X0, X1, Y1, col0, prev_row = -1;
    int64_t num;
    int32_t rem0;
    int col_on;
    if (!dirty_range(bw, bh, dw, dh, sx, sy, w, h, 0, out))
        return 0;
    col_on = core_col_active(src, stride, bw, bh);
    X0 = out->x;
    X1 = out->x + out->w;
    Y1 = out->y + out->h;
    /* The first column's source and remainder; each further column adds bw / dw. */
    num = (int64_t)X0 * bw;
    col0 = (int32_t)(num / dw);
    rem0 = (int32_t)(num % dw);
    for (Y = out->y; Y < Y1; Y++) {
        int32_t row = (int32_t)(((int64_t)Y * bh) / dh);
        uint32_t *d = dst + (int64_t)Y * dw;
        if (row == prev_row) {
            /* Same source row as the line above: copy it. */
            const uint32_t *up = d - dw;
            for (X = X0; X < X1; X++)
                d[X] = up[X];
            continue;
        }
        {
            const uint8_t *s = src + (int64_t)row * stride;
            int32_t col = col0, rem = rem0;
            /* Only a bar row of a buffer wider than the bar takes columns through core_bar_src
             * (leg 18 D3); every other row is the plain loop, byte for byte as before. */
            int bar = bw > CORE_BAR_END && row >= bh - CORE_BAR_ROWS;
            if (col_on && row >= CORE_COL_TOP) {
                /* The left column's end rows of a tall frame (leg 18 D7): its pixels through
                 * col_index, the rest of the row as above. */
                for (X = X0; X < X1; X++) {
                    d[X] = pal[col < CORE_COL_W ? col_index(src, stride, bh, col, row)
                                                : s[bar ? core_bar_src(col, row, bw, bh, s[col]) : col]];
                    rem += bw;
                    while (rem >= dw) {
                        rem -= dw;
                        col++;
                    }
                }
            } else {
                for (X = X0; X < X1; X++) {
                    d[X] = pal[s[bar ? core_bar_src(col, row, bw, bh, s[col]) : col]];
                    rem += bw;
                    while (rem >= dw) {
                        rem -= dw;
                        col++;
                    }
                }
            }
        }
        prev_row = row;
    }
    return 1;
}

/*
 * The 16.16 centre of destination pixel i of d in a source of b: (i + 0.5) * b / d - 0.5,
 * clamped to 0..b-1, as an integer of 1/65536 source pixels.
 */
static int64_t centre16(int32_t i, int32_t b, int32_t d)
{
    int64_t c = (((int64_t)(2 * i + 1) * b) << 16) / (2 * (int64_t)d) - 32768;
    int64_t top = (int64_t)(b - 1) << 16;
    return c < 0 ? 0 : c > top ? top : c;
}

/* Horizontally blend source row `row` of a bw x bh buffer into three channel lines (0..65280
 * each) for n columns, using each column's left source pixel `xs` and weight `xf` (both indexed
 * from the first column). On a bar row of a buffer wider than the bar, each of the two neighbours
 * is sampled through core_bar_src (leg 18 D3); with col_on (core_col_active held for the frame),
 * a left-column neighbour from row CORE_COL_TOP down is sampled through col_index (leg 18 D7);
 * every other row is sampled as before. */
static void blend_row(const uint8_t *src, int32_t stride, int32_t row, int32_t bw, int32_t bh,
                      const uint32_t pal[256], const uint16_t *xs, const uint16_t *xf,
                      int32_t n, uint16_t *line, int col_on)
{
    const uint8_t *s = src + (int64_t)row * stride;
    int bar = bw > CORE_BAR_END && row >= bh - CORE_BAR_ROWS;
    int colrow = col_on && row >= CORE_COL_TOP;
    int32_t i;
    for (i = 0; i < n; i++) {
        int32_t x0 = xs[i], x1 = x0 + 1 < bw ? x0 + 1 : x0;
        uint32_t f = xf[i], g = 65536u - f;
        uint32_t a, b;
        if (bar) {
            x0 = core_bar_src(x0, row, bw, bh, s[x0]);
            x1 = core_bar_src(x1, row, bw, bh, s[x1]);
        }
        if (colrow && x0 < CORE_COL_W) {
            a = pal[col_index(src, stride, bh, x0, row)];
            b = pal[x1 < CORE_COL_W ? col_index(src, stride, bh, x1, row) : s[x1]];
        } else {
            a = pal[s[x0]];
            b = pal[s[x1]];
        }
        line[3 * i + 0] = (uint16_t)((((a >> 16) & 0xff) * g + ((b >> 16) & 0xff) * f) >> 8);
        line[3 * i + 1] = (uint16_t)((((a >> 8) & 0xff) * g + ((b >> 8) & 0xff) * f) >> 8);
        line[3 * i + 2] = (uint16_t)(((a & 0xff) * g + (b & 0xff) * f) >> 8);
    }
}

int core_render_bilinear(const uint8_t *src, int32_t stride, int32_t bw, int32_t bh,
                         const uint32_t pal[256], uint32_t *dst, int32_t dw, int32_t dh,
                         int32_t sx, int32_t sy, int32_t w, int32_t h, core_rect *out,
                         uint16_t *scratch)
{
    int32_t X0, n, Y, Y1, i;
    int32_t cached[2] = { -1, -1 };
    uint16_t *line[2], *xs, *xf;
    int col_on;
    if (dw < bw || dh < bh || dw > CORE_MAX_DW || bw > 65535)
        return core_render_nearest(src, stride, bw, bh, pal, dst, dw, dh, sx, sy, w, h, out);
    if (!dirty_range(bw, bh, dw, dh, sx, sy, w, h, 1, out))
        return 0;
    col_on = core_col_active(src, stride, bw, bh);
    X0 = out->x;
    n = out->w;
    Y1 = out->y + out->h;
    line[0] = scratch;
    line[1] = scratch + 3 * dw;
    xs = scratch + 6 * dw;
    xf = scratch + 7 * dw;
    for (i = 0; i < n; i++) {
        int64_t c = centre16(X0 + i, bw, dw);
        xs[i] = (uint16_t)(c >> 16);
        xf[i] = (uint16_t)(c & 0xffff);
    }
    for (Y = out->y; Y < Y1; Y++) {
        int64_t c = centre16(Y, bh, dh);
        int32_t r0 = (int32_t)(c >> 16), r1 = r0 + 1 < bh ? r0 + 1 : r0;
        uint32_t g = (uint32_t)(c & 0xffff), k = 65536u - g;
        const uint16_t *l0, *l1;
        uint32_t *d = dst + (int64_t)Y * dw + X0;
        int32_t want[2], slot;
        want[0] = r0;
        want[1] = r1;
        /* Keep the two cached rows the line needs; blend any missing one into a free slot. */
        for (slot = 0; slot < 2; slot++) {
            int32_t r = want[slot];
            if (cached[0] != r && cached[1] != r) {
                int32_t free_slot = (cached[0] != want[0] && cached[0] != want[1]) ? 0 : 1;
                blend_row(src, stride, r, bw, bh, pal, xs, xf, n, line[free_slot], col_on);
                cached[free_slot] = r;
            }
        }
        l0 = line[cached[0] == r0 ? 0 : 1];
        l1 = line[cached[0] == r1 ? 0 : 1];
        for (i = 0; i < n; i++) {
            uint32_t r = (uint32_t)(((uint64_t)l0[3 * i] * k + (uint64_t)l1[3 * i] * g + (1u << 23)) >> 24);
            uint32_t gg = (uint32_t)(((uint64_t)l0[3 * i + 1] * k + (uint64_t)l1[3 * i + 1] * g + (1u << 23)) >> 24);
            uint32_t b = (uint32_t)(((uint64_t)l0[3 * i + 2] * k + (uint64_t)l1[3 * i + 2] * g + (1u << 23)) >> 24);
            d[i] = (r << 16) | (gg << 8) | b;
        }
    }
    return 1;
}
