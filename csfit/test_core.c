/*
 * test_core.c - host unit tests of csfit_core.c (design leg 14, D8 "Host unit tests of the
 * core"). Built and run by tools/csfit-test.sh with the host gcc; prints one line per check and
 * exits non-zero when any fails. Expected sizes are written out by hand from the D2 formulas
 * (the working is in the comment beside each).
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

int main(void)
{
    test_sizes();
    test_snap();
    test_exactness();
    test_whole_multiples();
    test_map_640_to_1387();
    test_timing();
    printf("%d checks, %d failed\n", checks, failures);
    return failures ? 1 : 0;
}
