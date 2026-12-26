/*
 * wav2ogg.c - the launcher's Ogg Vorbis encoder shim. MIT licence, as the rest of Revival.
 *
 * Encodes interleaved signed 16-bit PCM to an Ogg Vorbis stream through the statically linked
 * libvorbis/libvorbisenc and libogg (vendor/, see vendor/VENDORED.md). The encoded bytes are
 * handed to a caller-supplied write callback page by page, so the Rust side
 * (src/vorbis.rs) can collect them into a Vec without this file allocating the output.
 *
 * The call sequence follows libvorbis's own examples/encoder_example.c (Xiph.Org, BSD-3-Clause,
 * vendor/libvorbis/COPYING): vorbis_info_init, vorbis_encode_init_vbr, a comment block,
 * vorbis_analysis_init + vorbis_block_init, the three header packets flushed onto their own
 * page(s), then the analysis loop in 1024-frame blocks (vorbis_analysis_buffer / _wrote /
 * _blockout / vorbis_analysis / vorbis_bitrate_addblock / _flushpacket / ogg_stream_packetin /
 * ogg_stream_pageout), end of stream signalled with vorbis_analysis_wrote(0), every structure cleared.
 */

#include <stddef.h>
#include <stdint.h>
#include <string.h>

#include <ogg/ogg.h>
#include <vorbis/codec.h>
#include <vorbis/vorbisenc.h>

/* Frames handed to the analysis buffer per call. */
#define WAV2OGG_BLOCK 1024

/* Serial number of the single logical stream. Any value is legal; fixed for reproducible output. */
#define WAV2OGG_SERIAL 0x43534C31 /* "CSL1" */

/*
 * Write one Ogg page (header then body) through the callback.
 *
 * Returns 0 on success, or the callback's non-zero result.
 */
static int write_page(const ogg_page *og, int (*write)(const void *, size_t, void *), void *ctx)
{
    int rc = write(og->header, (size_t)og->header_len, ctx);
    if (rc != 0) return rc;
    return write(og->body, (size_t)og->body_len, ctx);
}

/*
 * wav2ogg_encode - encode interleaved signed 16-bit PCM to Ogg Vorbis.
 *
 * pcm       interleaved samples, frames * channels of them (may be NULL when frames is 0)
 * frames    number of sample frames
 * channels  channel count, 1..255
 * rate      sample rate in Hz (e.g. 44100)
 * quality   VBR quality, -0.1 .. 1.0 (libvorbis's scale; 0.5 is about 160 kbit/s stereo)
 * write     called with each chunk of encoded bytes; returns 0 to continue, non-zero to abort
 * ctx       passed through to write unchanged
 *
 * Returns 0 on success; -1 bad arguments; -2 the encoder rejected the mode (channels, rate,
 * quality); -3 analysis setup failed; the callback's own non-zero value if it aborted.
 */
int wav2ogg_encode(const int16_t *pcm, size_t frames, int channels, long rate, float quality,
                   int (*write)(const void *, size_t, void *), void *ctx)
{
    ogg_stream_state os;
    ogg_page og;
    ogg_packet op;
    vorbis_info vi;
    vorbis_comment vc;
    vorbis_dsp_state vd;
    vorbis_block vb;
    int rc = 0;
    int eos = 0;
    int ended = 0;
    size_t done = 0;

    if (channels < 1 || channels > 255 || rate <= 0 || write == NULL) return -1;
    if (frames > 0 && pcm == NULL) return -1;

    vorbis_info_init(&vi);
    if (vorbis_encode_init_vbr(&vi, channels, rate, quality) != 0) {
        vorbis_info_clear(&vi);
        return -2;
    }

    vorbis_comment_init(&vc);
    vorbis_comment_add_tag(&vc, "ENCODER", "CyberStormRevival");

    if (vorbis_analysis_init(&vd, &vi) != 0) {
        vorbis_comment_clear(&vc);
        vorbis_info_clear(&vi);
        return -3;
    }
    vorbis_block_init(&vd, &vb);
    ogg_stream_init(&os, WAV2OGG_SERIAL);

    /* The three header packets; the first must sit alone on the first page, and the audio must
       start on a fresh page, so flush after them. */
    {
        ogg_packet header, header_comm, header_code;
        vorbis_analysis_headerout(&vd, &vc, &header, &header_comm, &header_code);
        ogg_stream_packetin(&os, &header);
        ogg_stream_packetin(&os, &header_comm);
        ogg_stream_packetin(&os, &header_code);
        while (rc == 0 && ogg_stream_flush(&os, &og) != 0) rc = write_page(&og, write, ctx);
    }

    while (rc == 0 && !eos) {
        size_t n = frames - done;
        if (n > WAV2OGG_BLOCK) n = WAV2OGG_BLOCK;

        if (n == 0) {
            /* End of input: tells the library to finish the stream. Once is enough; if the
               drain below somehow produced no end-of-stream page, the final flush catches it. */
            if (ended) break;
            vorbis_analysis_wrote(&vd, 0);
            ended = 1;
        } else {
            float **buf = vorbis_analysis_buffer(&vd, (int)n);
            const int16_t *src = pcm + done * (size_t)channels;
            size_t i;
            int c;
            for (i = 0; i < n; i++)
                for (c = 0; c < channels; c++)
                    buf[c][i] = src[i * (size_t)channels + (size_t)c] / 32768.f;
            vorbis_analysis_wrote(&vd, (int)n);
            done += n;
        }

        while (rc == 0 && vorbis_analysis_blockout(&vd, &vb) == 1) {
            vorbis_analysis(&vb, NULL);
            vorbis_bitrate_addblock(&vb);
            while (rc == 0 && vorbis_bitrate_flushpacket(&vd, &op)) {
                ogg_stream_packetin(&os, &op);
                while (rc == 0 && !eos) {
                    if (ogg_stream_pageout(&os, &og) == 0) break;
                    rc = write_page(&og, write, ctx);
                    if (ogg_page_eos(&og)) eos = 1;
                }
            }
        }
    }

    /* Anything still buffered (normally nothing once the eos page is out). */
    while (rc == 0 && ogg_stream_flush(&os, &og) != 0) rc = write_page(&og, write, ctx);

    ogg_stream_clear(&os);
    vorbis_block_clear(&vb);
    vorbis_dsp_clear(&vd);
    vorbis_comment_clear(&vc);
    vorbis_info_clear(&vi);
    return rc;
}
