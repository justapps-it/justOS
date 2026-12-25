/* The pointer as a program wants it: a window with a square for each of
 * Windows' pointers, one of the program's own and one with none. */
#include <windows.h>
#include <stdio.h>

static const LPCSTR ids[] = {IDC_ARROW, IDC_IBEAM, IDC_HAND, IDC_CROSS, IDC_SIZEALL, IDC_NO,
                             IDC_WAIT, IDC_SIZEWE, IDC_SIZENS, IDC_SIZENWSE};
static const char *names[] = {"ARROW", "IBEAM", "HAND", "CROSS", "SIZEALL", "NO", "WAIT", "SIZEWE", "SIZENS",
                              "SIZENWSE", "own", "none"};
static HCURSOR cursors[12];

/* A red disc with a blue rim, half see-through, its point in the middle. */
static HCURSOR own(void)
{
    BITMAPV5HEADER h = {sizeof(h), 48, -48, 1, 32, BI_BITFIELDS};
    ICONINFO info = {FALSE, 24, 24};
    HCURSOR cursor;
    DWORD *px;
    int x, y;

    h.bV5RedMask = 0xff0000;
    h.bV5GreenMask = 0xff00;
    h.bV5BlueMask = 0xff;
    h.bV5AlphaMask = 0xff000000;
    info.hbmColor = CreateDIBSection(NULL, (BITMAPINFO *)&h, DIB_RGB_COLORS, (void **)&px, NULL, 0);
    info.hbmMask = CreateBitmap(48, 48, 1, 1, NULL);
    for (y = 0; y < 48; y++)
        for (x = 0; x < 48; x++)
        {
            int d = (x - 24) * (x - 24) + (y - 24) * (y - 24);
            px[y * 48 + x] = d < 16 * 16 ? 0x80ff0000 : d < 22 * 22 ? 0xff0040ff : 0;
        }
    cursor = CreateIconIndirect(&info);
    DeleteObject(info.hbmColor);
    DeleteObject(info.hbmMask);
    return cursor;
}

static LRESULT CALLBACK proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp)
{
    if (msg == WM_SETCURSOR && LOWORD(lp) == HTCLIENT)
    {
        static int last = -1;
        POINT p;
        int i;

        GetCursorPos(&p);
        ScreenToClient(hwnd, &p);
        i = min(p.y / 150, 2) * 4 + min(p.x / 150, 3);
        SetCursor(cursors[i]);
        if (i != last) printf("curs:over-%s\n", names[i]), fflush(stdout);
        last = i;
        return TRUE;
    }
    if (msg == WM_PAINT)
    {
        PAINTSTRUCT ps;
        HDC dc = BeginPaint(hwnd, &ps);
        int i;

        for (i = 0; i < 12; i++)
        {
            RECT r = {i % 4 * 150, i / 4 * 150, i % 4 * 150 + 150, i / 4 * 150 + 150};
            HBRUSH b = CreateSolidBrush((i + i / 4) % 2 ? RGB(225, 230, 240) : RGB(90, 110, 140));

            FillRect(dc, &r, b);
            DeleteObject(b);
            SetBkMode(dc, TRANSPARENT);
            DrawTextA(dc, names[i], -1, &r, DT_CENTER | DT_SINGLELINE | DT_BOTTOM);
        }
        EndPaint(hwnd, &ps);
        return 0;
    }
    if (msg == WM_DESTROY) PostQuitMessage(0);
    return DefWindowProcA(hwnd, msg, wp, lp);
}

int main(void)
{
    WNDCLASSA c = {0, proc, 0, 0, GetModuleHandleA(NULL), NULL, NULL, NULL, NULL, "curs"};
    RECT r = {0, 0, 600, 450};
    MSG msg;
    int i;

    for (i = 0; i < 10; i++) cursors[i] = LoadCursorA(NULL, ids[i]);
    cursors[10] = own();
    RegisterClassA(&c);
    AdjustWindowRect(&r, WS_OVERLAPPEDWINDOW, FALSE);
    CreateWindowA("curs", "Pointers", WS_OVERLAPPEDWINDOW | WS_VISIBLE, 200, 100, r.right - r.left, r.bottom - r.top,
                  NULL, NULL, c.hInstance, NULL);
    printf("curs:window-shown\n");
    fflush(stdout);
    while (GetMessageA(&msg, NULL, 0, 0) > 0) DispatchMessageA(&msg);
    return 0;
}
