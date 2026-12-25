/* Files dropped from justOS on two windows: one that takes them as programs
 * always did (WS_EX_ACCEPTFILES, WM_DROPFILES), one as an OLE drop target.
 * They are green and blue, and yellow once they have the files. It first
 * makes the file to drag, a picture all of one colour (its thumbnail is easy
 * to find in the Files app).
 * x86_64-w64-mingw32-gcc -o dropfiles.exe dropfiles.c -lole32 -lgdi32 -lshell32 -luuid */
#define COBJMACROS
#include <initguid.h>
#include <windows.h>
#include <ole2.h>
#include <shlobj.h>
#include <stdio.h>

static HWND windows[2];
static HBRUSH got;

#define say(...) do { printf("drop:" __VA_ARGS__); printf("\n"); fflush(stdout); } while (0)

static void files(const char *how, HDROP drop, HWND hwnd)
{
    char name[MAX_PATH];
    UINT i, n = DragQueryFileA(drop, ~0u, NULL, 0);
    POINT p;

    for (i = 0; i < n; i++)
    {
        DragQueryFileA(drop, i, name, sizeof(name));
        say("%s file %u of %u %s there %d", how, i + 1, n, name, GetFileAttributesA(name) != INVALID_FILE_ATTRIBUTES);
    }
    DragQueryPoint(drop, &p);
    SetClassLongPtrA(hwnd, GCLP_HBRBACKGROUND, (LONG_PTR)got);
    InvalidateRect(hwnd, NULL, TRUE);
}

static HRESULT WINAPI target_QueryInterface(IDropTarget *iface, REFIID iid, void **out)
{
    if (!IsEqualGUID(iid, &IID_IUnknown) && !IsEqualGUID(iid, &IID_IDropTarget))
    {
        *out = NULL;
        return E_NOINTERFACE;
    }
    *out = iface;
    return S_OK;
}

static ULONG WINAPI target_ref(IDropTarget *iface)
{
    return 2;
}

static HRESULT WINAPI target_DragEnter(IDropTarget *iface, IDataObject *data, DWORD keys, POINTL p, DWORD *effect)
{
    FORMATETC format = { CF_HDROP, NULL, DVASPECT_CONTENT, -1, TYMED_HGLOBAL };

    ScreenToClient(windows[1], (POINT *)&p);
    say("ole enter files %d inside %d", IDataObject_QueryGetData(data, &format) == S_OK, p.x >= 0 && p.y >= 0 && p.x < 300 && p.y < 160);
    *effect = DROPEFFECT_COPY;
    return S_OK;
}

static HRESULT WINAPI target_DragOver(IDropTarget *iface, DWORD keys, POINTL p, DWORD *effect)
{
    *effect = DROPEFFECT_COPY;
    return S_OK;
}

static HRESULT WINAPI target_DragLeave(IDropTarget *iface)
{
    say("ole leave");
    return S_OK;
}

static HRESULT WINAPI target_Drop(IDropTarget *iface, IDataObject *data, DWORD keys, POINTL p, DWORD *effect)
{
    FORMATETC format = { CF_HDROP, NULL, DVASPECT_CONTENT, -1, TYMED_HGLOBAL };
    STGMEDIUM medium;
    HRESULT hr = IDataObject_GetData(data, &format, &medium);

    say("ole drop %lx", hr);
    if (SUCCEEDED(hr))
    {
        files("ole", (HDROP)medium.hGlobal, windows[1]);
        ReleaseStgMedium(&medium);
    }
    *effect = DROPEFFECT_COPY;
    return S_OK;
}

static IDropTargetVtbl target_vtbl =
{
    target_QueryInterface, target_ref, target_ref, target_DragEnter, target_DragOver, target_DragLeave, target_Drop
};
static IDropTarget target = { &target_vtbl };

static LRESULT CALLBACK proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp)
{
    if (msg == WM_DROPFILES)
    {
        files("old", (HDROP)wp, hwnd);
        DragFinish((HDROP)wp);
        return 0;
    }
    if (msg == WM_TIMER)
    {
        /* Away from the window of the Files app, that opens in the middle. */
        KillTimer(hwnd, 1);
        SetWindowPos(windows[0], 0, 20, 560, 0, 0, SWP_NOSIZE | SWP_NOZORDER);
        SetWindowPos(windows[1], 0, 1250, 40, 0, 0, SWP_NOSIZE | SWP_NOZORDER);
        say("open");
        return 0;
    }
    if (msg == WM_DESTROY) PostQuitMessage(0);
    return DefWindowProcA(hwnd, msg, wp, lp);
}

/* A picture (QOI) of 64 x 64 pixels, all of one colour. */
static void picture(const char *name)
{
    static const BYTE start[] = { 'q','o','i','f', 0,0,0,64, 0,0,0,64, 3, 0, 0xfe, 0xff, 0x00, 0xfe };
    static const BYTE end[] = { 0,0,0,0,0,0,0,1 };
    int left = 64 * 64 - 1;
    FILE *f = fopen(name, "wb");

    if (!f)
    {
        say("no file");
        return;
    }
    fwrite(start, sizeof(start), 1, f);
    /* The same again, 62 at most at a time. */
    for (; left > 0; left -= 62) fputc(0xc0 | ((left < 62 ? left : 62) - 1), f);
    fwrite(end, sizeof(end), 1, f);
    fclose(f);
}

int main(void)
{
    static const COLORREF colours[] = { RGB(0, 254, 1), RGB(1, 2, 255) };
    WNDCLASSA wc = { 0, proc };
    char name[] = "drop0";
    MSG msg;
    int i;

    OleInitialize(NULL);
    CreateDirectoryA("Z:\\home\\trascina", NULL);
    picture("Z:\\home\\trascina\\una \xe8 (1).qoi");
    got = CreateSolidBrush(RGB(255, 254, 0));
    wc.hCursor = LoadCursorA(NULL, (LPCSTR)IDC_ARROW);
    for (i = 0; i < 2; i++)
    {
        name[4] = '0' + i;
        wc.lpszClassName = name;
        wc.hbrBackground = CreateSolidBrush(colours[i]);
        RegisterClassA(&wc);
        windows[i] = CreateWindowExA(i ? 0 : WS_EX_ACCEPTFILES, name, i ? "OLE" : "Vecchio modo", WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                                     CW_USEDEFAULT, CW_USEDEFAULT, 300, 180, NULL, NULL, NULL, NULL);
    }
    say("target %lx", RegisterDragDrop(windows[1], &target));
    SetTimer(windows[0], 1, 2000, NULL);
    while (GetMessageA(&msg, NULL, 0, 0) > 0)
    {
        TranslateMessage(&msg);
        DispatchMessageA(&msg);
    }
    return 0;
}
