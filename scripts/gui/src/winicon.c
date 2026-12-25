/* A program whose file has no icon: it gives one to its window, two orange
 * squares, and changes it to a blue one when a key is pressed. */
#include <windows.h>

static HICON icon(int n, COLORREF ground, COLORREF mark) {
    HDC screen = GetDC(0), dc = CreateCompatibleDC(screen);
    HBITMAP colour = CreateCompatibleBitmap(screen, n, n), mask = CreateBitmap(n, n, 1, 1, NULL);
    RECT all = {0, 0, n, n}, in = {n / 4, n / 4, n * 3 / 4, n * 3 / 4};
    HBRUSH g = CreateSolidBrush(ground), m = CreateSolidBrush(mark);
    ICONINFO info = {TRUE, 0, 0, mask, colour};
    HICON made;
    SelectObject(dc, mask);
    PatBlt(dc, 0, 0, n, n, BLACKNESS);
    SelectObject(dc, colour);
    FillRect(dc, &all, g);
    FillRect(dc, &in, m);
    DeleteDC(dc);
    made = CreateIconIndirect(&info);
    ReleaseDC(0, screen);
    return made;
}

static LRESULT CALLBACK proc(HWND w, UINT msg, WPARAM wp, LPARAM lp) {
    if (msg == WM_KEYDOWN)
        SendMessageA(w, WM_SETICON, ICON_BIG, (LPARAM)icon(64, RGB(0, 90, 255), RGB(255, 255, 255)));
    if (msg == WM_DESTROY) PostQuitMessage(0);
    return DefWindowProcA(w, msg, wp, lp);
}

int WINAPI WinMain(HINSTANCE inst, HINSTANCE prev, LPSTR cmd, int show) {
    WNDCLASSA c = {0};
    MSG m;
    HWND w;
    c.lpfnWndProc = proc;
    c.hInstance = inst;
    c.hCursor = LoadCursorA(NULL, (LPCSTR)IDC_ARROW);
    c.hbrBackground = (HBRUSH)(COLOR_WINDOW + 1);
    c.lpszClassName = "WinIcon";
    RegisterClassA(&c);
    w = CreateWindowA("WinIcon", "Con la sua icona", WS_OVERLAPPEDWINDOW, CW_USEDEFAULT, CW_USEDEFAULT, 420, 260, NULL, NULL, inst, NULL);
    SendMessageA(w, WM_SETICON, ICON_BIG, (LPARAM)icon(64, RGB(255, 100, 0), RGB(255, 255, 255)));
    ShowWindow(w, SW_SHOW);
    while (GetMessageA(&m, NULL, 0, 0)) {
        TranslateMessage(&m);
        DispatchMessageA(&m);
    }
    return 0;
}
