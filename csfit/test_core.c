/*
 * test_core.c - host unit tests of csfit_core.c, the DLL's
 * pure core. Built and run by tools/csfit-test.sh with the host gcc; prints one line per check and
 * exits non-zero when any fails. Expected sizes are written out by hand from the fit sizing formulas
 * (the working is in the comment beside each). The battle bar's continuation
 * is tested by the checks named "bar: ..."; tools/csfit-test.sh also builds this file with
 * -DCSFIT_BAR_OFF as the negative control, where those checks, and only those, must fail. The
 * tall battle's left column end is tested by the checks named "col: ...",
 * with -DCSFIT_COL_OFF as their negative control in the same way. Every build defines CSFIT_TEST,
 * so the tests can set the end piece's expected fingerprint to their generated buffer's.
 *
 * MIT licence, as the rest of MissionForce: CyberStorm Revival.
 */
#define _POSIX_C_SOURCE 199309L
#include "csfit_core.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static int failures = 0;
static int checks = 0;

/* Record one check; print it when it fails. */
static void check(int ok, const char *what)
{
    checks++;
    if (!ok) {
        failures++;
        printf("FAIL %s\n", what);
    }
}

/* core_size on (cw, ah) must give (bw, bh). */
static void size_is(int32_t cw, int32_t ah, int32_t bw, int32_t bh)
{
    int32_t w = -1, h = -1;
    char what[128];
    core_size(cw, ah, &w, &h);
    snprintf(what, sizeof what, "core_size(%d, %d) = %d x %d, expected %d x %d", cw, ah, w, h, bw, bh);
    check(w == bw && h == bh, what);
}

/* core_place on (cw, ah, bw, bh) must give the rectangle and flag. */
static void place_is(int32_t cw, int32_t ah, int32_t bw, int32_t bh,
                     int32_t dx, int32_t dy, int32_t dw, int32_t dh, int32_t scaled)
{
    int32_t x = -7, y = -7, w = -7, h = -7, s = -7;
    char what[160];
    int r = core_place(cw, ah, bw, bh, &x, &y, &w, &h, &s);
    snprintf(what, sizeof what, "core_place(%d, %d, %d, %d) = (%d, %d, %d, %d, %d), expected (%d, %d, %d, %d, %d)",
             cw, ah, bw, bh, x, y, w, h, s, dx, dy, dw, dh, scaled);
    check(r == 1 && x == dx && y == dy && w == dw && h == dh && s == scaled, what);
}

/* core_place must refuse (return 0, write nothing) on a guard case. */
static void place_refuses(int32_t cw, int32_t ah, int32_t bw, int32_t bh)
{
    int32_t x = -7, y = -7, w = -7, h = -7, s = -7;
    char what[96];
    int r = core_place(cw, ah, bw, bh, &x, &y, &w, &h, &s);
    snprintf(what, sizeof what, "core_place(%d, %d, %d, %d) refuses", cw, ah, bw, bh);
    check(r == 0 && x == -7 && y == -7 && w == -7 && h == -7 && s == -7, what);
}

static void test_sizes(void)
{
    /* 640x480: 640*480 >= 480*640, wide; (307200+240)/480 = 640, +2 = 642, &~3 = 640. */
    size_is(640, 480, 640, 480);
    place_is(640, 480, 640, 480, 0, 0, 640, 480, 0);
    /* 1920x1080 with 40 rows off for bars: (921600+520)/1040 = 886, +2 = 888, &~3 = 888. */
    size_is(1920, 1040, 888, 480);
    /* 1920*480 = 921600 <= 1040*888 = 923520: DW 1920, DH (921600+444)/888 = 1038, snapped to 1040. */
    place_is(1920, 1040, 888, 480, 0, 0, 1920, 1040, 1);
    /* A 640x480 menu there: DH 1040, DW (665600+240)/480 = 1387, DX (1920-1387)/2 = 266. */
    place_is(1920, 1040, 640, 480, 266, 0, 1387, 1040, 1);
    /* 5120x1400: (2457600+700)/1400 = 1755, +2 = 1757, &~3 = 1756. */
    size_is(5120, 1400, 1756, 480);
    /* 2457600 <= 1400*1756 = 2458400: DW 5120, DH (2457600+878)/1756 = 1400. */
    place_is(5120, 1400, 1756, 480, 0, 0, 5120, 1400, 1);
    /* Menu: DW (896000+240)/480 = 1867, DX (5120-1867)/2 = 1626. */
    place_is(5120, 1400, 640, 480, 1626, 0, 1867, 1400, 1);
    /* 3840x2120: (1843200+1060)/2120 = 869, +2 = 871, &~3 = 868. */
    size_is(3840, 2120, 868, 480);
    /* 1843200 > 2120*868 = 1840160: DH 2120, DW (1840160+240)/480 = 3834, snapped to 3840. */
    place_is(3840, 2120, 868, 480, 0, 0, 3840, 2120, 1);
    /* Menu: DW (1356800+240)/480 = 2827, DX (3840-2827)/2 = 506. */
    place_is(3840, 2120, 640, 480, 506, 0, 2827, 2120, 1);
    /* 1366x728: (655680+364)/728 = 901, +2 = 903, &~3 = 900. */
    size_is(1366, 728, 900, 480);
    /* 655680 > 728*900 = 655200: DH 728, DW (655200+240)/480 = 1365, snapped to 1366. */
    place_is(1366, 728, 900, 480, 0, 0, 1366, 728, 1);
    /* Menu: DW (465920+240)/480 = 971, DX (1366-971)/2 = 197. */
    place_is(1366, 728, 640, 480, 197, 0, 971, 728, 1);
    /* 1280x1024: 614400 < 655360, tall; BH (655360+640)/1280 = 512. */
    size_is(1280, 1024, 640, 512);
    /* 1280*512 = 655360 <= 1024*640: DW 1280, DH (655360+320)/640 = 1024. */
    place_is(1280, 1024, 640, 512, 0, 0, 1280, 1024, 1);
    /* Menu: DW 1280, DH (614400+320)/640 = 960 (not within 2 %), DY (1024-960)/2 = 32. */
    place_is(1280, 1024, 640, 480, 0, 32, 1280, 960, 1);
    /* 1080x1880: tall; BH (1203200+540)/1080 = 1114 (inside the 480..1200 limit). */
    size_is(1080, 1880, 640, 1114);
    /* 1080*1114 = 1203120 <= 1880*640: DW 1080, DH (1203120+320)/640 = 1880. */
    place_is(1080, 1880, 640, 1114, 0, 0, 1080, 1880, 1);
    /* 600x1600: tall; BH (1024000+300)/600 = 1707, clamped to 1200. */
    size_is(600, 1600, 640, 1200);
    /* 720000 <= 1024000: DW 600, DH (720000+320)/640 = 1125, DY (1600-1125)/2 = 237. */
    place_is(600, 1600, 640, 1200, 0, 237, 600, 1125, 1);
    /* 800x600: 384000 = 384000, wide; (384000+300)/600 = 640, +2, &~3 = 640. */
    size_is(800, 600, 640, 480);
    place_is(800, 600, 640, 480, 0, 0, 800, 600, 1);
    /* 400x300, smaller than the buffer: (192000+150)/300 = 640. DW 400, DH (192000+320)/640 = 300. */
    size_is(400, 300, 640, 480);
    place_is(400, 300, 640, 480, 0, 0, 400, 300, 1);
    /* A very wide client is held at 5120 columns. */
    size_is(20000, 480, 5120, 480);
    /* Guards. */
    size_is(0, 0, 640, 480);
    size_is(-5, 100, 640, 480);
    size_is(100, -5, 640, 480);
    place_refuses(0, 0, 640, 480);
    place_refuses(-1, 480, 640, 480);
    place_refuses(640, -1, 640, 480);
    place_refuses(640, 480, 0, 480);
    place_refuses(640, 480, 640, -3);
}

static void test_snap(void)
{
    /* 653 wide: DW 640, 640*50 = 32000 >= 653*49 = 31997, so it fills (2 % of 653 is 13). */
    place_is(653, 480, 640, 480, 0, 0, 653, 480, 1);
    /* 654 wide: 32000 < 654*49 = 32046, so it stays 640 and is centred. */
    place_is(654, 480, 640, 480, 7, 0, 640, 480, 0);
    /* The same on the other axis. */
    place_is(640, 489, 640, 480, 0, 0, 640, 489, 1);
    place_is(640, 490, 640, 480, 0, 5, 640, 480, 0);
}

/* xorshift32: a fixed-seed generator, so every run tests the same cases. */
static uint32_t rng_state = 0x2f6b1d3u;
static uint32_t rnd(void)
{
    uint32_t x = rng_state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    return rng_state = x;
}
static int32_t rnd_in(int32_t lo, int32_t hi) { return lo + (int32_t)(rnd() % (uint32_t)(hi - lo + 1)); }

typedef int (*renderer)(const uint8_t *, int32_t, int32_t, int32_t, const uint32_t *, uint32_t *, int32_t,
                        int32_t, int32_t, int32_t, int32_t, int32_t, core_rect *, uint16_t *);

/* core_render_nearest with the smoothed renderer's signature (scratch unused). */
static int nearest(const uint8_t *s, int32_t st, int32_t bw, int32_t bh, const uint32_t *p, uint32_t *d,
                   int32_t dw, int32_t dh, int32_t sx, int32_t sy, int32_t w, int32_t h, core_rect *o,
                   uint16_t *scratch)
{
    (void)scratch;
    return core_render_nearest(s, st, bw, bh, p, d, dw, dh, sx, sy, w, h, o);
}

#define SENTINEL 0xdeadbeefu

static void test_exactness(void)
{
    uint32_t pal[256];
    int i, mode, bad_partial = 0, bad_outside = 0, bad_cover = 0;
    renderer modes[2] = { nearest, core_render_bilinear };
    for (i = 0; i < 256; i++)
        pal[i] = rnd() & 0xffffff;
    for (mode = 0; mode < 2; mode++) {
        int k;
        for (k = 0; k < 200; k++) {
            int32_t bw = rnd_in(1, 90), bh = rnd_in(1, 70);
            int32_t dw = rnd_in(1, 320), dh = rnd_in(1, 260);
            int32_t sx = rnd_in(-10, bw + 4), sy = rnd_in(-10, bh + 4);
            int32_t w = rnd_in(0, bw + 12), h = rnd_in(0, bh + 12);
            int bottom_up = (int)(rnd() & 1);
            uint8_t *pix = malloc((size_t)bw * bh);
            uint32_t *whole = malloc(sizeof(uint32_t) * (size_t)dw * dh);
            uint32_t *part = malloc(sizeof(uint32_t) * (size_t)dw * dh);
            uint16_t *scratch = malloc(sizeof(uint16_t) * CORE_SCRATCH_PER_COL * (size_t)dw);
            const uint8_t *row0;
            int32_t stride, X, Y;
            core_rect all, r;
            for (X = 0; X < bw * bh; X++)
                pix[X] = (uint8_t)rnd();
            /* A bottom-up bitmap: row 0 is the last in memory, rows step backwards. */
            row0 = bottom_up ? pix + (size_t)(bh - 1) * bw : pix;
            stride = bottom_up ? -bw : bw;
            for (X = 0; X < dw * dh; X++)
                whole[X] = part[X] = SENTINEL;
            modes[mode](row0, stride, bw, bh, pal, whole, dw, dh, 0, 0, bw, bh, &all, scratch);
            modes[mode](row0, stride, bw, bh, pal, part, dw, dh, sx, sy, w, h, &r, scratch);
            for (Y = 0; Y < dh; Y++)
                for (X = 0; X < dw; X++) {
                    int in = X >= r.x && X < r.x + r.w && Y >= r.y && Y < r.y + r.h;
                    uint32_t p = part[Y * dw + X];
                    if (in && p != whole[Y * dw + X])
                        bad_partial++;
                    if (!in && p != SENTINEL)
                        bad_outside++;
                }
            /* The whole render covers the whole picture. */
            check(all.x == 0 && all.y == 0 && all.w == dw && all.h == dh, "a whole render covers dw x dh");
            /* Coverage: change the dirty pixels, render only the dirty rectangle over the old
             * whole picture, and it must equal a whole render of the changed buffer everywhere
             * (the range reaches every pixel the change affects). */
            memcpy(part, whole, sizeof(uint32_t) * (size_t)dw * dh);
            for (Y = 0; Y < bh; Y++)
                for (X = 0; X < bw; X++)
                    if (X >= sx && X < sx + w && Y >= sy && Y < sy + h)
                        pix[(bottom_up ? bh - 1 - Y : Y) * bw + X] = (uint8_t)rnd();
            modes[mode](row0, stride, bw, bh, pal, part, dw, dh, sx, sy, w, h, &r, scratch);
            modes[mode](row0, stride, bw, bh, pal, whole, dw, dh, 0, 0, bw, bh, &all, scratch);
            for (X = 0; X < dw * dh; X++)
                if (part[X] != whole[X])
                    bad_cover++;
            free(pix);
            free(whole);
            free(part);
            free(scratch);
        }
    }
    check(bad_partial == 0, "partial renders equal the whole render inside their range (200 x 2 modes)");
    check(bad_outside == 0, "partial renders write nothing outside their range (200 x 2 modes)");
    check(bad_cover == 0, "a partial render reaches every pixel its change affects (200 x 2 modes)");
    if (bad_partial || bad_outside)
        printf("     %d pixels differ, %d written outside\n", bad_partial, bad_outside);
    if (bad_cover)
        printf("     %d pixels stale after a partial render\n", bad_cover);
}

static void test_whole_multiples(void)
{
    uint32_t pal[256];
    uint8_t pix[64 * 48];
    static uint32_t dst[192 * 144];
    int f, i, ok;
    core_rect r;
    for (i = 0; i < 256; i++)
        pal[i] = (uint32_t)i * 0x010203u;
    for (i = 0; i < 64 * 48; i++)
        pix[i] = (uint8_t)rnd();
    for (f = 2; f <= 3; f++) {
        int32_t X, Y;
        char what[64];
        core_render_nearest(pix, 64, 64, 48, pal, dst, 64 * f, 48 * f, 0, 0, 64, 48, &r);
        ok = 1;
        for (Y = 0; Y < 48 * f; Y++)
            for (X = 0; X < 64 * f; X++)
                if (dst[Y * 64 * f + X] != pal[pix[(Y / f) * 64 + X / f]])
                    ok = 0;
        snprintf(what, sizeof what, "nearest at %dx replicates every pixel %d x %d", f, f, f);
        check(ok, what);
    }
}

static void test_map_640_to_1387(void)
{
    int32_t X, c, ok_span = 1, ok_claim = 1, ok_scale = 1;
    /* Every destination column's source lies in the span core_dest_span gives that source. */
    for (X = 0; X < 1387; X++) {
        int32_t src = (int32_t)((int64_t)X * 640 / 1387), d0, d1;
        core_dest_span(src, 1, 640, 1387, &d0, &d1);
        if (X < d0 || X >= d1)
            ok_span = 0;
    }
    for (c = 0; c < 640; c++) {
        int32_t d0, d1, s;
        core_dest_span(c, 1, 640, 1387, &d0, &d1);
        /* Each pixel a source column claims shows that column. */
        for (X = d0; X < d1; X++)
            if ((int32_t)((int64_t)X * 640 / 1387) != c)
                ok_claim = 0;
        /* core_scale (floor) lands on the span's first pixel or the one before it. */
        s = core_scale(c, 1387, 640);
        if (s != (int32_t)((int64_t)c * 1387 / 640) || s < d0 - 1 || s >= d1)
            ok_scale = 0;
    }
    check(ok_span, "640 -> 1387: every destination column is inside its source's span");
    check(ok_claim, "640 -> 1387: every span shows only its own source column");
    check(ok_scale, "640 -> 1387: core_scale is floor(v * D / B), at most one pixel before its span");
    check(core_scale(100, 1387, 640) == 216, "core_scale(100, 1387, 640) = 216");
    check(core_scale(-1, 1387, 640) == -3, "core_scale floors a negative coordinate");
    check(core_scale(5, 100, 0) == 5, "core_scale with no buffer size passes through");
}

/* The bar tests' buffer sizes: a 32:9 battle (1792 x 480, as measured in the game) drawn at the
 * 5120 x 1440 client's 5116 x 1370, and a 21:9 one (1200 x 480) at 3440 x 1376. */
#define BAR_BW 1792
#define BAR_BH 480
#define BAR_DW 5116
#define BAR_DH 1370

/* FNV-1a over the bytes of n 32-bit pixels: a fingerprint of a rendered picture. */
static uint32_t fnv(const uint32_t *p, size_t n)
{
    uint32_t h = 2166136261u;
    size_t i;
    int k;
    for (i = 0; i < n; i++)
        for (k = 0; k < 4; k++) {
            h ^= (p[i] >> (8 * k)) & 0xff;
            h *= 16777619u;
        }
    return h;
}

/* A fixed, never-empty palette index for buffer offset i (1..255), the same on every run. */
static uint8_t bar_gen(uint32_t i)
{
    uint32_t x = i * 2654435761u + 0x9e3779b9u;
    x ^= x >> 15;
    x *= 2246822519u;
    x ^= x >> 13;
    return (uint8_t)(1 + x % 255u);
}

/* The bar tests' palette: index 0 black, as the game's battle palette. */
static void bar_palette(uint32_t pal[256])
{
    int i;
    for (i = 0; i < 256; i++)
        pal[i] = ((uint32_t)i * 2654435761u) & 0xffffff;
    pal[CORE_BAR_EMPTY] = 0;
}

/* A bw x bh buffer of bar_gen indices; with `gap`, the columns from CORE_BAR_END on are the
 * empty index on every row, as the game leaves them. */
static uint8_t *bar_buffer(int32_t bw, int32_t bh, int gap)
{
    uint8_t *pix = malloc((size_t)bw * bh);
    int32_t x, y;
    for (y = 0; y < bh; y++)
        for (x = 0; x < bw; x++)
            pix[y * bw + x] = (gap && x >= CORE_BAR_END) ? CORE_BAR_EMPTY : bar_gen((uint32_t)(y * bw + x));
    return pix;
}

/* core_bar_src at the band's edges, the wrap, the rows around the bar, a drawn pixel, a narrow
 * buffer. */
static void test_bar_src(void)
{
    const int32_t B0 = CORE_BAR_END - CORE_BAR_PERIOD; /* 1175, the band's first column */
    check(core_bar_src(1606, 479, 1792, 480, 0) == B0, "bar: column 1606 on the last row samples the band's first column 1175");
    check(core_bar_src(1606, 394, 1792, 480, 0) == B0, "bar: column 1606 on the first bar row (bh - 86) samples 1175");
    check(core_bar_src(1606 + 430, 400, 5120, 480, 0) == 1605, "bar: column 2036 samples the band's last column 1605");
    check(core_bar_src(1606 + 431, 400, 5120, 480, 0) == B0, "bar: column 2037 wraps to 1175 (P = 431)");
    check(core_bar_src(1791, 400, 1792, 480, 0) == B0 + (1791 - 1606) % 431, "bar: the buffer's last column samples 1175 + 185");
    check(core_bar_src(5119, 400, 5120, 480, 0) == B0 + (5119 - 1606) % 431, "bar: column 5119 of a 5120 buffer samples 1175 + 3513 mod 431");
    check(core_bar_src(1605, 400, 1792, 480, 0) == 1605, "bar: the game's own last column 1605 is left alone");
    check(core_bar_src(1606, 393, 1792, 480, 0) == 1606, "bar: the row above the bar (bh - 87) is left alone");
    check(core_bar_src(1606, 480, 1792, 480, 0) == 1606, "bar: a row past the buffer is left alone");
    check(core_bar_src(1700, 400, 1792, 480, 7) == 1700, "bar: a pixel the game drew (index 7) past column 1606 is left alone");
    check(core_bar_src(1606, 400, 1606, 480, 0) == 1606, "bar: a buffer 1606 wide is untouched");
    check(core_bar_src(1000, 400, 1200, 480, 0) == 1000, "bar: a 1200-wide buffer is untouched");
    check(core_bar_src(1606, 1100, 1792, 1186, 0) == B0, "bar: the bar rows follow the buffer's height (bh 1186, row 1100)");
    check(core_bar_src(1606, 1099, 1792, 1186, 0) == 1606, "bar: and the row above them is left alone (bh 1186, row 1099)");
}

/* core_bar_dirty must give (ex, ey, ew, eh), or nothing when `want` is 0. */
static void bar_dirty_is(int32_t bw, int32_t bh, int32_t sx, int32_t sy, int32_t w, int32_t h,
                         int want, int32_t ex, int32_t ey, int32_t ew, int32_t eh)
{
    int32_t a = -7, b = -7, c = -7, d = -7;
    char what[160];
    int r = core_bar_dirty(bw, bh, sx, sy, w, h, &a, &b, &c, &d);
    snprintf(what, sizeof what, "bar: core_bar_dirty(%d, %d, %d, %d, %d, %d) = %d (%d, %d, %d, %d), expected %d (%d, %d, %d, %d)",
             bw, bh, sx, sy, w, h, r, a, b, c, d, want, ex, ey, ew, eh);
    if (want)
        check(r == 1 && a == ex && b == ey && c == ew && d == eh, what);
    else
        check(r == 0 && a == -7 && b == -7 && c == -7 && d == -7, what);
}

/* The bar's extra dirty rectangle ("D4" in the check messages): which rectangles widen, and how. */
static void test_bar_dirty(void)
{
    /* The whole buffer: every bar row, columns 1606..1791. */
    bar_dirty_is(1792, 480, 0, 0, 1792, 480, 1, 1606, 394, 186, 86);
    /* A unit panel's rectangle (columns 157..633) does not reach the band: nothing extra. */
    bar_dirty_is(1792, 480, 157, 394, 477, 86, 0, 0, 0, 0, 0);
    /* The band's first and last columns, on part of the bar rows. */
    bar_dirty_is(1792, 480, 1175, 400, 1, 10, 1, 1606, 400, 186, 10);
    bar_dirty_is(1792, 480, 1605, 470, 1, 50, 1, 1606, 470, 186, 10);
    /* One column left of the band, and wholly past it: nothing extra. */
    bar_dirty_is(1792, 480, 1000, 394, 175, 86, 0, 0, 0, 0, 0);
    bar_dirty_is(1792, 480, 1606, 394, 186, 86, 0, 0, 0, 0, 0);
    /* Rows above the bar only, and a rectangle reaching down into it. */
    bar_dirty_is(1792, 480, 1200, 0, 300, 394, 0, 0, 0, 0, 0);
    bar_dirty_is(1792, 480, 1200, 300, 300, 100, 1, 1606, 394, 186, 6);
    /* A buffer no wider than the bar, an empty rectangle, a rectangle off the buffer. */
    bar_dirty_is(1606, 480, 0, 0, 1606, 480, 0, 0, 0, 0, 0);
    bar_dirty_is(1200, 480, 0, 0, 1200, 480, 0, 0, 0, 0, 0);
    bar_dirty_is(1792, 480, 1200, 400, 0, 10, 0, 0, 0, 0, 0);
    bar_dirty_is(1792, 480, 1200, 480, 10, 10, 0, 0, 0, 0, 0);
    /* A huge rectangle is clipped, not wrapped. */
    bar_dirty_is(5120, 480, -5, -5, 0x7ffffff0, 0x7ffffff0, 1, 1606, 394, 3514, 86);
}

/* The renderers with the bar: unchanged where the bar continuation does not apply, the gap filled where it does. */
static void test_bar_render(void)
{
    /* FNV-1a of each renderer's output before the bar's continuation (csfit_core.c as of 2026-12-02, measured
     * 2026-12-02): 1200 x 480 -> 3440 x 1376, and 1792 x 480 (no empty pixel) -> 5116 x 1370. */
    static const uint32_t before[2][2] = { { 0x9e8b54c0u, 0x0fc8b1c9u }, { 0xa3be8f6au, 0x3c52769du } };
    static const int32_t sizes[2][4] = { { 1200, 480, 3440, 1376 }, { BAR_BW, BAR_BH, BAR_DW, BAR_DH } };
    renderer modes[2] = { nearest, core_render_bilinear };
    const char *names[2] = { "sharp", "smoothed" };
    uint32_t pal[256];
    uint32_t *d = malloc(sizeof(uint32_t) * (size_t)BAR_DW * BAR_DH);
    uint32_t *e = malloc(sizeof(uint32_t) * (size_t)BAR_DW * BAR_DH);
    uint16_t *scratch = malloc(sizeof(uint16_t) * CORE_SCRATCH_PER_COL * (size_t)BAR_DW);
    char what[160];
    int s, m;
    core_rect r;
    bar_palette(pal);
    /* Byte-identical to before: a 1200-wide buffer, and a 1792-wide one the game drew everywhere. */
    {
        uint32_t pal_old[256];
        int i;
        for (i = 0; i < 256; i++)
            pal_old[i] = ((uint32_t)i * 2654435761u) & 0xffffff;
        for (s = 0; s < 2; s++) {
            int32_t bw = sizes[s][0], bh = sizes[s][1], dw = sizes[s][2], dh = sizes[s][3];
            uint8_t *pix = bar_buffer(bw, bh, 0);
            for (m = 0; m < 2; m++) {
                modes[m](pix, bw, bw, bh, pal_old, d, dw, dh, 0, 0, bw, bh, &r, scratch);
                snprintf(what, sizeof what, "bar: %s, %d x %d -> %d x %d is byte-identical to before 2026-12-02", names[m], bw, bh, dw, dh);
                check(fnv(d, (size_t)dw * dh) == before[s][m], what);
            }
            free(pix);
        }
    }
    /* The gap: 1792 x 480 with the empty index from column 1606 on, on every row. */
    {
        uint8_t *pix = bar_buffer(BAR_BW, BAR_BH, 1);
        uint8_t *filled = bar_buffer(BAR_BW, BAR_BH, 1);
        int32_t x, y, X, Y, bad_fill = 0, bad_above = 0;
        /* The same buffer with the continuation written into it by hand: bar rows only. */
        for (y = BAR_BH - CORE_BAR_ROWS; y < BAR_BH; y++)
            for (x = CORE_BAR_END; x < BAR_BW; x++)
                filled[y * BAR_BW + x] = pix[y * BAR_BW + CORE_BAR_END - CORE_BAR_PERIOD + (x - CORE_BAR_END) % CORE_BAR_PERIOD];
        /* Sharp: every destination pixel past the bar's end shows the band's colour on a bar row
         * (the negative control: without the bar continuation these are black) and stays black above the bar. */
        core_render_nearest(pix, BAR_BW, BAR_BW, BAR_BH, pal, d, BAR_DW, BAR_DH, 0, 0, BAR_BW, BAR_BH, &r);
        for (Y = 0; Y < BAR_DH; Y++) {
            int32_t row = (int32_t)((int64_t)Y * BAR_BH / BAR_DH);
            for (X = 0; X < BAR_DW; X++) {
                int32_t col = (int32_t)((int64_t)X * BAR_BW / BAR_DW);
                if (col < CORE_BAR_END)
                    continue;
                if (row >= BAR_BH - CORE_BAR_ROWS) {
                    if (d[Y * BAR_DW + X] != pal[filled[row * BAR_BW + col]])
                        bad_fill++;
                } else if (d[Y * BAR_DW + X] != 0)
                    bad_above++;
            }
        }
        check(bad_fill == 0, "bar: sharp, 1792 x 480: the gap renders the band's colours");
        check(bad_above == 0, "bar: sharp, 1792 x 480: empty columns above the bar stay black");
        if (bad_fill || bad_above)
            printf("     %d gap pixels not the band's colour, %d lit above the bar\n", bad_fill, bad_above);
        /* Both looks: the gap renders exactly as the buffer with the continuation drawn in. */
        for (m = 0; m < 2; m++) {
            modes[m](pix, BAR_BW, BAR_BW, BAR_BH, pal, d, BAR_DW, BAR_DH, 0, 0, BAR_BW, BAR_BH, &r, scratch);
            modes[m](filled, BAR_BW, BAR_BW, BAR_BH, pal, e, BAR_DW, BAR_DH, 0, 0, BAR_BW, BAR_BH, &r, scratch);
            snprintf(what, sizeof what, "bar: %s, 1792 x 480: the gap renders as the band continued by hand", names[m]);
            check(memcmp(d, e, sizeof(uint32_t) * (size_t)BAR_DW * BAR_DH) == 0, what);
        }
        free(pix);
        free(filled);
    }
    /* The bar's extra dirty rectangle: change part of the band, render the dirty rectangle and core_bar_dirty's rectangle over
     * the old picture: it equals a whole render of the changed buffer. Without the extra
     * rectangle it would not (so the extra rectangle is needed). */
    for (m = 0; m < 2; m++) {
        uint8_t *pix = bar_buffer(BAR_BW, BAR_BH, 1);
        int32_t x, y, ex, ey, ew, eh, sx = 1300, sy = 420, w = 40, h = 12, stale;
        uint32_t *f = malloc(sizeof(uint32_t) * (size_t)BAR_DW * BAR_DH);
        modes[m](pix, BAR_BW, BAR_BW, BAR_BH, pal, d, BAR_DW, BAR_DH, 0, 0, BAR_BW, BAR_BH, &r, scratch);
        memcpy(f, d, sizeof(uint32_t) * (size_t)BAR_DW * BAR_DH);
        for (y = sy; y < sy + h; y++)
            for (x = sx; x < sx + w; x++)
                pix[y * BAR_BW + x] = (uint8_t)(1 + (pix[y * BAR_BW + x] + 77) % 255);
        modes[m](pix, BAR_BW, BAR_BW, BAR_BH, pal, d, BAR_DW, BAR_DH, sx, sy, w, h, &r, scratch);
        modes[m](pix, BAR_BW, BAR_BW, BAR_BH, pal, f, BAR_DW, BAR_DH, sx, sy, w, h, &r, scratch);
        snprintf(what, sizeof what, "bar: %s: a band change widens the dirty rectangle (D4)", names[m]);
        check(core_bar_dirty(BAR_BW, BAR_BH, sx, sy, w, h, &ex, &ey, &ew, &eh) == 1, what);
        modes[m](pix, BAR_BW, BAR_BW, BAR_BH, pal, d, BAR_DW, BAR_DH, ex, ey, ew, eh, &r, scratch);
        modes[m](pix, BAR_BW, BAR_BW, BAR_BH, pal, e, BAR_DW, BAR_DH, 0, 0, BAR_BW, BAR_BH, &r, scratch);
        snprintf(what, sizeof what, "bar: %s: after a band change, the dirty and D4 rectangles equal a whole render", names[m]);
        check(memcmp(d, e, sizeof(uint32_t) * (size_t)BAR_DW * BAR_DH) == 0, what);
        stale = memcmp(f, e, sizeof(uint32_t) * (size_t)BAR_DW * BAR_DH) != 0;
        snprintf(what, sizeof what, "bar: %s: the dirty rectangle alone leaves the continuation stale", names[m]);
        check(stale, what);
        free(pix);
        free(f);
    }
    free(d);
    free(e);
    free(scratch);
}

/*
 * The tall battle's left column. The tests use a generated 640-wide buffer,
 * never the game's art: core_col_expect is set to the FNV-1a of the generated end piece, as the
 * DLL's CORE_COL_PIECE_FNV is that of the game's.
 */
#define COL_BW 640
#define COL_DW 1076

/* A 640 x bh buffer of bar_gen indices with the columns 0..147 empty from row 1023 down, as the
 * game leaves them, except two pixels the game "drew" there (index 9 at (10, 1030), index 7 at
 * (60, bh - 3)) when bh > 1040. */
static uint8_t *col_buffer(int32_t bh)
{
    uint8_t *p = malloc((size_t)COL_BW * bh);
    int32_t x, y;
    for (y = 0; y < bh; y++)
        for (x = 0; x < COL_BW; x++)
            p[y * COL_BW + x] = (y >= CORE_COL_END && x < CORE_COL_W) ? CORE_COL_EMPTY : bar_gen((uint32_t)(y * COL_BW + x) + 7u);
    if (bh > 1040) {
        p[1030 * COL_BW + 10] = 9;
        p[(bh - 3) * COL_BW + 60] = 7;
    }
    return p;
}

/* FNV-1a of rows 1012..1022, columns 0..147 of a 640-wide buffer: the end piece's fingerprint. */
static uint32_t col_piece_fnv(const uint8_t *p)
{
    uint32_t h = 2166136261u;
    int32_t x, y;
    for (y = CORE_COL_TOP; y < CORE_COL_END; y++)
        for (x = 0; x < CORE_COL_W; x++) {
            h ^= p[y * COL_BW + x];
            h *= 16777619u;
        }
    return h;
}

/* The left-column end piece ("D7" in the check messages) written out by hand on a copy of the
 * buffer: the end piece (rows 1012..1022; in rows 1012..1015 only columns 0..19 and 130..147)
 * shown on the last rows, plain colours (65, the border 63 in columns 141..145, 67 in column 147)
 * between, the hex strokes and anything drawn below the column left alone. */
static uint8_t *col_by_hand(const uint8_t *pix, int32_t bh)
{
    uint8_t *out = malloc((size_t)COL_BW * bh);
    int32_t x, y, d = bh - 1023;
    memcpy(out, pix, (size_t)COL_BW * bh);
    for (y = 1012; y < bh; y++)
        for (x = 0; x < 148; x++) {
            int32_t r = y - d;
            int here = y <= 1022 && (y >= 1016 || x < 20 || x >= 130);
            int moved = r >= 1012 && r <= 1022 && (r >= 1016 || x < 20 || x >= 130);
            if (y <= 1022 ? !here : pix[y * COL_BW + x] != 0)
                continue;
            out[y * COL_BW + x] = moved ? pix[r * COL_BW + x] : (x >= 141 && x <= 145) ? 63 : x == 147 ? 67 : 65;
        }
    return out;
}

/* core_col_src and core_col_fill at the region's edges. */
static void test_col_src(void)
{
    check(core_col_src(10, 1101, 1102, 0) == 1022, "col: the last row of a 1102-row buffer shows the piece's last row 1022");
    check(core_col_src(10, 1091, 1102, 0) == 1012, "col: row bh - 11 shows the piece's first row 1012 (bracket column 10)");
    check(core_col_src(135, 1091, 1102, 0) == 1012, "col: row bh - 11 shows row 1012 in the right bracket's column 135");
    check(core_col_src(50, 1091, 1102, 0) == -1, "col: row bh - 11 is plain in a hex-stroke column (50)");
    check(core_col_src(50, 1095, 1102, 0) == 1016, "col: row bh - 7 shows row 1016 in every column (50)");
    check(core_col_src(10, 1090, 1102, 0) == -1, "col: the row above the moved piece is plain");
    check(core_col_src(10, 1023, 1102, 0) == -1, "col: the first empty row 1023 is plain");
    check(core_col_src(10, 1023, 1102, 5) == 1023, "col: a pixel the game drew below the column (index 5) is left alone");
    check(core_col_src(10, 1012, 1102, 33) == -1, "col: the piece's own row 1012 is plain at its old place (column 10)");
    check(core_col_src(50, 1012, 1102, 33) == 1012, "col: a hex stroke in row 1012 (column 50) stays");
    check(core_col_src(50, 1016, 1102, 33) == -1, "col: row 1016 is plain at its old place in every column (50)");
    check(core_col_src(10, 1011, 1102, 33) == 1011, "col: the row above the piece (1011) is left alone");
    check(core_col_src(148, 1050, 1102, 0) == 1050, "col: column 148, past the column, is left alone");
    check(core_col_src(10, 1022, 1023, 33) == 1022, "col: a 1023-row buffer is untouched");
    check(core_col_src(10, 1102, 1102, 0) == 1102, "col: a row past the buffer is left alone");
    check(core_col_src(10, 1029, 1030, 0) == 1022, "col: bh 1030: the last row shows row 1022");
    check(core_col_src(10, 1019, 1030, 77) == 1012, "col: bh 1030: row 1019 (in the piece) shows row 1012 (overlap)");
    check(core_col_src(50, 1019, 1030, 77) == -1, "col: bh 1030: row 1019 in a hex-stroke column is plain");
    check(core_col_src(50, 1014, 1030, 77) == 1014, "col: bh 1030: the hex stroke in row 1014 stays");
    check(core_col_src(147, 1199, 1200, 0) == 1022, "col: bh 1200: the last row of column 147 shows row 1022");
    check(core_col_src(143, 1100, 1200, 0) == -1, "col: bh 1200: the border column 143 is plain in the gap");
    check(core_col_fill(0) == 65 && core_col_fill(140) == 65 && core_col_fill(146) == 65,
          "col: the plain colour is index 65 in the column's body (0, 140, 146)");
    check(core_col_fill(141) == 63 && core_col_fill(145) == 63, "col: the border line 141..145 is index 63");
    check(core_col_fill(147) == 67, "col: the edge column 147 is index 67");
}

/* core_col_active on the generated buffer, a changed piece, short and narrow buffers. */
static void test_col_active(void)
{
    uint8_t *p = col_buffer(1102);
    check(core_col_expect == CORE_COL_PIECE_FNV, "col: the DLL's end piece fingerprint is the measured 0x0824beeb");
    core_col_expect = col_piece_fnv(p);
    check(core_col_active(p, COL_BW, COL_BW, 1102) == 1, "col: a 1102-row buffer holding the end piece is active");
    p[1020 * COL_BW + 77] ^= 1;
    check(core_col_active(p, COL_BW, COL_BW, 1102) == 0, "col: one changed pixel of the piece turns it off");
    p[1020 * COL_BW + 77] ^= 1;
    check(core_col_active(p, COL_BW, COL_BW, 1023) == 0, "col: a 1023-row buffer is never active");
    check(core_col_active(p, COL_BW, 100, 1102) == 0, "col: a buffer narrower than the column is never active");
    /* A bottom-up layout: row 0 last in memory, a negative stride. */
    {
        uint8_t *q = malloc((size_t)COL_BW * 1102);
        int32_t y;
        for (y = 0; y < 1102; y++)
            memcpy(q + (size_t)(1101 - y) * COL_BW, p + (size_t)y * COL_BW, COL_BW);
        check(core_col_active(q + (size_t)1101 * COL_BW, -COL_BW, COL_BW, 1102) == 1, "col: a bottom-up buffer is read the same");
        free(q);
    }
    free(p);
}

/* core_col_dirty must give (ex, ey, ew, eh), or nothing when `want` is 0. */
static void col_dirty_is(int32_t bw, int32_t bh, int32_t sx, int32_t sy, int32_t w, int32_t h,
                         int want, int32_t ex, int32_t ey, int32_t ew, int32_t eh)
{
    int32_t a = -7, b = -7, c = -7, d = -7;
    char what[160];
    int r = core_col_dirty(bw, bh, sx, sy, w, h, &a, &b, &c, &d);
    snprintf(what, sizeof what, "col: core_col_dirty(%d, %d, %d, %d, %d, %d) = %d (%d, %d, %d, %d), expected %d (%d, %d, %d, %d)",
             bw, bh, sx, sy, w, h, r, a, b, c, d, want, ex, ey, ew, eh);
    if (want)
        check(r == 1 && a == ex && b == ey && c == ew && d == eh, what);
    else
        check(r == 0 && a == -7 && b == -7 && c == -7 && d == -7, what);
}

static void test_col_dirty(void)
{
    col_dirty_is(640, 1102, 0, 0, 640, 1102, 1, 0, 1012, 148, 90);
    col_dirty_is(640, 1102, 0, 0, 148, 1012, 0, 0, 0, 0, 0);
    col_dirty_is(640, 1102, 0, 1011, 10, 1, 0, 0, 0, 0, 0);
    col_dirty_is(640, 1102, 0, 1011, 10, 2, 1, 0, 1012, 148, 90);
    col_dirty_is(640, 1102, 147, 1050, 1, 1, 1, 0, 1012, 148, 90);
    col_dirty_is(640, 1102, 148, 1050, 100, 10, 0, 0, 0, 0, 0);
    col_dirty_is(640, 1200, 0, 1199, 1, 1, 1, 0, 1012, 148, 188);
    col_dirty_is(640, 1023, 0, 0, 640, 1023, 0, 0, 0, 0, 0);
    col_dirty_is(100, 1102, 0, 0, 100, 1102, 0, 0, 0, 0, 0);
    col_dirty_is(640, 1102, 0, 1050, 0, 10, 0, 0, 0, 0, 0);
    col_dirty_is(640, 1102, -5, -5, 0x7ffffff0, 0x7ffffff0, 1, 0, 1012, 148, 90);
}

/* The renderers with the column end: unchanged where the left-column end piece does not apply, the piece moved where it
 * does, and kept fresh by core_col_dirty. */
static void test_col_render(void)
{
    /* FNV-1a of each renderer's output before the left column's end (csfit_core.c as of 2026-12-02, measured
     * 2026-12-02 with this file's col_buffer): 640 x 1023 -> 1076 x 1720, 640 x 1102 -> 1076 x 1851. */
    static const uint32_t before[2][2] = { { 0xf885997bu, 0xdd44f40au }, { 0xfe2e5076u, 0x2480af13u } };
    static const int32_t sizes[2][2] = { { 1023, 1720 }, { 1102, 1851 } };
    renderer modes[2] = { nearest, core_render_bilinear };
    const char *names[2] = { "sharp", "smoothed" };
    uint32_t pal[256];
    uint32_t *d = malloc(sizeof(uint32_t) * (size_t)COL_DW * 1851);
    uint32_t *e = malloc(sizeof(uint32_t) * (size_t)COL_DW * 1851);
    uint16_t *scratch = malloc(sizeof(uint16_t) * CORE_SCRATCH_PER_COL * (size_t)COL_DW);
    const size_t n = (size_t)COL_DW * 1851;
    char what[160];
    int s, m;
    core_rect r;
    bar_palette(pal);
    /* Byte-identical to before: 1023 rows (never active), and 1102 rows whose piece is not the
     * expected one (the real game's fingerprint, which the generated buffer does not match). */
    for (s = 0; s < 2; s++) {
        int32_t bh = sizes[s][0], dh = sizes[s][1];
        uint8_t *pix = col_buffer(bh);
        core_col_expect = s == 0 ? col_piece_fnv(pix) : CORE_COL_PIECE_FNV;
        for (m = 0; m < 2; m++) {
            modes[m](pix, COL_BW, COL_BW, bh, pal, d, COL_DW, dh, 0, 0, COL_BW, bh, &r, scratch);
            snprintf(what, sizeof what, "col: %s, 640 x %d -> 1076 x %d is byte-identical to before D7", names[m], bh, dh);
            check(fnv(d, (size_t)COL_DW * dh) == before[s][m], what);
        }
        free(pix);
    }
    /* Active: 640 x 1102, the generated piece expected. */
    {
        uint8_t *pix = col_buffer(1102);
        uint8_t *hand = col_by_hand(pix, 1102);
        int32_t X, Y, black = 0, drawn = 0;
        core_col_expect = col_piece_fnv(pix);
        /* Sharp: nothing under the column renders black (index 0); the two drawn pixels show. */
        core_render_nearest(pix, COL_BW, COL_BW, 1102, pal, d, COL_DW, 1851, 0, 0, COL_BW, 1102, &r);
        for (Y = 0; Y < 1851; Y++) {
            int32_t row = (int32_t)((int64_t)Y * 1102 / 1851);
            for (X = 0; X < COL_DW; X++) {
                int32_t col = (int32_t)((int64_t)X * COL_BW / COL_DW);
                if (col >= CORE_COL_W || row < CORE_COL_END)
                    continue;
                if ((col == 10 && row == 1030) || (col == 60 && row == 1099))
                    drawn += d[Y * COL_DW + X] == pal[pix[row * COL_BW + col]];
                else
                    black += d[Y * COL_DW + X] == 0;
            }
        }
        check(black == 0, "col: sharp, 640 x 1102: nothing under the column renders black");
        check(drawn > 0, "col: sharp, 640 x 1102: the pixels the game drew under the column still show");
        if (black)
            printf("     %d destination pixels under the column black\n", black);
        /* Both looks: exactly the buffer with the left-column end piece written in by hand. */
        for (m = 0; m < 2; m++) {
            modes[m](pix, COL_BW, COL_BW, 1102, pal, d, COL_DW, 1851, 0, 0, COL_BW, 1102, &r, scratch);
            modes[m](hand, COL_BW, COL_BW, 1102, pal, e, COL_DW, 1851, 0, 0, COL_BW, 1102, &r, scratch);
            snprintf(what, sizeof what, "col: %s, 640 x 1102: renders as the end piece moved by hand", names[m]);
            check(memcmp(d, e, sizeof(uint32_t) * n) == 0, what);
        }
        free(hand);
        free(pix);
    }
    /* Dirty: the game draws the end piece over a frame that lacked it. Rendering the piece's
     * dirty rectangle and core_col_dirty's rectangle equals a whole render; the dirty rectangle
     * alone leaves the bottom stale. */
    for (m = 0; m < 2; m++) {
        uint8_t *pix = col_buffer(1102);
        uint8_t *saved = malloc((size_t)COL_BW * 11);
        uint32_t *f = malloc(sizeof(uint32_t) * n);
        int32_t y, ex, ey, ew, eh;
        core_col_expect = col_piece_fnv(pix);
        memcpy(saved, pix + (size_t)CORE_COL_TOP * COL_BW, (size_t)COL_BW * 11);
        for (y = CORE_COL_TOP; y < CORE_COL_END; y++)
            memset(pix + (size_t)y * COL_BW, 3, CORE_COL_W);
        modes[m](pix, COL_BW, COL_BW, 1102, pal, d, COL_DW, 1851, 0, 0, COL_BW, 1102, &r, scratch);
        memcpy(f, d, sizeof(uint32_t) * n);
        memcpy(pix + (size_t)CORE_COL_TOP * COL_BW, saved, (size_t)COL_BW * 11);
        modes[m](pix, COL_BW, COL_BW, 1102, pal, d, COL_DW, 1851, 0, CORE_COL_TOP, CORE_COL_W, 11, &r, scratch);
        modes[m](pix, COL_BW, COL_BW, 1102, pal, f, COL_DW, 1851, 0, CORE_COL_TOP, CORE_COL_W, 11, &r, scratch);
        snprintf(what, sizeof what, "col: %s: a change to the piece widens the dirty rectangle (D7)", names[m]);
        check(core_col_dirty(COL_BW, 1102, 0, CORE_COL_TOP, CORE_COL_W, 11, &ex, &ey, &ew, &eh) == 1, what);
        modes[m](pix, COL_BW, COL_BW, 1102, pal, d, COL_DW, 1851, ex, ey, ew, eh, &r, scratch);
        modes[m](pix, COL_BW, COL_BW, 1102, pal, e, COL_DW, 1851, 0, 0, COL_BW, 1102, &r, scratch);
        snprintf(what, sizeof what, "col: %s: after the piece is drawn, the dirty and D7 rectangles equal a whole render", names[m]);
        check(memcmp(d, e, sizeof(uint32_t) * n) == 0, what);
        snprintf(what, sizeof what, "col: %s: the dirty rectangle alone leaves the column's bottom stale", names[m]);
        check(memcmp(f, e, sizeof(uint32_t) * n) != 0, what);
        free(f);
        free(saved);
        free(pix);
    }
    core_col_expect = CORE_COL_PIECE_FNV;
    free(d);
    free(e);
    free(scratch);
}

/* Seconds since an arbitrary start. */
static double now(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec + (double)t.tv_nsec / 1e9;
}

static void test_timing(void)
{
    const int32_t bw = 640, bh = 480, dw = 3840, dh = 2160;
    uint32_t pal[256];
    uint8_t *pix = malloc((size_t)bw * bh);
    uint32_t *dst = malloc(sizeof(uint32_t) * (size_t)dw * dh);
    uint16_t *scratch = malloc(sizeof(uint16_t) * CORE_SCRATCH_PER_COL * (size_t)dw);
    core_rect r;
    double t0, t1, t2;
    int i;
    for (i = 0; i < 256; i++)
        pal[i] = rnd() & 0xffffff;
    for (i = 0; i < bw * bh; i++)
        pix[i] = (uint8_t)rnd();
    t0 = now();
    core_render_nearest(pix, bw, bw, bh, pal, dst, dw, dh, 0, 0, bw, bh, &r);
    t1 = now();
    core_render_bilinear(pix, bw, bw, bh, pal, dst, dw, dh, 0, 0, bw, bh, &r, scratch);
    t2 = now();
    printf("timing: one 3840 x 2160 frame from 640 x 480: sharp %.1f ms, smoothed %.1f ms (host, not asserted)\n",
           (t1 - t0) * 1000, (t2 - t1) * 1000);
    free(pix);
    free(dst);
    free(scratch);
}

/*
 * print_grid - for tools/fit-agree-test.sh, which checks that tools/fit-measure.py's copy of the
 * fit sizing arithmetic agrees with this core. Prints, one case per line, plain integers:
 *   size CW AH BW BH                    core_size over a grid of clients (and the guard sizes)
 *   place CW AH BW BH DX DY DW DH S     core_place of that client's own buffer, and of the
 *                                       640 x 480 menu, wherever core_place writes its outputs
 *   span V B D D0 D1                    core_dest_span(V, 1, B, D), the fit sizing map of one pixel,
 *                                       for every V below B, B 640 and 480, over a set of D
 * The grid is fixed, so the output is the same on every run.
 */
static void print_grid(void)
{
    static const int32_t edges[] = {-1, 0, 1, 2, 3, 479, 480, 481, 639, 640, 641, 1199, 1200, 1201,
                                    5119, 5120, 5121, 7680, 20000};
    const int n_edges = (int)(sizeof edges / sizeof edges[0]);
    int32_t cws[200], ahs[200];
    int n_cw = 0, n_ah = 0;

    for (int i = 0; i < n_edges; i++) {
        cws[n_cw++] = edges[i];
        ahs[n_ah++] = edges[i];
    }
    for (int32_t v = 200; v <= 5200; v += 53)
        cws[n_cw++] = v;
    for (int32_t v = 150; v <= 2600; v += 47)
        ahs[n_ah++] = v;

    for (int i = 0; i < n_cw; i++) {
        for (int j = 0; j < n_ah; j++) {
            int32_t cw = cws[i], ah = ahs[j], bw, bh, dx, dy, dw, dh, sc;
            core_size(cw, ah, &bw, &bh);
            printf("size %d %d %d %d\n", cw, ah, bw, bh);
            if (core_place(cw, ah, bw, bh, &dx, &dy, &dw, &dh, &sc))
                printf("place %d %d %d %d %d %d %d %d %d\n", cw, ah, bw, bh, dx, dy, dw, dh, sc);
            if (core_place(cw, ah, 640, 480, &dx, &dy, &dw, &dh, &sc))
                printf("place %d %d 640 480 %d %d %d %d %d\n", cw, ah, dx, dy, dw, dh, sc);
        }
    }
    for (int32_t d = 1; d <= 5200; d += d < 700 ? 7 : 131) {
        for (int32_t v = 0; v < 640; v++) {
            int32_t d0, d1;
            core_dest_span(v, 1, 640, d, &d0, &d1);
            printf("span %d 640 %d %d %d\n", v, d, d0, d1);
            if (v < 480) {
                core_dest_span(v, 1, 480, d, &d0, &d1);
                printf("span %d 480 %d %d %d\n", v, d, d0, d1);
            }
        }
    }
}

/* With --grid, print the agreement grid (above) and run no checks; otherwise run every check. */
int main(int argc, char **argv)
{
    if (argc == 2 && strcmp(argv[1], "--grid") == 0) {
        print_grid();
        return 0;
    }
    test_sizes();
    test_snap();
    test_exactness();
    test_whole_multiples();
    test_map_640_to_1387();
    test_bar_src();
    test_bar_dirty();
    test_bar_render();
    test_col_src();
    test_col_active();
    test_col_dirty();
    test_col_render();
    test_timing();
    printf("%d checks, %d failed\n", checks, failures);
    return failures ? 1 : 0;
}
