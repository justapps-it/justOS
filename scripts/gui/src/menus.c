/* A window smaller than what it opens, for the parts of a Windows program
 * that leave its window: the menu of its bar, the one of the right button,
 * the list of a box, the icon near the dock's status with its menu, the
 * balloon, a notice in the corner; and a window that the program itself
 * drags. Its content is magenta (ff00fe), its icon green (00fe01), the
 * notice blue (0102ff): the script finds them by colour. */
#include <windows.h>
#include <shellapi.h>
#include <stdarg.h>
#include <stdio.h>

#define WM_TRAY (WM_APP + 1)
#define SHOW 100
#define HIDE 101
#define BALLOON 102
#define NOTICE 103

static HWND top, box, notice;
static NOTIFYICONDATAA icon;

static void say(const char *format, ...)
{
    char text[200];
    va_list args;

    va_start(args, format);
    vsnprintf(text, sizeof(text), format, args);
    va_end(args);
    printf("menus:%s\n", text);
}

/* A menu with `n` lines, and what the script asks for first. */
static HMENU menu(int n)
{
    HMENU m = CreatePopupMenu();
    char text[32];
    int i;

    AppendMenuA(m, MF_STRING, HIDE, "Nascondi");
    AppendMenuA(m, MF_STRING, SHOW, "Mostra");
    AppendMenuA(m, MF_STRING, BALLOON, "Fumetto");
    AppendMenuA(m, MF_STRING, NOTICE, "Avviso");
    for (i = 5; i <= n; i++)
    {
        sprintf(text, "Voce %d", i);
        AppendMenuA(m, MF_STRING, i, text);
    }
    return m;
}

static HICON solid(COLORREF colour)
{
    HDC screen = GetDC(NULL), dc = CreateCompatibleDC(screen);
    ICONINFO info = {TRUE};
    RECT r = {0, 0, 32, 32};
    HBRUSH brush = CreateSolidBrush(colour);
    HICON ret;

    info.hbmColor = CreateCompatibleBitmap(screen, 32, 32);
    info.hbmMask = CreateBitmap(32, 32, 1, 1, NULL);
    SelectObject(dc, info.hbmColor);
    FillRect(dc, &r, brush);
    SelectObject(dc, info.hbmMask);
    PatBlt(dc, 0, 0, 32, 32, BLACKNESS);
    ret = CreateIconIndirect(&info);
    DeleteDC(dc);
    ReleaseDC(NULL, screen);
    return ret;
}

static void popup(HWND hwnd, const char *what)
{
    HMENU m = menu(what[0] == 't' ? 7 : 16);
    POINT p;
    int id;

    GetCursorPos(&p);
    /* As programs do for the menu of their icon, or it would not go when
     * the user presses elsewhere. */
    SetForegroundWindow(hwnd);
    say("%s menu at %d,%d", what, (int)p.x, (int)p.y);
    id = TrackPopupMenu(m, TPM_RETURNCMD | (what[0] == 't' ? TPM_BOTTOMALIGN : 0), p.x, p.y, 0, hwnd, NULL);
    say("%s menu gave %d", what, id);
    PostMessageA(hwnd, WM_NULL, 0, 0);
    if (id) PostMessageA(hwnd, WM_COMMAND, id, 0);
    DestroyMenu(m);
}

static LRESULT CALLBACK notice_proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp)
{
    if (msg == WM_LBUTTONDOWN)
    {
        say("notice pressed");
        ShowWindow(hwnd, SW_HIDE);
        ShowWindow(top, SW_SHOWNORMAL);
        SetForegroundWindow(top);
        return 0;
    }
    if (msg == WM_MOUSEACTIVATE) return MA_NOACTIVATE;
    return DefWindowProcA(hwnd, msg, wp, lp);
}

static LRESULT CALLBACK proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp)
{
    static POINT from, corner;
    static BOOL dragging;
    POINT p;
    RECT r;

    switch (msg)
    {
    case WM_COMMAND:
        if ((HWND)lp == box)
        {
            if (HIWORD(wp) == CBN_DROPDOWN) say("list open");
            if (HIWORD(wp) == CBN_CLOSEUP) say("list closed");
            if (HIWORD(wp) == CBN_SELCHANGE) say("list gave %d", (int)SendMessageA(box, CB_GETCURSEL, 0, 0));
            return 0;
        }
        say("command %d", LOWORD(wp));
        switch (LOWORD(wp))
        {
        case HIDE:
            ShowWindow(hwnd, SW_HIDE);
            break;
        case SHOW:
            ShowWindow(hwnd, SW_SHOWNORMAL);
            SetForegroundWindow(hwnd);
            break;
        case BALLOON:
            icon.uFlags = NIF_INFO;
            strcpy(icon.szInfoTitle, "Menus");
            strcpy(icon.szInfo, "Un messaggio dell'icona");
            say("balloon %d", Shell_NotifyIconA(NIM_MODIFY, &icon));
            break;
        case NOTICE:
            SystemParametersInfoA(SPI_GETWORKAREA, 0, &r, 0);
            say("work area %d,%d %d,%d", (int)r.left, (int)r.top, (int)r.right, (int)r.bottom);
            SetWindowPos(notice, HWND_TOPMOST, r.right - 260, r.bottom - 100, 240, 80, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            break;
        }
        return 0;
    case WM_TRAY:
        if (lp != WM_MOUSEMOVE) say("tray event %x", (int)lp);
        if (lp == WM_RBUTTONUP) popup(hwnd, "tray");
        if (lp == WM_LBUTTONDBLCLK) SendMessageA(hwnd, WM_COMMAND, SHOW, 0);
        return 0;
    case WM_RBUTTONUP:
        popup(hwnd, "right");
        return 0;
    case WM_LBUTTONDOWN:
        GetCursorPos(&from);
        GetWindowRect(hwnd, &r);
        corner.x = r.left;
        corner.y = r.top;
        dragging = TRUE;
        SetCapture(hwnd);
        say("drag from %d,%d", (int)r.left, (int)r.top);
        return 0;
    case WM_MOUSEMOVE:
        if (!dragging) break;
        GetCursorPos(&p);
        SetWindowPos(hwnd, NULL, corner.x + p.x - from.x, corner.y + p.y - from.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        return 0;
    case WM_LBUTTONUP:
        if (!dragging) break;
        dragging = FALSE;
        ReleaseCapture();
        GetWindowRect(hwnd, &r);
        say("drag to %d,%d", (int)r.left, (int)r.top);
        return 0;
    case WM_ACTIVATE:
        say("active %d", LOWORD(wp));
        break;
    case WM_TIMER:
        {
            /* Where it is, when that changed. */
            static RECT was;

            GetWindowRect(hwnd, &r);
            if (r.left != was.left || r.top != was.top) say("at %d,%d", (int)r.left, (int)r.top);
            was = r;
        }
        return 0;
    case WM_DESTROY:
        Shell_NotifyIconA(NIM_DELETE, &icon);
        PostQuitMessage(0);
        return 0;
    }
    return DefWindowProcA(hwnd, msg, wp, lp);
}

int main(void)
{
    WNDCLASSA wc = {0};
    HMENU bar = CreateMenu();
    char text[32];
    MSG msg;
    int i;

    setvbuf(stdout, NULL, _IONBF, 0);
    wc.lpfnWndProc = proc;
    wc.lpszClassName = "menus";
    wc.hCursor = LoadCursorA(NULL, (LPCSTR)IDC_ARROW);
    wc.hbrBackground = CreateSolidBrush(RGB(255, 0, 254));
    RegisterClassA(&wc);
    AppendMenuA(bar, MF_POPUP, (UINT_PTR)menu(24), "File");
    top = CreateWindowExA(0, "menus", "Menus", WS_OVERLAPPEDWINDOW, CW_USEDEFAULT, CW_USEDEFAULT, 320, 200, NULL, bar, NULL, NULL);
    box = CreateWindowExA(0, "COMBOBOX", NULL, WS_CHILD | WS_VISIBLE | CBS_DROPDOWNLIST | WS_VSCROLL, 20, 90, 200, 300, top, NULL, NULL, NULL);
    for (i = 1; i <= 12; i++)
    {
        sprintf(text, "Scelta %d", i);
        SendMessageA(box, CB_ADDSTRING, 0, (LPARAM)text);
    }
    SendMessageA(box, CB_SETCURSEL, 0, 0);

    wc.lpfnWndProc = notice_proc;
    wc.lpszClassName = "notice";
    wc.hbrBackground = CreateSolidBrush(RGB(1, 2, 255));
    RegisterClassA(&wc);
    notice = CreateWindowExA(WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, "notice", "", WS_POPUP, 0, 0, 240, 80, NULL, NULL, NULL, NULL);

    icon.cbSize = sizeof(icon);
    icon.hWnd = top;
    icon.uID = 1;
    icon.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    icon.uCallbackMessage = WM_TRAY;
    icon.hIcon = solid(RGB(0, 254, 1));
    strcpy(icon.szTip, "Menus, il programma di prova");
    say("icon %d", Shell_NotifyIconA(NIM_ADD, &icon));

    ShowWindow(top, SW_SHOW);
    UpdateWindow(top);
    SetTimer(top, 1, 300, NULL);
    say("open");
    while (GetMessageA(&msg, NULL, 0, 0) > 0)
    {
        TranslateMessage(&msg);
        DispatchMessageA(&msg);
    }
    return 0;
}
