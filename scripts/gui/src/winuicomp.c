/* A window drawn by the Windows App SDK's own compositor (WinUI 3 without
 * XAML): its message queue, a visual of one colour, the island that holds it
 * and the bridge that puts the island in a window; then the visual shows a
 * surface drawn with Direct3D, of two colours, as XAML's texts and pictures
 * are. Each step says how it went.
 * winuicomp.exe <folder of the SDK's libraries>
 * It runs from a copy in that folder, with a manifest that names the SDK's
 * classes, as a program that brings the SDK with it has.
 * The interfaces are called by their place, as MinGW has no declarations of
 * them: the numbers are those of Microsoft.UI.winmd. */
#define COBJMACROS
#define INITGUID
#include <windows.h>
#include <d3d11.h>
#include <psapi.h>
#include <tlhelp32.h>
#include <shellapi.h>
#include <roapi.h>
#include <winstring.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef HRESULT (WINAPI *get_factory)( HSTRING, IUnknown ** );

typedef struct { float x, y; } vec2;
typedef struct { INT32 x, y, width, height; } rect32;

#define CALL(obj, slot, ...) \
    ((HRESULT (WINAPI *)())(*(void ***)(obj))[slot])( obj, ##__VA_ARGS__ )

static const WCHAR *libraries[] = { L"CoreMessagingXP.dll", L"dcompi.dll", L"Microsoft.UI.dll", L"Microsoft.UI.Input.dll",
                                    L"Microsoft.UI.Windowing.Core.dll", L"Microsoft.UI.Windowing.dll", L"dwmcorei.dll",
                                    L"wuceffectsi.dll" };
static HMODULE modules[ARRAYSIZE(libraries)];
static HRESULT (WINAPI *pRoInitialize)( RO_INIT_TYPE );
static HRESULT (WINAPI *pWindowsCreateString)( const WCHAR *, UINT32, HSTRING * );
static int bad;
static volatile LONG steps;  /* what said() has said: the watcher looks whether it goes on */

static void said( const char *what, HRESULT hr )
{
    printf( "wc: %s %s %08lx\n", SUCCEEDED(hr) ? "ok" : "BAD", what, hr );
    fflush( stdout );
    if (FAILED(hr)) bad++;
    InterlockedIncrement( &steps );
}

/* An address as module+offset, and the exported function before it. */
static void print_address( DWORD64 addr )
{
    IMAGE_EXPORT_DIRECTORY *exports;
    const IMAGE_NT_HEADERS *nt;
    const char *best = NULL;
    char name[MAX_PATH];
    DWORD best_rva = 0, rva, i, *funcs, *names;
    HMODULE module;
    WORD *ordinals;

    if (!GetModuleHandleExW( GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                             (const WCHAR *)addr, &module ))
    {
        printf( "wc:   %llx\n", addr );
        return;
    }
    GetModuleBaseNameA( GetCurrentProcess(), module, name, MAX_PATH );
    nt = (const IMAGE_NT_HEADERS *)((char *)module + ((IMAGE_DOS_HEADER *)module)->e_lfanew);
    rva = addr - (DWORD64)module;
    if (nt->OptionalHeader.DataDirectory[0].VirtualAddress)
    {
        exports = (void *)((char *)module + nt->OptionalHeader.DataDirectory[0].VirtualAddress);
        funcs = (void *)((char *)module + exports->AddressOfFunctions);
        names = (void *)((char *)module + exports->AddressOfNames);
        ordinals = (void *)((char *)module + exports->AddressOfNameOrdinals);
        for (i = 0; i < exports->NumberOfNames; i++)
        {
            DWORD at = funcs[ordinals[i]];
            if (at > rva || at < best_rva) continue;
            best_rva = at;
            best = (char *)module + names[i];
        }
    }
    printf( "wc:   %s+%lx", name, rva );
    if (best && rva - best_rva < 0x1000) printf( " %s+%lx", best, rva - best_rva );
    printf( "\n" );
}

/* Where every thread waits, if nothing has gone on for a while. */
static DWORD WINAPI watcher( void *arg )
{
    THREADENTRY32 entry = { sizeof(entry) };
    HANDLE snapshot, thread;
    LONG before;

    do
    {
        before = steps;
        Sleep( 12000 );
        if (steps == -1) return 0;
    } while (steps != before);

    snapshot = CreateToolhelp32Snapshot( TH32CS_SNAPTHREAD, 0 );
    if (!Thread32First( snapshot, &entry )) return 0;
    do
    {
        static CONTEXT context;
        DWORD64 args[4];
        int depth;

        if (entry.th32OwnerProcessID != GetCurrentProcessId() || entry.th32ThreadID == GetCurrentThreadId()) continue;
        if (!(thread = OpenThread( THREAD_ALL_ACCESS, FALSE, entry.th32ThreadID ))) continue;
        SuspendThread( thread );
        context.ContextFlags = CONTEXT_FULL;
        GetThreadContext( thread, &context );
        ResumeThread( thread );
        args[0] = context.R10; args[1] = context.Rdx; args[2] = context.R8; args[3] = context.R9;
        printf( "wc: thread %04lx (%llx %llx %llx %llx)\n", entry.th32ThreadID, args[0], args[1], args[2], args[3] );
        for (depth = 0; depth < 26 && context.Rip; depth++)
        {
            DWORD64 base, frame;
            RUNTIME_FUNCTION *func;
            void *data;

            print_address( context.Rip );
            if ((func = RtlLookupFunctionEntry( context.Rip, &base, NULL )))
                RtlVirtualUnwind( UNW_FLAG_NHANDLER, base, context.Rip, func, &context, &data, &frame, NULL );
            else
            {
                if (IsBadReadPtr( (void *)context.Rsp, 8 )) break;
                context.Rip = *(DWORD64 *)context.Rsp;
                context.Rsp += 8;
            }
        }
        fflush( stdout );
        CloseHandle( thread );
    } while (Thread32Next( snapshot, &entry ));
    printf( "wc: watched\n" );
    fflush( stdout );
    return 0;
}

static IUnknown *factory( const WCHAR *name )
{
    IUnknown *ret = NULL;
    HSTRING str;
    HRESULT hr = E_FAIL;
    unsigned int i;

    pWindowsCreateString( name, wcslen( name ), &str );
    for (i = 0; i < ARRAYSIZE(libraries) && !ret; i++)
    {
        get_factory get = (get_factory)(void *)GetProcAddress( modules[i], "DllGetActivationFactory" );
        if (get && SUCCEEDED(hr = get( str, &ret ))) printf( "wc: %ls is in %ls\n", name, libraries[i] );
        else ret = NULL;
    }
    if (!ret) said( "factory", hr );
    return ret;
}

static void *query( void *obj, const WCHAR *iid, const char *what )
{
    void *ret = NULL;
    GUID guid;
    HRESULT hr;

    if (!obj) return NULL;
    IIDFromString( iid, &guid );
    hr = IUnknown_QueryInterface( (IUnknown *)obj, &guid, &ret );
    said( what, hr );
    return FAILED(hr) ? NULL : ret;
}

static void pump( DWORD ms )
{
    DWORD end = GetTickCount() + ms;
    MSG msg;

    while ((int)(end - GetTickCount()) > 0)
    {
        while (PeekMessageW( &msg, 0, 0, 0, PM_REMOVE ))
        {
            TranslateMessage( &msg );
            DispatchMessageW( &msg );
        }
        MsgWaitForMultipleObjects( 0, NULL, FALSE, 50, QS_ALLINPUT );
    }
}

/* The manifest, from the list of classes in the SDK's package, two folders up. */
static BOOL write_manifest( const WCHAR *dir, const WCHAR *name )
{
    WCHAR path[MAX_PATH];
    char *text, *p, *end;
    FILE *in, *out;
    size_t len;
    int classes = 0;

    swprintf( path, MAX_PATH, L"%ls\\..\\..\\package.appxfragment", dir );
    if (!(in = _wfopen( path, L"rb" ))) return FALSE;
    if (!(out = _wfopen( name, L"wb" ))) return FALSE;
    text = calloc( 1, 1 << 20 );
    len = fread( text, 1, (1 << 20) - 1, in );
    fclose( in );
    fprintf( out, "<?xml version=\"1.0\" encoding=\"utf-8\" standalone=\"yes\"?>\n"
             "<assembly manifestVersion=\"1.0\" xmlns=\"urn:schemas-microsoft-com:asm.v1\">\n"
             "<assemblyIdentity version=\"1.0.0.0\" name=\"winuicomp\"/>\n" );
    for (p = text; p < text + len && (p = strstr( p, "<Path>" )); )
    {
        char *next;

        p += 6;
        if (!(end = strstr( p, "</Path>" ))) break;
        fprintf( out, "<file name=\"%.*s\">\n", (int)(end - p), p );
        p = end;
        if (!(next = strstr( p, "<Path>" ))) next = text + len;
        while ((p = strstr( p, "ActivatableClassId=\"" )) && p < next)
        {
            p += 20;
            end = strchr( p, '"' );
            fprintf( out, "<activatableClass name=\"%.*s\" threadingModel=\"both\" xmlns=\"urn:schemas-microsoft-com:winrt.v1\"/>\n",
                     (int)(end - p), p );
            p = end;
            classes++;
        }
        fprintf( out, "</file>\n" );
        p = next;
    }
    fprintf( out, "</assembly>\n" );
    fclose( out );
    printf( "wc: %d classes\n", classes );
    fflush( stdout );
    return classes > 0;
}

/* Starts the copy, with the same output, and waits for it. */
static int run_copy( const WCHAR *dir )
{
    WCHAR self[MAX_PATH], copy[MAX_PATH], manifest[MAX_PATH], cmdline[2 * MAX_PATH];
    STARTUPINFOW si = { sizeof(si) };
    PROCESS_INFORMATION pi;
    DWORD code = 99;

    GetModuleFileNameW( NULL, self, MAX_PATH );
    swprintf( copy, MAX_PATH, L"%ls\\winuicomp.exe", dir );
    swprintf( manifest, MAX_PATH, L"%ls.manifest", copy );
    if (!write_manifest( dir, manifest ) || !CopyFileW( self, copy, FALSE )) return 3;
    swprintf( cmdline, 2 * MAX_PATH, L"\"%ls\" \"%ls\" run", copy, dir );
    if (!CreateProcessW( copy, cmdline, NULL, NULL, TRUE, 0, NULL, dir, &si, &pi )) return 4;
    if (WaitForSingleObject( pi.hProcess, GetEnvironmentVariableW( L"WC_BACKDROP", self, MAX_PATH ) ? 300000 : 90000 )) TerminateProcess( pi.hProcess, 98 );
    GetExitCodeProcess( pi.hProcess, &code );
    /* The words the steps wait for, so that they do not wait for one that fell. */
    printf( "wc: ended with %lx%s\n", code, code > 1 ? ", no surface shown" : "" );
    return code;
}

/* A brush of a surface drawn here: the left half blue, the right one yellow. */
static void *surface_brush( void *compositor, vec2 size )
{
    static const D3D_FEATURE_LEVEL level = D3D_FEATURE_LEVEL_11_0;
    void *interop, *graphics = NULL, *surface = NULL, *drawing, *any, *brush = NULL;
    UINT32 *pixels, x, y, width = size.x, height = size.y;
    ID3D11DeviceContext *context;
    ID3D11Resource *texture;
    ID3D11Device *device;
    IDXGISurface *target;
    POINT at = { 0, 0 };
    D3D11_BOX box;
    HRESULT hr;

    hr = D3D11CreateDevice( NULL, D3D_DRIVER_TYPE_HARDWARE, NULL, D3D11_CREATE_DEVICE_BGRA_SUPPORT, &level, 1,
                            D3D11_SDK_VERSION, &device, NULL, &context );
    said( "D3D11CreateDevice", hr );
    if (FAILED(hr) || !(interop = query( compositor, L"{fab19398-6d19-4d8a-b752-8f096c396069}", "ICompositorInterop" ))) return NULL;
    said( "CreateGraphicsDevice", hr = CALL( interop, 3, device, &graphics ) );
    if (FAILED(hr)) return NULL;
    /* BGRA, premultiplied */
    said( "CreateDrawingSurface", hr = ((HRESULT (WINAPI *)( void *, vec2, INT32, INT32, void ** ))(*(void ***)graphics)[6])(
            graphics, size, 87, 1, &surface ) );
    if (FAILED(hr) || !(drawing = query( surface, L"{2d6355c2-ad57-4eae-92e4-4c3eff65d578}", "drawing interop" ))) return NULL;
    said( "BeginDraw", hr = CALL( drawing, 3, NULL, &IID_IDXGISurface, &target, &at ) );
    if (FAILED(hr)) return NULL;
    printf( "wc: to draw at %ld,%ld\n", at.x, at.y );
    pixels = malloc( width * height * 4 );
    for (y = 0; y < height; y++)
        for (x = 0; x < width; x++) pixels[y * width + x] = x < width / 2 ? 0xff2040a0 : 0xffe0c020;
    said( "its texture", hr = IDXGISurface_QueryInterface( target, &IID_ID3D11Resource, (void **)&texture ) );
    if (SUCCEEDED(hr))
    {
        box.left = at.x;
        box.top = at.y;
        box.front = 0;
        box.right = at.x + width;
        box.bottom = at.y + height;
        box.back = 1;
        ID3D11DeviceContext_UpdateSubresource( context, texture, 0, &box, pixels, width * 4, 0 );
        ID3D11Resource_Release( texture );
    }
    IDXGISurface_Release( target );
    said( "EndDraw", CALL( drawing, 4 ) );
    if ((any = query( surface, L"{9ec612c3-a5d2-4f97-9df3-6b49ce736215}", "ICompositionSurface" )))
        said( "CreateSurfaceBrush", CALL( compositor, 24, any, &brush ) );
    return brush ? query( brush, L"{483924e7-99a5-5377-968b-dec6d40bbccd}", "its ICompositionBrush" ) : NULL;
}

/* What is behind an island: a brush of Windows' own compositor, as programs
 * with a transparent window put (green here), then Mica. */
static void backdrop( void *island, void *sprite )
{
    struct { DWORD size; int thread, apartment; } options = { sizeof(options), 2, 0 };
    HRESULT (WINAPI *create)( const void *, void ** );
    HRESULT (WINAPI *activate)( HSTRING, void ** );
    HSTRING name;
    void *target, *visual, *compositor, *brush = NULL, *brush_base, *mica, *inst = NULL, *controller = NULL;
    vec2 size = { 250, 300 };
    boolean done = FALSE;

    create = (void *)GetProcAddress( LoadLibraryW( L"coremessaging.dll" ), "CreateDispatcherQueueController" );
    said( "a queue of Windows", create( &options, &controller ) );
    if ((visual = query( sprite, L"{c0eeab6c-c897-5ac6-a1c9-63abd5055b9b}", "IVisual" )))
        said( "half the size", ((HRESULT (WINAPI *)( void *, vec2 ))(*(void ***)visual)[36])( visual, size ) );
    if (!(target = query( island, L"{397dafe4-b6c2-5bb9-951d-f5707de8b7bc}", "ICompositionSupportsSystemBackdrop" ))) return;
    activate = (void *)GetProcAddress( GetModuleHandleW( L"combase.dll" ), "RoActivateInstance" );
    pWindowsCreateString( L"Windows.UI.Composition.Compositor", 33, &name );
    said( "Windows' compositor", activate( name, &inst ) );
    if ((compositor = query( inst, L"{b403ca50-7f8c-4e83-985f-cc45060036d8}", "its ICompositor" )))
        said( "its CreateColorBrush", CALL( compositor, 8, 0x4060c0ffu, &brush ) );
    if ((brush_base = query( brush, L"{ab0d7608-30c0-40e9-b568-b60a6bd1fb46}", "its brush" )))
        said( "put_SystemBackdrop", CALL( target, 7, brush_base ) );
    pump( 3000 );
    printf( "wc: backdrop, %d bad\n", bad );
    fflush( stdout );
    pump( 20000 );
    said( "no SystemBackdrop", CALL( target, 7, NULL ) );
    if ((mica = factory( L"Microsoft.UI.Composition.SystemBackdrops.MicaController" )))
    {
        inst = NULL;
        said( "new MicaController", CALL( mica, 6, &inst ) );
        if ((mica = query( inst, L"{9c56fe7c-98eb-5f89-ad97-dad57fc30c8c}", "its targets" )))
        {
            void *config = NULL, *statics = factory( L"Microsoft.UI.Composition.SystemBackdrops.SystemBackdropConfiguration" );

            if (statics) said( "its configuration", CALL( statics, 6, &config ) );
            if ((config = query( config, L"{ebcce1b9-0e0c-5431-ab0e-00f3f0669962}", "ISystemBackdropConfiguration" )))
                said( "SetSystemBackdropConfiguration", CALL( mica, 10, config ) );
            said( "AddSystemBackdropTarget", CALL( mica, 7, target, &done ) );
            printf( "wc: Mica %s\n", done ? "taken" : "refused" );
        }
    }
    pump( 3000 );
    printf( "wc: mica, %d bad\n", bad );
    fflush( stdout );
    pump( 20000 );
}

int main(void)
{
    static const rect32 place = { 0, 0, 500, 300 };
    void *statics, *controller = NULL, *inst = NULL, *compositor, *sprite = NULL, *visual, *brush = NULL, *brush_base;
    void *island = NULL, *bridge = NULL, *site;
    WNDCLASSW cls = { .lpfnWndProc = DefWindowProcW, .lpszClassName = L"winuicomp", .hbrBackground = (HBRUSH)(COLOR_WINDOW + 1) };
    WCHAR **argv, path[MAX_PATH];
    vec2 size = { 500, 300 };
    unsigned int i;
    HRESULT hr;
    HWND hwnd;
    int argc;

    argv = CommandLineToArgvW( GetCommandLineW(), &argc );
    if (argc < 2) return 2;
    if (argc < 3) return run_copy( argv[1] );
    pRoInitialize = (void *)GetProcAddress( LoadLibraryW( L"combase.dll" ), "RoInitialize" );
    pWindowsCreateString = (void *)GetProcAddress( GetModuleHandleW( L"combase.dll" ), "WindowsCreateString" );
    CreateThread( NULL, 0, watcher, NULL, 0, NULL );
    said( "RoInitialize", pRoInitialize( RO_INIT_SINGLETHREADED ) );
    SetProcessDPIAware();
    SetDllDirectoryW( argv[1] );
    for (i = 0; i < ARRAYSIZE(libraries); i++)
    {
        swprintf( path, MAX_PATH, L"%ls\\%ls", argv[1], libraries[i] );
        modules[i] = LoadLibraryExW( path, NULL, LOAD_WITH_ALTERED_SEARCH_PATH );
        printf( "wc: %s %ls, error %lu\n", modules[i] ? "ok" : "BAD", libraries[i], modules[i] ? 0 : GetLastError() );
        if (!modules[i]) bad++;
    }
    fflush( stdout );

    cls.hInstance = GetModuleHandleW( NULL );
    RegisterClassW( &cls );
    hwnd = CreateWindowW( L"winuicomp", L"winuicomp", WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_VISIBLE, 100, 100, 700, 500, 0, 0, 0, 0 );

    if ((statics = query( factory( L"Microsoft.UI.Dispatching.DispatcherQueueController" ),
                          L"{f18d6145-722b-593d-bcf2-a61e713f0037}", "queue statics" )))
        said( "CreateOnCurrentThread", CALL( statics, 7, &controller ) );
    pump( 200 );

    if ((statics = factory( L"Microsoft.UI.Composition.Compositor" )))
    {
        hr = CALL( statics, 6, &inst );
        said( "new Compositor", hr );
        if (FAILED(hr)) inst = NULL;
    }
    if (!(compositor = query( inst, L"{95213c13-c4cb-57de-b267-d21ab901ae38}", "ICompositor" ))) goto done;
    pump( 500 );

    said( "CreateSpriteVisual", CALL( compositor, 22, &sprite ) );
    if (!(visual = query( sprite, L"{c0eeab6c-c897-5ac6-a1c9-63abd5055b9b}", "IVisual" ))) goto done;
    said( "put_Size", ((HRESULT (WINAPI *)( void *, vec2 ))(*(void ***)visual)[36])( visual, size ) );
    said( "CreateColorBrush", CALL( compositor, 8, 0x40a020ffu, &brush ) );  /* A, R, G, B from the lowest byte */
    if (brush)
    {
        void *mine = query( sprite, L"{7e964632-45e4-5761-806d-5b4022c14f26}", "ISpriteVisual" );
        brush_base = query( brush, L"{483924e7-99a5-5377-968b-dec6d40bbccd}", "ICompositionBrush" );
        if (mine && brush_base) said( "put_Brush", CALL( mine, 7, brush_base ) );
    }
    pump( 500 );

    if ((statics = query( factory( L"Microsoft.UI.Content.ContentIsland" ), L"{7b9eb7cc-8c43-5e0a-ab23-ab48628fd223}", "island statics" )))
        said( "ContentIsland.Create", CALL( statics, 6, visual, &island ) );
    if ((statics = query( factory( L"Microsoft.UI.Content.DesktopChildSiteBridge" ), L"{ab6b82de-6a47-5de3-a860-613c8db679ab}", "bridge statics" )))
        said( "DesktopChildSiteBridge.Create", CALL( statics, 6, compositor, (UINT64)(ULONG_PTR)hwnd, &bridge ) );
    if ((site = query( bridge, L"{f0ae8750-905c-50a2-8a12-4545c6245bb4}", "IDesktopSiteBridge" )) && island)
    {
        said( "Connect", CALL( site, 9, island ) );
        said( "MoveAndResize", CALL( site, 13, &place ) );
        said( "Show", CALL( site, 17 ) );
    }
done:
    steps = -1;
    printf( "wc: %d bad\nwc: shown\n", bad );
    fflush( stdout );
    if (GetEnvironmentVariableW( L"WC_BACKDROP", path, MAX_PATH ) && island && sprite) backdrop( island, sprite );
    pump( 28000 );
    /* What was made is drawn by itself; if it is not, is it when asked for? */
    if (compositor && (statics = query( compositor, L"{bb52d644-a030-5c19-b883-577ded739ae7}", "ICompositor5" )))
    {
        void *action = NULL, *info;
        int status = -1;

        SetWindowTextW( hwnd, L"asked for a picture" );
        said( "RequestCommitAsync", CALL( statics, 25, &action ) );
        pump( 3000 );
        if ((info = query( action, L"{00000036-0000-0000-c000-000000000046}", "IAsyncInfo" ))) CALL( info, 7, &status );
        printf( "wc: commit %s\n", status == 1 ? "drawn" : status == 0 ? "still waiting" : "failed" );
        fflush( stdout );
    }
    pump( 10000 );
    if (sprite && (brush = surface_brush( compositor, size )))
    {
        statics = query( sprite, L"{7e964632-45e4-5761-806d-5b4022c14f26}", "ISpriteVisual" );
        said( "put_Brush of the surface", CALL( statics, 7, brush ) );
    }
    printf( "wc: surface shown, %d bad\n", bad );
    fflush( stdout );
    pump( 12000 );
    return bad != 0;
}
