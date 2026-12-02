/*
 * csfit.c - CSFIT.DLL, Revival's fit-zoom helper for MissionForce: CyberStorm (design leg 14,
 * D3: docs/investigation/leg14-fit-zoom.md). Installed beside the game by the launcher; the
 * game's own executable, as rebuilt by the launcher, imports the six functions below through
 * the added `.lnci` import section and calls them from its code caves (src/cave.rs).
 *
 * The DLL decides the battle buffer's size and where the picture is drawn, scales the dirty
 * part of the game's 8-bit buffer into a 32-bit picture of its own (sharp or smoothed, the
 * arithmetic in csfit_core.c, which also continues the battle's bottom bar past the game's last
 * column on a wide buffer and ends a tall battle's left column at the buffer's bottom: design leg
 * 18) and copies it to the window, places the right-click
 * menu and moves the movie frame. It reads and writes the game's variables only through the addresses
 * in the table the launcher writes at offset 0x100 of the executable's `.lnch` section (D4);
 * with no table every export passes straight through to what the game did before.
 *
 * It imports only KERNEL32, USER32 and GDI32 and links no C runtime. Every export is
 * __stdcall and keeps EBX, ESI, EDI and EBP, which is all the game's Watcom code needs.
 *
 * MIT licence, as the rest of MissionForce: CyberStorm Revival.
 */
#define WIN32_LEAN_AND_MEAN
#include <windows.h>

#include "csfit_core.h"

/* The table's magic and the flags bit for the smoothed look (D4). */
#define TABLE_MAGIC 0x31465343u /* 'C' 'S' 'F' '1' */
#define TABLE_OFFSET 0x100
#define FLAG_SMOOTH 1u

/* The table at .lnch + 0x100 (D4): from client_w on, each field is the absolute address of
 * that game variable (or, for blit_ptr and imp_mci_send_string, of the function pointer). */
typedef struct fit_table {
    DWORD magic, flags;
    DWORD client_w, client_h, hint_h, full_client;
    DWORD buf_w, buf_h, draw_x, draw_y;
    DWORD draw_w, draw_h, scaled, blit_ptr;
    DWORD imp_mci_send_string, zero;
} fit_table;

/* The game's copy blitter (stdcall, the arguments of BitBlt without the raster operation). */
typedef BOOL(WINAPI *blit_fn)(HDC, int, int, int, int, HDC, int, int);
/* mciSendStringA through the game's own import slot. */
typedef DWORD(WINAPI *mci_fn)(LPCSTR, LPSTR, UINT, HWND);

/* The DLL's own state (D3). */
static const fit_table *g_table;   /* null until found, or when there is none */
static int g_looked;               /* the table has been looked for */
static HWND g_hwnd;                /* the game window, from the first fit_blit */
static int g_window_sized;         /* the window-mode resize has been done */
static HDC g_mem_dc;               /* memory DC holding the picture DIB section */
static HBITMAP g_dib, g_old_bmp;   /* the 32-bit top-down DIB section and the DC's old bitmap */
static uint32_t *g_bits;           /* its pixels */
static int32_t g_dib_w, g_dib_h;   /* its size */
static uint32_t g_pal[256];        /* the source's colours, 0x00RRGGBB */
static uint16_t g_scratch[CORE_SCRATCH_PER_COL * CORE_MAX_DW]; /* smoothed renderer's rows */

/*
 * The two C-library routines the compiler may emit calls to on its own (for a struct cleared or
 * copied whole). There is no C runtime here, so they are defined in this file; the build passes
 * -fno-tree-loop-distribute-patterns so these loops are not themselves turned into calls.
 */
void *memset(void *d, int c, size_t n)
{
    unsigned char *p = (unsigned char *)d;
    while (n--)
        *p++ = (unsigned char)c;
    return d;
}

void *memcpy(void *d, const void *s, size_t n)
{
    unsigned char *p = (unsigned char *)d;
    const unsigned char *q = (const unsigned char *)s;
    while (n--)
        *p++ = *q++;
    return d;
}

/* A game variable through its address in the table. */
static int32_t *var(DWORD address) { return (int32_t *)(UINT_PTR)address; }

/*
 * Find the table: the main module's section named ".lnch", offset 0x100, magic "CSF1".
 * Looked for once; null (pass-through) when the executable has no such section or magic.
 */
static const fit_table *table(void)
{
    if (!g_looked) {
        BYTE *base = (BYTE *)GetModuleHandleA(NULL);
        g_looked = 1;
        if (base) {
            IMAGE_DOS_HEADER *dos = (IMAGE_DOS_HEADER *)base;
            IMAGE_NT_HEADERS32 *nt = (IMAGE_NT_HEADERS32 *)(base + dos->e_lfanew);
            IMAGE_SECTION_HEADER *s = IMAGE_FIRST_SECTION(nt);
            WORD i;
            for (i = 0; i < nt->FileHeader.NumberOfSections; i++, s++) {
                const BYTE *n = s->Name;
                if (n[0] == '.' && n[1] == 'l' && n[2] == 'n' && n[3] == 'c' && n[4] == 'h' && n[5] == 0) {
                    const fit_table *t = (const fit_table *)(base + s->VirtualAddress + TABLE_OFFSET);
                    if (s->Misc.VirtualSize >= TABLE_OFFSET + sizeof(fit_table) && t->magic == TABLE_MAGIC)
                        g_table = t;
                    break;
                }
            }
        }
    }
    return g_table;
}

/*
 * fit_size - cave A: the battle buffer for the whole client, core_size on the client width and
 * the client height less the hint line. BW in the low half (EAX), BH in the high half (EDX).
 */
unsigned long long WINAPI fit_size(void)
{
    const fit_table *t = table();
    int32_t bw = 640, bh = 480;
    if (t)
        core_size(*var(t->client_w), *var(t->client_h) - *var(t->hint_h), &bw, &bh);
    return (unsigned long long)(uint32_t)bw | ((unsigned long long)(uint32_t)bh << 32);
}

/*
 * fit_place - cave B's tail: core_place on the game's client, hint and buffer, written to the
 * draw rectangle and the "scaled" flag. With no table, or a size below 1, the game's own
 * placement stands.
 */
void WINAPI fit_place(void)
{
    const fit_table *t = table();
    int32_t dx, dy, dw, dh, scaled;
    if (!t)
        return;
    if (core_place(*var(t->client_w), *var(t->client_h) - *var(t->hint_h), *var(t->buf_w), *var(t->buf_h),
                   &dx, &dy, &dw, &dh, &scaled)) {
        *var(t->draw_x) = dx;
        *var(t->draw_y) = dy;
        *var(t->draw_w) = dw;
        *var(t->draw_h) = dh;
        *var(t->scaled) = scaled;
    }
}

/*
 * In window mode, once: open the game's window at a useful size (D3, "The window, once"). The
 * client becomes 4U x 3U, U = min(workW * 3 / 16, workH / 4), centred in the work area, when
 * that is larger than the current client in both directions. In full-screen mode (no sizing
 * frame) the window is never moved.
 */
static void size_window_once(HDC dst)
{
    HWND hwnd;
    LONG style, exstyle;
    RECT work, client, r;
    int32_t u, cw, ch, ww, wh;
    if (g_window_sized)
        return;
    hwnd = WindowFromDC(dst);
    if (!hwnd)
        return;
    g_hwnd = hwnd;
    style = GetWindowLongA(hwnd, GWL_STYLE);
    if (!(style & WS_THICKFRAME))
        return;
    g_window_sized = 1;
    exstyle = GetWindowLongA(hwnd, GWL_EXSTYLE);
    if (!SystemParametersInfoA(SPI_GETWORKAREA, 0, &work, 0) || !GetClientRect(hwnd, &client))
        return;
    u = (work.right - work.left) * 3 / 16;
    if ((work.bottom - work.top) / 4 < u)
        u = (work.bottom - work.top) / 4;
    cw = 4 * u;
    ch = 3 * u;
    if (cw <= client.right - client.left || ch <= client.bottom - client.top)
        return;
    r.left = 0;
    r.top = 0;
    r.right = cw;
    r.bottom = ch;
    if (!AdjustWindowRectEx(&r, (DWORD)style, TRUE, (DWORD)exstyle))
        return;
    ww = r.right - r.left;
    wh = r.bottom - r.top;
    SetWindowPos(hwnd, NULL, work.left + ((work.right - work.left) - ww) / 2,
                 work.top + ((work.bottom - work.top) - wh) / 2, ww, wh, SWP_NOZORDER | SWP_NOACTIVATE);
}

/* Make the picture DIB section dw x dh (32-bit, top-down) in a memory DC compatible with dst.
 * Returns 0 when it cannot be had. */
static int ensure_dib(HDC dst, int32_t dw, int32_t dh)
{
    BITMAPINFO bi;
    void *bits = NULL;
    HBITMAP dib;
    if (g_dib && g_dib_w == dw && g_dib_h == dh)
        return 1;
    if (!g_mem_dc) {
        g_mem_dc = CreateCompatibleDC(dst);
        if (!g_mem_dc)
            return 0;
    }
    memset(&bi, 0, sizeof bi);
    bi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    bi.bmiHeader.biWidth = dw;
    bi.bmiHeader.biHeight = -dh; /* top-down */
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    bi.bmiHeader.biCompression = BI_RGB;
    dib = CreateDIBSection(g_mem_dc, &bi, DIB_RGB_COLORS, &bits, NULL, 0);
    if (!dib || !bits) {
        if (dib)
            DeleteObject(dib);
        return 0;
    }
    if (g_dib) {
        SelectObject(g_mem_dc, g_old_bmp);
        DeleteObject(g_dib);
    }
    g_old_bmp = (HBITMAP)SelectObject(g_mem_dc, dib);
    g_dib = dib;
    g_bits = (uint32_t *)bits;
    g_dib_w = dw;
    g_dib_h = dh;
    return 1;
}

/* Draw the whole buffer to the draw rectangle with Windows' own stretch: the fallback when the
 * source is not an 8-bit DIB section (D3, D9 "The source bitmap"). */
static BOOL stretch_whole(const fit_table *t, HDC dst, HDC src)
{
    SetStretchBltMode(dst, COLORONCOLOR);
    return StretchBlt(dst, *var(t->draw_x), *var(t->draw_y), *var(t->draw_w), *var(t->draw_h), src, 0, 0,
                      *var(t->buf_w), *var(t->buf_h), SRCCOPY);
}

/* Render the source rectangle (sx, sy, w, h) into the picture with the chosen look and copy the
 * destination range it wrote to the window at the draw origin. */
static void render_and_copy(const fit_table *t, HDC dst, const uint8_t *row0, int32_t stride,
                            int32_t bw, int32_t bh, int32_t dw, int32_t dh,
                            int32_t sx, int32_t sy, int32_t w, int32_t h)
{
    core_rect r;
    int drew;
    if (t->flags & FLAG_SMOOTH)
        drew = core_render_bilinear(row0, stride, bw, bh, g_pal, g_bits, dw, dh, sx, sy, w, h, &r, g_scratch);
    else
        drew = core_render_nearest(row0, stride, bw, bh, g_pal, g_bits, dw, dh, sx, sy, w, h, &r);
    if (drew)
        BitBlt(dst, *var(t->draw_x) + r.x, *var(t->draw_y) + r.y, r.w, r.h, g_mem_dc, r.x, r.y, SRCCOPY);
}

/*
 * fit_blit - site C, in place of the game's copy blitter: unscaled, the game's own blitter with
 * the same arguments; scaled, the dirty rectangle (sx, sy, w, h) of the buffer rendered with
 * the chosen look into the picture and copied to the window at the draw origin. When that
 * rectangle touches the bar's hatch band on a buffer wider than the bar, the bar rows it covers
 * are rendered again out to the buffer's right edge (design leg 18, D4), so the bar's
 * continuation redraws whenever its source does. When it touches the left column from the
 * column's end piece down on a buffer taller than the column, that whole region is rendered
 * again too (design leg 18, D7), so the moved end piece and the plain rows follow it.
 */
BOOL WINAPI fit_blit(HDC dst, int dx, int dy, int w, int h, HDC src, int sx, int sy)
{
    const fit_table *t = table();
    DIBSECTION ds;
    HGDIOBJ bmp;
    RGBQUAD q[256];
    UINT n, i;
    int32_t bw, bh, dw, dh;
    const uint8_t *row0;
    int32_t stride, ex, ey, ew, eh;
    if (!t)
        return BitBlt(dst, dx, dy, w, h, src, sx, sy, SRCCOPY);
    size_window_once(dst);
    if (*var(t->scaled) == 0)
        return (*(blit_fn *)(UINT_PTR)t->blit_ptr)(dst, dx, dy, w, h, src, sx, sy);
    bw = *var(t->buf_w);
    bh = *var(t->buf_h);
    dw = *var(t->draw_w);
    dh = *var(t->draw_h);
    if (bw < 1 || bh < 1 || dw < 1 || dh < 1)
        return TRUE;
    bmp = GetCurrentObject(src, OBJ_BITMAP);
    memset(&ds, 0, sizeof ds);
    if (!bmp || GetObjectA(bmp, sizeof ds, &ds) != (int)sizeof ds || ds.dsBm.bmBitsPixel != 8 || !ds.dsBm.bmBits
        || ds.dsBm.bmWidth < bw || ds.dsBm.bmHeight < bh || !ensure_dib(dst, dw, dh))
        return stretch_whole(t, dst, src);
    /* The colours on every call, so the game's palette animation shows. */
    n = GetDIBColorTable(src, 0, 256, q);
    for (i = 0; i < 256; i++)
        g_pal[i] = i < n ? ((uint32_t)q[i].rgbRed << 16) | ((uint32_t)q[i].rgbGreen << 8) | q[i].rgbBlue : 0;
    /* A bottom-up bitmap (positive height) keeps row 0 last in memory. */
    if (ds.dsBmih.biHeight > 0) {
        row0 = (const uint8_t *)ds.dsBm.bmBits + (size_t)(ds.dsBm.bmHeight - 1) * ds.dsBm.bmWidthBytes;
        stride = -ds.dsBm.bmWidthBytes;
    } else {
        row0 = (const uint8_t *)ds.dsBm.bmBits;
        stride = ds.dsBm.bmWidthBytes;
    }
    GdiFlush();
    render_and_copy(t, dst, row0, stride, bw, bh, dw, dh, sx, sy, w, h);
    if (core_bar_dirty(bw, bh, sx, sy, w, h, &ex, &ey, &ew, &eh))
        render_and_copy(t, dst, row0, stride, bw, bh, dw, dh, ex, ey, ew, eh);
    /* A tall battle's left column end (leg 18 D7): the moved end piece and the plain rows follow
     * any change from the piece's first row down. */
    if (core_col_dirty(bw, bh, sx, sy, w, h, &ex, &ey, &ew, &eh))
        render_and_copy(t, dst, row0, stride, bw, bh, dw, dh, ex, ey, ew, eh);
    return TRUE;
}

/* fit_scale_x - cave E2: a buffer x in drawn pixels for the right-click menu. */
int WINAPI fit_scale_x(int v)
{
    const fit_table *t = table();
    return (t && *var(t->scaled)) ? core_scale(v, *var(t->draw_w), *var(t->buf_w)) : v;
}

/* fit_scale_y - cave E1: a buffer y in drawn pixels for the right-click menu. */
int WINAPI fit_scale_y(int v)
{
    const fit_table *t = table();
    return (t && *var(t->scaled)) ? core_scale(v, *var(t->draw_h), *var(t->buf_h)) : v;
}

/* Append the decimal digits of v (>= 0) to *p. */
static void put_uint(char **p, int32_t v)
{
    char digits[12];
    int n = 0;
    if (v < 0)
        v = 0;
    do {
        digits[n++] = (char)('0' + v % 10);
        v /= 10;
    } while (v && n < 11);
    while (n)
        *(*p)++ = digits[--n];
}

/*
 * fit_movie - sites V1 and V2, in place of MoveWindow on the movie window: unscaled, as given;
 * scaled, the frame is the draw rectangle and MCI is told to draw the movie to fill it (the
 * game's alias "mov"; an MCI error is ignored).
 */
BOOL WINAPI fit_movie(HWND child, int x, int y, int w, int h, BOOL repaint)
{
    const fit_table *t = table();
    static const char head[] = "put mov destination at 0 0 ";
    char cmd[64], *p = cmd;
    int32_t dw, dh;
    BOOL ok;
    unsigned i;
    if (!t || *var(t->scaled) == 0)
        return MoveWindow(child, x, y, w, h, repaint);
    dw = *var(t->draw_w);
    dh = *var(t->draw_h);
    ok = MoveWindow(child, *var(t->draw_x), *var(t->draw_y), dw, dh, repaint);
    for (i = 0; i + 1 < sizeof head; i++)
        *p++ = head[i];
    put_uint(&p, dw);
    *p++ = ' ';
    put_uint(&p, dh);
    *p = 0;
    (*(mci_fn *)(UINT_PTR)t->imp_mci_send_string)(cmd, NULL, 0, NULL);
    return ok;
}

/* The DLL's entry point (no C runtime): nothing to set up or tear down. */
BOOL WINAPI DllMainCRTStartup(HINSTANCE inst, DWORD reason, LPVOID reserved)
{
    (void)inst;
    (void)reason;
    (void)reserved;
    return TRUE;
}
