#!/usr/bin/env bash
# cross-check.sh - prove the launcher's audio pieces build and work, from Linux.
#
#   (a) cross-builds the launcher for Windows (cargo, x86_64-pc-windows-gnu, release) and prints
#       the size of CyberStormRevival.exe;
#   (b) builds a host-side (Linux, gcc) test of src/wav2ogg.c against the SAME vendored libogg
#       and libvorbis sources build.rs compiles, encodes 2 seconds of a 440 Hz stereo sine to
#       /tmp/wav2ogg-test.ogg, and checks it: starts with "OggS", contains "vorbis", has at
#       least 3 Ogg pages (walked by their headers, not by searching), and the identification
#       header on the first page declares 2 channels and 44100 Hz. It then decodes the file
#       back with the vendored vorbisfile and checks the length (88200 frames) and the pitch
#       (zero crossings give 440 Hz within 1%), so the audio itself is checked, not only the
#       container;
#   (c) runs the CD table-of-contents and WAV-header unit tests in src/cdrom.rs on the host
#       (main.rs only declares `cdrom` on Windows, so `cargo test` on Linux skips it): the
#       module is compiled standalone with rustc --test together with src/error.rs.
#
# Usage:  tools/cross-check.sh            (all three)
#         SKIP_WINDOWS=1 tools/cross-check.sh   (skip (a))
# Needs:  ~/.cargo/bin (rustc, cargo with the x86_64-pc-windows-gnu target), gcc, mingw-w64.
# Exit status is non-zero on the first failed check.

set -euo pipefail

CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
WORK="$(mktemp -d /tmp/cross-check.XXXXXX)"
trap 'rm -rf "$WORK"' EXIT
OUT_OGG=/tmp/wav2ogg-test.ogg

# The source lists must match build.rs (OGG_SOURCES, VORBIS_SOURCES).
OGG_SOURCES="bitwise.c framing.c"
VORBIS_SOURCES="mdct.c smallft.c block.c envelope.c window.c lsp.c lpc.c analysis.c synthesis.c
psy.c info.c floor1.c floor0.c res0.c mapping0.c registry.c codebook.c sharedbook.c lookup.c
bitrate.c vorbisenc.c"

# ---------------------------------------------------------------- (a) Windows build
if [ "${SKIP_WINDOWS:-0}" != 1 ]; then
    echo "== (a) cargo build --release --target x86_64-pc-windows-gnu"
    (cd "$CRATE" && cargo build --release --target x86_64-pc-windows-gnu)
    EXE="$CRATE/target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe"
    echo "CyberStormRevival.exe: $(stat -c %s "$EXE") bytes"
fi

# ---------------------------------------------------------------- (b) host encoder test
echo "== (b) host test of src/wav2ogg.c"
mkdir -p "$WORK/include/ogg"
# libogg's configure-generated header, for Linux (glibc has stdint.h).
cat > "$WORK/include/ogg/config_types.h" <<'EOF'
#ifndef __CONFIG_TYPES_H__
#define __CONFIG_TYPES_H__
#include <stdint.h>
typedef int16_t ogg_int16_t;
typedef uint16_t ogg_uint16_t;
typedef int32_t ogg_int32_t;
typedef uint32_t ogg_uint32_t;
typedef int64_t ogg_int64_t;
typedef uint64_t ogg_uint64_t;
#endif
EOF

cat > "$WORK/test.c" <<'EOF'
/* Host test for wav2ogg_encode: encode a 440 Hz sine, check the container, decode it back. */
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <vorbis/vorbisfile.h>

int wav2ogg_encode(const int16_t *pcm, size_t frames, int channels, long rate, float quality,
                   int (*write)(const void *, size_t, void *), void *ctx);

struct buf { unsigned char *p; size_t n, cap; };

static int append(const void *d, size_t n, void *ctx)
{
    struct buf *b = ctx;
    if (b->n + n > b->cap) {
        b->cap = (b->n + n) * 2;
        b->p = realloc(b->p, b->cap);
        if (!b->p) return 1;
    }
    memcpy(b->p + b->n, d, n);
    b->n += n;
    return 0;
}

static int fail(const char *what) { fprintf(stderr, "FAIL: %s\n", what); return 1; }

static uint32_t le32(const unsigned char *p) { return p[0] | p[1] << 8 | p[2] << 16 | (uint32_t)p[3] << 24; }

int main(int argc, char **argv)
{
    const long rate = 44100;
    const size_t frames = 2 * rate;
    int16_t *pcm = malloc(frames * 2 * sizeof *pcm);
    struct buf b = {0};
    size_t i, off = 0;
    int pages = 0;
    FILE *f;

    for (i = 0; i < frames; i++)
        pcm[2 * i] = pcm[2 * i + 1] = (int16_t)(12000.0 * sin(2 * M_PI * 440.0 * i / rate));
    if (wav2ogg_encode(pcm, frames, 2, rate, 0.5f, append, &b) != 0) return fail("encode returned non-zero");
    f = fopen(argv[1], "wb");
    if (!f || fwrite(b.p, 1, b.n, f) != b.n) return fail("write output");
    fclose(f);
    printf("encoded %zu frames to %zu bytes: %s\n", frames, b.n, argv[1]);

    if (b.n < 4 || memcmp(b.p, "OggS", 4) != 0) return fail("does not start with OggS");
    if (!memmem(b.p, b.n, "vorbis", 6)) return fail("no \"vorbis\" in the file");

    /* Walk the pages by their headers: 27 bytes, then a segment table whose lacing values sum
       to the body length. */
    while (off + 27 <= b.n) {
        const unsigned char *h = b.p + off;
        size_t nseg, body = 0, k;
        if (memcmp(h, "OggS", 4) != 0) return fail("page sync lost");
        nseg = h[26];
        if (off + 27 + nseg > b.n) return fail("truncated segment table");
        for (k = 0; k < nseg; k++) body += h[27 + k];
        if (pages == 0) {
            /* First page holds the identification header alone: packet type 1, "vorbis",
               u32 version, u8 channels, u32 rate. */
            const unsigned char *p = h + 27 + nseg;
            if (!(h[5] & 0x02)) return fail("first page lacks beginning-of-stream flag");
            if (p[0] != 1 || memcmp(p + 1, "vorbis", 6) != 0) return fail("first packet is not a Vorbis identification header");
            printf("identification header: version %u, channels %u, rate %u\n", le32(p + 7), p[11], le32(p + 12));
            if (le32(p + 7) != 0) return fail("vorbis version is not 0");
            if (p[11] != 2) return fail("channels != 2");
            if (le32(p + 12) != 44100) return fail("rate != 44100");
        }
        off += 27 + nseg + body;
        pages++;
        if (h[5] & 0x04) break; /* end of stream */
    }
    if (off != b.n) return fail("bytes after the last page, or a truncated page");
    printf("ogg pages: %d\n", pages);
    if (pages < 3) return fail("fewer than 3 Ogg pages");

    /* Decode it back. */
    {
        OggVorbis_File vf;
        char out[4096];
        int sect, prev = 0, have_prev = 0;
        long n, total = 0, crossings = 0;
        double hz;
        if (ov_fopen(argv[1], &vf) != 0) return fail("vorbisfile cannot open the output");
        if (ov_info(&vf, -1)->channels != 2 || ov_info(&vf, -1)->rate != 44100) return fail("decoder sees wrong format");
        while ((n = ov_read(&vf, out, sizeof out, 0, 2, 1, &sect)) > 0) {
            long k;
            for (k = 0; k + 3 < n; k += 4) {
                int s = (int16_t)((out[k] & 0xff) | (out[k + 1] << 8));
                if (have_prev && ((prev < 0) != (s < 0))) crossings++;
                prev = s; have_prev = 1;
                total++;
            }
        }
        if (n < 0) return fail("decode error");
        ov_clear(&vf);
        hz = crossings / 2.0 / ((double)total / rate);
        printf("decoded %ld frames, %.1f Hz by zero crossings\n", total, hz);
        if (total != (long)frames) return fail("decoded length differs from input");
        if (fabs(hz - 440.0) > 4.4) return fail("pitch is not 440 Hz within 1%");
    }
    printf("PASS\n");
    free(pcm);
    free(b.p);
    return 0;
}
EOF

SRCS=""
for s in $OGG_SOURCES; do SRCS="$SRCS $CRATE/vendor/libogg/src/$s"; done
for s in $VORBIS_SOURCES vorbisfile.c; do SRCS="$SRCS $CRATE/vendor/libvorbis/lib/$s"; done
# Vendored Xiph code is compiled with warnings off (as build.rs does); our shim and the test
# are compiled separately with warnings as errors.
(cd "$WORK" && gcc -O2 -w -DHAVE_ALLOCA_H -I"$CRATE/vendor/libogg/include" -I"$WORK/include" \
    -I"$CRATE/vendor/libvorbis/include" -I"$CRATE/vendor/libvorbis/lib" -c $SRCS)
gcc -O2 -Wall -Wextra -Werror -D_GNU_SOURCE -I"$CRATE/vendor/libogg/include" -I"$WORK/include" \
    -I"$CRATE/vendor/libvorbis/include" -c "$CRATE/src/wav2ogg.c" -o "$WORK/wav2ogg.o"
gcc -O2 -Wall -Werror -D_GNU_SOURCE -DOV_EXCLUDE_STATIC_CALLBACKS -I"$CRATE/vendor/libogg/include" -I"$WORK/include" \
    -I"$CRATE/vendor/libvorbis/include" -c "$WORK/test.c" -o "$WORK/test.o"
gcc -o "$WORK/wav2ogg-test" "$WORK"/*.o -lm
"$WORK/wav2ogg-test" "$OUT_OGG"

# ---------------------------------------------------------------- (c) cdrom tests on the host
echo "== (c) src/cdrom.rs unit tests (host)"
cat > "$WORK/cdrom_host.rs" <<EOF
// Host harness: the device half of cdrom.rs is configured out off Windows, so the constants it
// uses are unused here; that is the only reason for the allow.
#![allow(dead_code)]
#[path = "$CRATE/src/error.rs"] mod error;
#[path = "$CRATE/src/cdrom.rs"] mod cdrom;
EOF
rustc --edition 2024 --test -o "$WORK/cdrom-test" "$WORK/cdrom_host.rs"
"$WORK/cdrom-test"

echo "cross-check: all checks passed"
