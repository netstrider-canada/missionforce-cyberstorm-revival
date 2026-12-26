/*
 * winmx-probe.c - the 32-bit test program behind tools/winmx-test.sh: it exercises WINMX.DLL,
 * the CD-audio stand-in (vendor/ogg-winmm, built by tools/build-ogg-winmm.sh), under Wine with
 * no game present. Built at test time with i686-w64-mingw32-gcc; never committed as a binary.
 *
 * Two modes:
 *   winmx-probe.exe tone FILE SECONDS HZ
 *       Write FILE as an Ogg Vorbis file holding SECONDS of a HZ sine tone (44100 Hz, stereo,
 *       half volume), encoded with the vendored libvorbis compiled into this program. Used to
 *       make the test's CD tracks at run time, so no sound file is ever committed.
 *   winmx-probe.exe test DLL TRACKS
 *       Load DLL (which reads its settings from the .ini beside it and its tracks from the
 *       folder that names) and check, through the DLL's own exports, what it answers. TRACKS is
 *       the layout the script made, as FIRST,LAST,MS1,MS2,... : the first and last track number
 *       the DLL must find and each found track's length in milliseconds.
 *
 * In test mode every check prints "ok <what>" or "FAIL <what>", the last line is
 * "probe: N checks failed", and the exit status is 0 only when every check passed (2 when the
 * DLL or an export could not be loaded at all). The script requires that last line, so a probe
 * that crashed or was killed part way is never read as a pass.
 *
 * MIT licence, as the rest of MissionForce: CyberStorm Revival.
 */
#include <windows.h>
#include <mmsystem.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#include <vorbis/vorbisenc.h>

/* The device id WINMX.DLL hands out for the emulated CD (ogg-winmm.c MAGIC_DEVICEID). */
#define WINMX_DEVICE 0xCDDA
/* Two milliseconds either way: Vorbis lengths are whole samples, the DLL truncates to ms. */
#define LENGTH_SLACK 2

typedef MCIERROR(WINAPI *send_command_fn)(MCIDEVICEID, UINT, DWORD_PTR, DWORD_PTR);
typedef MCIERROR(WINAPI *send_string_fn)(LPCSTR, LPSTR, UINT, HWND);
typedef MMRESULT(WINAPI *aux_set_fn)(UINT, DWORD);
typedef MMRESULT(WINAPI *aux_get_fn)(UINT, LPDWORD);
typedef UINT(WINAPI *aux_num_fn)(void);
typedef MMRESULT(WINAPI *aux_caps_fn)(UINT_PTR, LPAUXCAPSA, UINT);
typedef BOOL(WINAPI *error_string_fn)(MCIERROR, LPSTR, UINT);
typedef DWORD(WINAPI *time_get_fn)(void);

static int failures = 0;

/* Print one check's result and count a failure. */
static void check(int ok, const char *fmt, ...)
{
    va_list ap;
    printf(ok ? "   ok   " : "   FAIL ");
    va_start(ap, fmt);
    vprintf(fmt, ap);
    va_end(ap);
    printf("\n");
    fflush(stdout);
    if (!ok)
        failures++;
}

/* Write all of an Ogg page to f. */
static void write_page(FILE *f, const ogg_page *og)
{
    fwrite(og->header, 1, (size_t)og->header_len, f);
    fwrite(og->body, 1, (size_t)og->body_len, f);
}

/*
 * tone - encode seconds of a hz sine tone, 44100 Hz stereo, to path as Ogg Vorbis (quality 0.1).
 * Returns 0 on success, 1 on any error. The steps are libvorbis's own encoder example.
 */
static int tone(const char *path, double seconds, double hz)
{
    const long rate = 44100;
    const long total = (long)(seconds * rate);
    vorbis_info vi;
    vorbis_comment vc;
    vorbis_dsp_state vd;
    vorbis_block vb;
    ogg_stream_state os;
    ogg_packet op, hdr, hdr_comm, hdr_code;
    ogg_page og;
    FILE *f = fopen(path, "wb");
    long done = 0;
    int eos = 0;

    if (!f)
        return 1;
    vorbis_info_init(&vi);
    if (vorbis_encode_init_vbr(&vi, 2, rate, 0.1f) != 0) {
        fclose(f);
        return 1;
    }
    vorbis_comment_init(&vc);
    vorbis_analysis_init(&vd, &vi);
    vorbis_block_init(&vd, &vb);
    ogg_stream_init(&os, 1);
    vorbis_analysis_headerout(&vd, &vc, &hdr, &hdr_comm, &hdr_code);
    ogg_stream_packetin(&os, &hdr);
    ogg_stream_packetin(&os, &hdr_comm);
    ogg_stream_packetin(&os, &hdr_code);
    while (ogg_stream_flush(&os, &og))
        write_page(f, &og);

    while (!eos) {
        long n = total - done > 1024 ? 1024 : total - done;
        if (n > 0) {
            float **buf = vorbis_analysis_buffer(&vd, (int)n);
            for (long i = 0; i < n; i++) {
                float s = 0.5f * (float)sin(2.0 * 3.14159265358979 * hz * (double)(done + i) / (double)rate);
                buf[0][i] = s;
                buf[1][i] = s;
            }
            done += n;
        }
        vorbis_analysis_wrote(&vd, (int)n); /* n == 0 marks the end of the stream */
        while (vorbis_analysis_blockout(&vd, &vb) == 1) {
            vorbis_analysis(&vb, NULL);
            vorbis_bitrate_addblock(&vb);
            while (vorbis_bitrate_flushpacket(&vd, &op)) {
                ogg_stream_packetin(&os, &op);
                while (!eos && ogg_stream_pageout(&os, &og)) {
                    write_page(f, &og);
                    eos = ogg_page_eos(&og);
                }
            }
        }
    }
    ogg_stream_clear(&os);
    vorbis_block_clear(&vb);
    vorbis_dsp_clear(&vd);
    vorbis_comment_clear(&vc);
    vorbis_info_clear(&vi);
    return fclose(f) == 0 ? 0 : 1;
}

/* One MCI_STATUS item query on the emulated CD; track is used when flags has MCI_TRACK. */
static DWORD status(send_command_fn cmd, DWORD item, DWORD flags, DWORD track, MCIERROR *err)
{
    MCI_STATUS_PARMS p;
    memset(&p, 0, sizeof p);
    p.dwItem = item;
    p.dwTrack = track;
    *err = cmd(WINMX_DEVICE, MCI_STATUS, MCI_STATUS_ITEM | flags, (DWORD_PTR)&p);
    return (DWORD)p.dwReturn;
}

/* One command string; the answer goes to out (cleared first). */
static MCIERROR say(send_string_fn str, const char *s, char *out, UINT n)
{
    out[0] = '\0';
    return str(s, out, n, NULL);
}

/* Wait up to ms milliseconds for the current track to become want; returns the last seen. */
static DWORD wait_track(send_command_fn cmd, DWORD want, DWORD ms)
{
    MCIERROR e;
    DWORD t = 0;
    for (DWORD waited = 0; waited <= ms; waited += 50) {
        t = status(cmd, MCI_STATUS_CURRENT_TRACK, 0, 0, &e);
        if (t == want)
            break;
        Sleep(50);
    }
    return t;
}

/* test mode: see the file header. */
static int test(const char *dll, const char *layout)
{
    int first = 0, last = 0, n = 0;
    unsigned int lens[100] = {0};
    char buf[256];
    const char *p = layout;
    MCIERROR e;

    /* Parse FIRST,LAST,MS... */
    if (sscanf(p, "%d,%d", &first, &last) != 2 || first < 1 || last < first || last > 99) {
        printf("bad TRACKS argument: %s\n", layout);
        return 2;
    }
    for (int i = 0; i < 2; i++)
        p = strchr(p, ',') ? strchr(p, ',') + 1 : p + strlen(p);
    while (*p && n < 100) {
        lens[first + n++] = (unsigned int)strtoul(p, NULL, 10);
        p = strchr(p, ',') ? strchr(p, ',') + 1 : p + strlen(p);
    }
    if (n != last - first + 1) {
        printf("TRACKS names %d lengths for tracks %d..%d\n", n, first, last);
        return 2;
    }

    HMODULE h = LoadLibraryA(dll);
    if (!h) {
        printf("FAIL could not load %s (error %lu)\n", dll, GetLastError());
        return 2;
    }

    /* 1. The exports the game imports (and a sample of the forwarded ones) are there. */
    send_command_fn cmd = (send_command_fn)GetProcAddress(h, "mciSendCommandA");
    send_string_fn str = (send_string_fn)GetProcAddress(h, "mciSendStringA");
    aux_set_fn aux_set = (aux_set_fn)GetProcAddress(h, "auxSetVolume");
    aux_get_fn aux_get = (aux_get_fn)GetProcAddress(h, "auxGetVolume");
    aux_num_fn aux_num = (aux_num_fn)GetProcAddress(h, "auxGetNumDevs");
    aux_caps_fn aux_caps = (aux_caps_fn)GetProcAddress(h, "auxGetDevCapsA");
    error_string_fn err_str = (error_string_fn)GetProcAddress(h, "mciGetErrorStringA");
    time_get_fn time_get = (time_get_fn)GetProcAddress(h, "timeGetTime");
    check(cmd && str && aux_set && aux_get && aux_num && aux_caps,
          "exports: mciSendCommandA, mciSendStringA and the aux volume calls are there");
    check(err_str && time_get, "exports: forwarded calls (mciGetErrorStringA, timeGetTime) are there");
    if (!(cmd && str && aux_set && aux_get && aux_num && aux_caps && err_str && time_get))
        return 2;

    /* 2. Forwarding: calls it does not emulate reach the system winmm.dll and answer. */
    buf[0] = '\0';
    check(err_str(MCIERR_INVALID_DEVICE_ID, buf, sizeof buf) && buf[0],
          "forwarded mciGetErrorStringA answers (\"%.40s\")", buf);
    DWORD t0 = time_get();
    Sleep(30);
    DWORD t1 = time_get();
    check(t1 - t0 >= 20 && t1 - t0 < 1000, "forwarded timeGetTime counts time (%lu ms over a 30 ms wait)",
          (unsigned long)(t1 - t0));

    /* 3. Opening "cdaudio" gives the emulated device, by name and by type id. */
    MCI_OPEN_PARMSA op;
    memset(&op, 0, sizeof op);
    op.lpstrDeviceType = "cdaudio";
    e = cmd(0, MCI_OPEN, MCI_OPEN_TYPE, (DWORD_PTR)&op);
    check(e == 0 && op.wDeviceID == WINMX_DEVICE, "open \"cdaudio\": error %lu, device 0x%X",
          (unsigned long)e, (unsigned)op.wDeviceID);
    memset(&op, 0, sizeof op);
    op.lpstrDeviceType = (LPCSTR)(DWORD_PTR)MCI_DEVTYPE_CD_AUDIO;
    e = cmd(0, MCI_OPEN, MCI_OPEN_TYPE | MCI_OPEN_TYPE_ID, (DWORD_PTR)&op);
    check(e == 0 && op.wDeviceID == WINMX_DEVICE, "open by type id CD audio: error %lu, device 0x%X",
          (unsigned long)e, (unsigned)op.wDeviceID);

    /* 4. The track list read from the generated files. */
    MCI_SET_PARMS sp;
    memset(&sp, 0, sizeof sp);
    sp.dwTimeFormat = MCI_FORMAT_MILLISECONDS;
    e = cmd(WINMX_DEVICE, MCI_SET, MCI_SET_TIME_FORMAT, (DWORD_PTR)&sp);
    DWORD fmt = status(cmd, MCI_STATUS_TIME_FORMAT, 0, 0, &e);
    check(fmt == MCI_FORMAT_MILLISECONDS, "time format set to milliseconds (reads %lu)", (unsigned long)fmt);
    DWORD count = status(cmd, MCI_STATUS_NUMBER_OF_TRACKS, 0, 0, &e);
    check(e == 0 && count == (DWORD)last, "number of tracks %lu, expected %d (the last track found)",
          (unsigned long)count, last);
    unsigned int pos = 0;
    for (int i = first; i <= last; i++) {
        DWORD len = status(cmd, MCI_STATUS_LENGTH, MCI_TRACK, (DWORD)i, &e);
        check(len + LENGTH_SLACK >= lens[i] && len <= lens[i] + LENGTH_SLACK,
              "track %d length %lu ms, expected %u", i, (unsigned long)len, lens[i]);
        DWORD at = status(cmd, MCI_STATUS_POSITION, MCI_TRACK, (DWORD)i, &e);
        check(at + LENGTH_SLACK * (unsigned)(i - first) >= pos && at <= pos + LENGTH_SLACK * (unsigned)(i - first),
              "track %d starts at %lu ms, expected %u", i, (unsigned long)at, pos);
        pos += lens[i];
    }
    DWORD whole = status(cmd, MCI_STATUS_LENGTH, 0, 0, &e);
    check(whole + LENGTH_SLACK * (unsigned)n >= pos && whole <= pos + LENGTH_SLACK * (unsigned)n,
          "whole disc length %lu ms, expected %u", (unsigned long)whole, pos);
    DWORD kind = status(cmd, MCI_CDA_STATUS_TYPE_TRACK, MCI_TRACK, (DWORD)first, &e);
    check(kind == MCI_CDA_TRACK_AUDIO, "track %d is an audio track", first);
    if (first > 1) {
        kind = status(cmd, MCI_CDA_STATUS_TYPE_TRACK, MCI_TRACK, 1, &e);
        check(kind == MCI_CDA_TRACK_OTHER, "track 1 (no file) is not an audio track");
    }
    kind = status(cmd, MCI_CDA_STATUS_TYPE_TRACK, MCI_TRACK, (DWORD)last + 1, &e);
    check(kind == MCI_CDA_TRACK_OTHER, "track %d (after the last) is not an audio track", last + 1);
    check(status(cmd, MCI_STATUS_MEDIA_PRESENT, 0, 0, &e) == TRUE, "a disc is present");
    check(status(cmd, MCI_STATUS_READY, 0, 0, &e) == TRUE, "the drive is ready");
    check(status(cmd, MCI_STATUS_MODE, 0, 0, &e) == MCI_MODE_STOP, "mode is stopped before play");

    /* 5. The same answers through command strings. */
    char want[32];
    snprintf(want, sizeof want, "%d", last);
    e = say(str, "status cdaudio number of tracks", buf, sizeof buf);
    check(e == 0 && strcmp(buf, want) == 0, "string \"status cdaudio number of tracks\" = \"%s\", expected \"%s\"", buf, want);
    e = say(str, "status cdaudio mode", buf, sizeof buf);
    check(e == 0 && strcmp(buf, "stopped") == 0, "string \"status cdaudio mode\" = \"%s\"", buf);
    e = say(str, "status cdaudio media present", buf, sizeof buf);
    check(e == 0 && strcmp(buf, "TRUE") == 0, "string \"status cdaudio media present\" = \"%s\"", buf);
    e = say(str, "sysinfo cdaudio quantity", buf, sizeof buf);
    check(e == 0 && strcmp(buf, "1") == 0, "string \"sysinfo cdaudio quantity\" = \"%s\"", buf);

    /* 6. Volume: one aux device, the CD one, and a volume that reads back as set. */
    AUXCAPSA caps;
    memset(&caps, 0, sizeof caps);
    check(aux_num() == 1, "one aux device");
    e = aux_caps(0, &caps, sizeof caps);
    check(e == MMSYSERR_NOERROR && caps.wTechnology == AUXCAPS_CDAUDIO, "the aux device is a CD audio device");
    DWORD vol = 0;
    check(aux_set(0, 0x80004000) == MMSYSERR_NOERROR, "auxSetVolume returns success");
    e = aux_get(0, &vol); /* called first: the order of a call's arguments is unspecified */
    check(e == MMSYSERR_NOERROR && vol == 0x80004000, "auxGetVolume reads back 0x%08lX, as set",
          (unsigned long)vol);
    aux_set(0, 0xFFFFFFFF);

    /* 7. Play from the first track: success, mode playing, the track advances; then stop. */
    memset(&sp, 0, sizeof sp);
    sp.dwTimeFormat = MCI_FORMAT_TMSF;
    cmd(WINMX_DEVICE, MCI_SET, MCI_SET_TIME_FORMAT, (DWORD_PTR)&sp);
    MCI_PLAY_PARMS pp;
    memset(&pp, 0, sizeof pp);
    pp.dwFrom = MCI_MAKE_TMSF(first, 0, 0, 0);
    e = cmd(WINMX_DEVICE, MCI_PLAY, MCI_FROM, (DWORD_PTR)&pp);
    check(e == 0, "play from track %d returns success", first);
    check(status(cmd, MCI_STATUS_MODE, 0, 0, &e) == MCI_MODE_PLAY, "mode is playing");
    DWORD cur = wait_track(cmd, (DWORD)first, 2000);
    check(cur == (DWORD)first, "current track is %d while it plays (reads %lu)", first, (unsigned long)cur);
    if (last > first) {
        /* The player moves on once the first track is decoded, a buffer ahead of the sound. */
        cur = wait_track(cmd, (DWORD)first + 1, lens[first] + 3000);
        check(cur == (DWORD)first + 1, "it moves on to track %d (reads %lu)", first + 1, (unsigned long)cur);
    }
    e = say(str, "status cdaudio mode", buf, sizeof buf);
    check(e == 0 && strcmp(buf, "playing") == 0, "string \"status cdaudio mode\" = \"%s\" while playing", buf);
    e = cmd(WINMX_DEVICE, MCI_STOP, 0, 0);
    check(e == 0, "stop returns success");
    DWORD mode = MCI_MODE_PLAY;
    for (int i = 0; i < 60 && mode != MCI_MODE_STOP; i++) {
        Sleep(50);
        mode = status(cmd, MCI_STATUS_MODE, 0, 0, &e);
    }
    check(mode == MCI_MODE_STOP, "mode is stopped after stop");

    /* 8. Close. The DLL is NOT freed: its DLL_PROCESS_DETACH waits for its player thread, which
     * cannot end while FreeLibrary holds the loader lock, so FreeLibrary never returns (seen
     * under Wine 9.0). The game never frees it; at process exit the thread is already gone. */
    check(cmd(WINMX_DEVICE, MCI_CLOSE, 0, 0) == 0, "close returns success");
    printf("probe: %d checks failed\n", failures);
    fflush(stdout);
    return failures ? 1 : 0;
}

int main(int argc, char **argv)
{
    if (argc == 5 && strcmp(argv[1], "tone") == 0)
        return tone(argv[2], atof(argv[3]), atof(argv[4]));
    if (argc == 4 && strcmp(argv[1], "test") == 0)
        return test(argv[2], argv[3]);
    fprintf(stderr, "usage: winmx-probe.exe tone FILE SECONDS HZ | test DLL FIRST,LAST,MS...\n");
    return 2;
}
