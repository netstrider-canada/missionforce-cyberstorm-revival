/*
 * game-window.c - report the game window's Windows-side sizes, for tools/fit-test.sh.
 *
 * Under Wine the X window and the Windows window can differ: a forced X size (xdotool
 * windowsize) below the game's minimum leaves the Windows window at that minimum. The game
 * answers WM_GETMINMAXINFO with a minimum tracking size; Wine does not copy it into the X
 * window's size hints (WM_NORMAL_HINTS has no minimum), so this program asks the window itself.
 *
 * Build: i686-w64-mingw32-gcc -O1 -o game-window.exe tools/game-window.c   (fit-test.sh does this)
 * Run:   wine game-window.exe
 * Prints one line for the first visible window of the game's class "CYBRID_GAMEWIND":
 *   MINW MINH WINW WINH CLW CLH
 * MINW x MINH: the minimum tracking size from WM_GETMINMAXINFO (0 0 when the game sets none);
 * WINW x WINH: the window rectangle's size; CLW x CLH: the client size (below the menu bar).
 * Exit: 0 found; 1 no such window (it then prints six zeros).
 */
#include <windows.h>
#include <stdio.h>
#include <string.h>

/* The window found by find(), or NULL. */
static HWND found;

/* EnumWindows callback: stop at the first visible window of the game's class. */
static BOOL CALLBACK find(HWND h, LPARAM unused)
{
    char cls[64];
    (void)unused;
    if (!IsWindowVisible(h) || !GetClassNameA(h, cls, sizeof cls))
        return TRUE;
    if (strcmp(cls, "CYBRID_GAMEWIND") != 0)
        return TRUE;
    found = h;
    return FALSE;
}

/* Find the game window, ask it for its minimum size and print the sizes. */
int main(void)
{
    MINMAXINFO mm;
    RECT w, c;
    DWORD_PTR res = 0;
    EnumWindows(find, 0);
    if (!found) {
        printf("0 0 0 0 0 0\n");   /* no game window: all zero */
        return 1;
    }
    /* Zeroed, so a field the game leaves alone reads 0 (DefWindowProc would fill the defaults). */
    memset(&mm, 0, sizeof mm);
    SendMessageTimeoutA(found, WM_GETMINMAXINFO, 0, (LPARAM)&mm, SMTO_ABORTIFHUNG, 5000, &res);
    GetWindowRect(found, &w);
    GetClientRect(found, &c);
    printf("%ld %ld %ld %ld %ld %ld\n", mm.ptMinTrackSize.x, mm.ptMinTrackSize.y,
           w.right - w.left, w.bottom - w.top, c.right, c.bottom);
    fflush(stdout);
    return 0;
}
