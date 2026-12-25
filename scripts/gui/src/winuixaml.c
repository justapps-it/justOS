/* A window of WinUI 3 with XAML, as PowerToys' are: an Application, a Window
 * with a blue page, a text, a button, a box to write in, and others; with WX_MICA, its
 * page is transparent on Mica; WX_NOBOX leaves the box out;
 * WX_CONTROLS tries the controls first. Each step says how it went.
 * winuixaml.exe <native folders of the SDK's packages: its compositor's, its
 * foundation's, WinUI's>
 * It runs from a copy in the first, with the libraries of the others and a
 * manifest that names their classes, as a program that brings the SDK with it.
 * The interfaces are called by their place, as MinGW has no declarations of
 * them: the numbers are those of Microsoft.UI.Xaml.winmd. */
#define COBJMACROS
#define INITGUID
#include <windows.h>
#include <roapi.h>
#include <winstring.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define CALL(obj, slot, ...) \
    ((HRESULT (WINAPI *)())(*(void ***)(obj))[slot])( obj, ##__VA_ARGS__ )

static int bad;

static HRESULT said( const char *what, HRESULT hr )
{
    printf( "wx: %s %s %08lx\n", SUCCEEDED(hr) ? "ok" : "BAD", what, hr );
    fflush( stdout );
    if (FAILED(hr)) bad++;
    return hr;
}

static HSTRING str( const WCHAR *s )
{
    HSTRING ret;
    WindowsCreateString( s, wcslen( s ), &ret );
    return ret;
}

static void *factory( const WCHAR *name, const WCHAR *iid )
{
    void *ret = NULL;
    char what[128];
    GUID guid;

    IIDFromString( iid, &guid );
    sprintf( what, "%ls", name );
    said( what, RoGetActivationFactory( str( name ), &guid, &ret ) );
    return ret;
}

static void *query( void *obj, const WCHAR *iid, const char *what )
{
    void *ret = NULL;
    GUID guid;

    if (!obj) return NULL;
    IIDFromString( iid, &guid );
    if (FAILED(said( what, IUnknown_QueryInterface( (IUnknown *)obj, &guid, &ret ) ))) return NULL;
    return ret;
}

/* The manifest, from the lists of classes in the packages, two folders up. */
static BOOL write_manifest( WCHAR **dirs, int count, const WCHAR *name )
{
    char *text = malloc( 1 << 20 ), *p, *end;
    WCHAR path[MAX_PATH];
    FILE *in, *out;
    int classes = 0, i;
    size_t len;

    if (!(out = _wfopen( name, L"wb" ))) return FALSE;
    fprintf( out, "<?xml version=\"1.0\" encoding=\"utf-8\" standalone=\"yes\"?>\n"
             "<assembly manifestVersion=\"1.0\" xmlns=\"urn:schemas-microsoft-com:asm.v1\">\n"
             "<assemblyIdentity version=\"1.0.0.0\" name=\"winuixaml\"/>\n" );
    for (i = 0; i < count; i++)
    {
        swprintf( path, MAX_PATH, L"%ls\\..\\..\\package.appxfragment", dirs[i] );
        if (!(in = _wfopen( path, L"rb" )))
        {
            printf( "wx: BAD no %ls\n", path );
            return FALSE;
        }
        memset( text, 0, 1 << 20 );
        len = fread( text, 1, (1 << 20) - 1, in );
        fclose( in );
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
    }
    fprintf( out, "</assembly>\n" );
    fclose( out );
    free( text );
    printf( "wx: %d classes\n", classes );
    fflush( stdout );
    return classes > 0;
}

/* Starts the copy, with the same output, and waits for it. */
static int run_copy( WCHAR **dirs, int count )
{
    WCHAR self[MAX_PATH], copy[MAX_PATH], path[MAX_PATH], from[MAX_PATH], cmdline[2 * MAX_PATH];
    STARTUPINFOW si = { sizeof(si) };
    WIN32_FIND_DATAW found;
    PROCESS_INFORMATION pi;
    DWORD code = 99;
    HANDLE find;
    int i;

    for (i = 1; i < count; i++)
    {
        swprintf( path, MAX_PATH, L"%ls\\*", dirs[i] );
        if ((find = FindFirstFileW( path, &found )) == INVALID_HANDLE_VALUE) continue;
        do
        {
            swprintf( from, MAX_PATH, L"%ls\\%ls", dirs[i], found.cFileName );
            swprintf( path, MAX_PATH, L"%ls\\%ls", dirs[0], found.cFileName );
            if (found.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY)
            {
                /* The words of each language. */
                if (_wcsicmp( found.cFileName, L"en-US" )) continue;
                CreateDirectoryW( path, NULL );
                wcscat( from, L"\\Microsoft.ui.xaml.dll.mui" );
                wcscat( path, L"\\Microsoft.ui.xaml.dll.mui" );
            }
            CopyFileW( from, path, TRUE );
        } while (FindNextFileW( find, &found ));
        FindClose( find );
    }
    GetModuleFileNameW( NULL, self, MAX_PATH );
    swprintf( copy, MAX_PATH, L"%ls\\winuixaml.exe", dirs[0] );
    swprintf( path, MAX_PATH, L"%ls.manifest", copy );
    /* The pages of the controls, which a program has in its own resources. */
    swprintf( from, MAX_PATH, L"%ls\\Microsoft.UI.Xaml.Controls.pri", dirs[0] );
    swprintf( cmdline, MAX_PATH, L"%ls\\resources.pri", dirs[0] );
    CopyFileW( from, cmdline, FALSE );
    if (!write_manifest( dirs, count, path ) || !CopyFileW( self, copy, FALSE )) return 3;
    swprintf( cmdline, 2 * MAX_PATH, L"\"%ls\"", copy );
    if (!CreateProcessW( copy, cmdline, NULL, NULL, TRUE, 0, NULL, dirs[0], &si, &pi )) return 4;
    if (WaitForSingleObject( pi.hProcess, 300000 )) TerminateProcess( pi.hProcess, 98 );
    GetExitCodeProcess( pi.hProcess, &code );
    /* The words the steps wait for, so that they do not wait for one that fell. */
    printf( "wx: ended with %lx%s\n", code, code > 1 ? ", no window-shown" : "" );
    return code;
}

/* The two functions the SDK calls: at the start, then from the queue. */

static HRESULT WINAPI fn_QueryInterface( void *iface, REFIID iid, void **out )
{
    static const GUID marshal = { 0x00000003, 0, 0, { 0xc0, 0, 0, 0, 0, 0, 0, 0x46 } };
    *out = NULL;
    if (IsEqualGUID( iid, &marshal )) return E_NOINTERFACE;
    *out = iface;
    return S_OK;
}
static ULONG WINAPI fn_AddRef( void *iface ) { return 2; }
static ULONG WINAPI fn_Release( void *iface ) { return 1; }

/* The controls a page may have, one at a time. */
static void try_controls( void *reader )
{
    static const WCHAR *controls[] =
    {
        L"TextBox", L"TextBox Text='a'", L"TextBox Width='300'", L"TextBox PlaceholderText='a'", L"PasswordBox", L"RichEditBox",
        L"RichTextBlock", L"AutoSuggestBox", L"ComboBox", L"CheckBox Content='a'", L"ToggleSwitch", L"Slider", L"ListView",
        L"GridView", L"ScrollViewer", L"FontIcon Glyph='a'", L"SymbolIcon Symbol='Save'", L"HyperlinkButton Content='a'",
        L"Image Source='ms-appx:///none.png'", L"Pivot", L"Frame", L"ItemsControl", L"DatePicker", L"CalendarView", L"Canvas",
        L"Viewbox", L"Path Data='M 0,0 L 10,10'", L"Ellipse Fill='Red'", L"MediaPlayerElement", L"SwapChainPanel", L"CommandBar",
        L"ProgressRing", L"NavigationView", L"InfoBar", L"NumberBox", L"TreeView", L"TabView",
    };
    WCHAR xaml[512];
    void *content;
    HRESULT hr;
    int i;

    for (i = 0; i < ARRAYSIZE(controls); i++)
    {
        swprintf( xaml, ARRAYSIZE(xaml), L"<%ls xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'/>", controls[i] );
        content = NULL;
        hr = CALL( reader, 6, str( xaml ), &content );
        printf( "wx: control %ls %08lx\n", controls[i], hr );
        fflush( stdout );
    }
    printf( "wx: controls-tried\n" );
    fflush( stdout );
}

/* The Application of a program: Windows' own with one thing added, as the
 * tools of Microsoft write it for every program: the types of the controls
 * that are not in XAML itself, which the pictures of the others name too. */
static void *app_inner, *app_types, *app_instance;

static HRESULT WINAPI app_QueryInterface( void *iface, REFIID iid, void **out )
{
    static const GUID types = { 0xa96251f0, 0x2214, 0x5d53, { 0x87, 0x46, 0xce, 0x99, 0xa2, 0x59, 0x3c, 0xd7 } };
    static const GUID inspectable = { 0xaf86e2e0, 0xb12d, 0x4c6a, { 0x9c, 0x5a, 0xd7, 0xaa, 0x65, 0x10, 0x1e, 0x90 } };

    *out = NULL;
    if (IsEqualGUID( iid, &IID_IUnknown ) || IsEqualGUID( iid, &inspectable ))
    {
        *out = iface;
        return S_OK;
    }
    if (IsEqualGUID( iid, &types ) && app_types) return IUnknown_QueryInterface( (IUnknown *)app_types, iid, out );
    if (!app_inner) return E_NOINTERFACE;
    return IUnknown_QueryInterface( (IUnknown *)app_inner, iid, out );
}
static HRESULT WINAPI app_GetIids( void *iface, ULONG *count, void **iids ) { *count = 0; *iids = NULL; return S_OK; }
static HRESULT WINAPI app_GetRuntimeClassName( void *iface, HSTRING *name ) { *name = str( L"winuixaml.App" ); return S_OK; }
static HRESULT WINAPI app_GetTrustLevel( void *iface, int *level ) { *level = 0; return S_OK; }
static ULONG WINAPI fn_AddRef( void *iface );
static ULONG WINAPI fn_Release( void *iface );
static void *app_vtbl[] = { app_QueryInterface, fn_AddRef, fn_Release, app_GetIids, app_GetRuntimeClassName, app_GetTrustLevel };
static void **app_outer = app_vtbl;

/* What a program has in its App.xaml: <XamlControlsResources/>. */
static void add_controls(void)
{
    void *app, *resources = NULL, *list = NULL, *controls = NULL, *dictionary;

    if (!(app = query( app_instance, L"{06a8f4e7-1146-55af-820d-ebd55643b021}", "IApplication" ))) return;
    said( "its Resources", CALL( app, 6, &resources ) );
    if (!resources) return;
    said( "their MergedDictionaries", CALL( resources, 8, &list ) );
    said( "new XamlControlsResources", RoActivateInstance( str( L"Microsoft.UI.Xaml.Controls.XamlControlsResources" ),
                                                           (IInspectable **)&controls ) );
    if ((dictionary = query( controls, L"{1b690975-a710-5783-a6e1-15836f6186c2}", "IResourceDictionary" )) && list)
        said( "Append", CALL( list, 13, dictionary ) );
}

/* What the mouse and the keyboard do in the page. */
static void *box;

static HRESULT WINAPI saw_QueryInterface( void *iface, REFIID iid, void **out )
{
    static const GUID known[] =
    {
        { 0x94ea2b94, 0xe9cc, 0x49e0, { 0xc0, 0xff, 0xee, 0x64, 0xca, 0x8f, 0x5b, 0x90 } },    /* IAgileObject */
        /* the handlers of a pointer, of what a control does and of a new text */
        { 0x5d8ddcff, 0x45d8, 0x5e7c, { 0x9b, 0x8b, 0xc4, 0x1d, 0x28, 0x93, 0xc6, 0xa1 } },
        { 0xa48a71e1, 0x8bb4, 0x5597, { 0x9e, 0x31, 0x90, 0x3a, 0x3f, 0x6a, 0x04, 0xfb } },
        /* a tap, a double one, one of the second button */
        { 0xb60074f3, 0x125b, 0x534e, { 0x8f, 0x9c, 0x97, 0x69, 0xbd, 0x3f, 0x0f, 0x64 } },
        { 0xf7a501b9, 0xe277, 0x5611, { 0x87, 0xb0, 0x0e, 0x06, 0x07, 0x62, 0x21, 0x83 } },
        { 0x5070e32f, 0x3dc7, 0x56cf, { 0x8f, 0xdd, 0xde, 0x1b, 0x40, 0xd0, 0xb4, 0x72 } },
        { 0xdae23d85, 0x69ca, 0x5bdf, { 0x80, 0x5b, 0x61, 0x61, 0xa3, 0xa2, 0x15, 0xcc } },
    };
    int i;

    *out = iface;
    if (IsEqualGUID( iid, &IID_IUnknown )) return S_OK;
    for (i = 0; i < ARRAYSIZE(known); i++) if (IsEqualGUID( iid, &known[i] )) return S_OK;
    *out = NULL;
    return E_NOINTERFACE;
}

static HRESULT WINAPI saw( void **iface, void *sender, void *args );
static void *saw_vtbl[] = { saw_QueryInterface, fn_AddRef, fn_Release, saw };
static struct { void **vtbl; const char *what; }
    entered = { saw_vtbl, "pointer-over-the-button" }, clicked = { saw_vtbl, "button-clicked" },
    tapped = { saw_vtbl, "tapped" }, tapped_twice = { saw_vtbl, "tapped-twice" }, right_tapped = { saw_vtbl, "right-tapped" },
    moved = { saw_vtbl, "pointer-at" }, focused = { saw_vtbl, "box-focused" }, written = { saw_vtbl, "box-has" };

static HRESULT WINAPI saw( void **iface, void *sender, void *args )
{
    const char *what = ((struct { void **vtbl; const char *what; } *)iface)->what;
    HSTRING text = NULL;

    if (iface == (void *)&moved)
    {
        static const GUID routed = { 0x66e78a9a, 0x1bec, 0x5f92, { 0xb1, 0xa1, 0xea, 0x63, 0x34, 0xee, 0x51, 0x1c } };
        void *event, *point = NULL;
        float at[2] = { -1, -1 };

        if (!IUnknown_QueryInterface( (IUnknown *)args, &routed, &event )) CALL( event, 11, NULL, &point );
        if (point) CALL( point, 10, at );
        printf( "wx: %s=%d,%d\n", what, (int)at[0], (int)at[1] );
        fflush( stdout );
        return S_OK;
    }
    if (iface == (void *)&written) CALL( box, 6, &text );
    printf( "wx: %s%s%ls\n", what, text ? "=" : "", text ? WindowsGetStringRawBuffer( text, NULL ) : L"" );
    fflush( stdout );
    return S_OK;
}

static void listen_to_page( void *content )
{
    void *page, *found, *element, *button;
    INT64 token;

    if (!(page = query( content, L"{fe08f13d-dc6a-5495-ad44-c2d8d21863b0}", "IFrameworkElement" ))) return;
    if ((element = query( content, L"{c3c01020-320c-5cf6-9d24-d396bbfa4d8b}", "the page's IUIElement" )))
    {
        said( "PointerMoved", CALL( element, 154, &moved, &token ) );
        said( "Tapped", CALL( element, 168, &tapped, &token ) );
        said( "DoubleTapped", CALL( element, 170, &tapped_twice, &token ) );
        said( "RightTapped", CALL( element, 178, &right_tapped, &token ) );
    }
    said( "the button", CALL( page, 77, str( L"go" ), &found ) );
    if (found && (element = query( found, L"{c3c01020-320c-5cf6-9d24-d396bbfa4d8b}", "its IUIElement" )))
        said( "PointerEntered", CALL( element, 158, &entered, &token ) );
    if (found && (button = query( found, L"{65714269-2473-5327-a652-0ea6bce7f403}", "IButtonBase" )))
        said( "Click", CALL( button, 14, &clicked, &token ) );
    if (getenv( "WX_NOBOX" )) return;
    said( "the box", CALL( page, 77, str( L"box" ), &found ) );
    if (found && (element = query( found, L"{c3c01020-320c-5cf6-9d24-d396bbfa4d8b}", "its IUIElement" )))
        said( "GotFocus", CALL( element, 134, &focused, &token ) );
    if (found && (box = query( found, L"{873af7c2-ab89-5d76-8dbe-3d6325669df5}", "ITextBox" )))
        said( "TextChanged", CALL( box, 58, &written, &token ) );
}

static HRESULT WINAPI open_window( void *iface )
{
    static const WCHAR page[] =
        L"<Grid xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' "
        L"xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' Background='%ls'>"
        L"<StackPanel Margin='40' Spacing='20'>"
        L"<TextBlock Text='Ciao da WinUI 3' FontSize='32' Foreground='%ls'/>"
        L"<Border Background='#E0C020' Width='200' Height='60' HorizontalAlignment='Left'/>"
        L"<Button x:Name='go' Content='Premi'/>%ls"
        L"</StackPanel>"
        L"<StackPanel Margin='40' Spacing='12' Width='480' HorizontalAlignment='Right'>"
        L"<CheckBox Content='Casella'/><ToggleSwitch Header='Interruttore'/><Slider Value='30'/>"
        L"<ComboBox PlaceholderText='Scegli' Width='200'><x:String>Uno</x:String><x:String>Due</x:String></ComboBox>"
        L"<ScrollViewer Height='200'><StackPanel>%ls</StackPanel></ScrollViewer>"
        L"</StackPanel></Grid>";
    void *factory_, *inner = NULL, *window = NULL, *window2, *content = NULL, *element, *mica = NULL, *backdrop;
    BOOL has_mica = !!getenv( "WX_MICA" );
    WCHAR xaml[8192], rows[4096], *row = rows;
    int i;

    /* more than what is seen at once, for the wheel */
    for (i = 0; i < 20; i++)
        row += swprintf( row, 200, L"<Border Height='50' Background='#%02X%02X40'><TextBlock Text='Riga %d'/></Border>",
                         i * 12, 240 - i * 12, i + 1 );

    add_controls();
    if (!(factory_ = factory( L"Microsoft.UI.Xaml.Window", L"{f0441536-afef-5222-918f-324a9b2dec75}" ))) return S_OK;
    said( "new Window", CALL( factory_, 6, NULL, &inner, &window ) );
    if (!(window = query( window, L"{61f0ec79-5d52-56b5-86fb-40fa4af288b0}", "IWindow" ))) return S_OK;
    said( "its title", CALL( window, 15, str( L"winuixaml" ) ) );
    if (has_mica)
    {
        factory_ = factory( L"Microsoft.UI.Xaml.Media.MicaBackdrop", L"{774379ce-74bd-59d4-849d-d99c4184d838}" );
        said( "new MicaBackdrop", CALL( factory_, 6, NULL, &inner, &mica ) );
        backdrop = query( mica, L"{5aeed5c4-37ac-5852-b73f-1b76ebc3205f}", "ISystemBackdrop" );
        if ((window2 = query( window, L"{42febaa5-1c32-522a-a591-57618c6f665d}", "IWindow2" )))
            said( "put_SystemBackdrop", CALL( window2, 7, backdrop ) );
    }
    swprintf( xaml, ARRAYSIZE(xaml), page, has_mica ? L"Transparent" : L"#2040A0", has_mica ? L"#40C0FF" : L"White",
              getenv( "WX_NOBOX" ) ? L"" : L"<TextBox x:Name='box' Text='scrivi qui' Width='300' HorizontalAlignment='Left'/>", rows );
    if (!(factory_ = factory( L"Microsoft.UI.Xaml.Markup.XamlReader", L"{82a4cd9e-435e-5aeb-8c4f-300cece45cae}" ))) return S_OK;
    if (getenv( "WX_CONTROLS" )) try_controls( factory_ );
    said( "the page", CALL( factory_, 6, str( xaml ), &content ) );
    if ((element = query( content, L"{c3c01020-320c-5cf6-9d24-d396bbfa4d8b}", "IUIElement" )))
        said( "put_Content", CALL( window, 9, element ) );
    if (content) listen_to_page( content );
    said( "Activate", CALL( window, 26 ) );
    printf( "wx: window-shown, %d-bad\n", bad );
    fflush( stdout );
    return S_OK;
}

static HRESULT WINAPI started( void *iface, void *params );
static void *started_vtbl[] = { fn_QueryInterface, fn_AddRef, fn_Release, started };
static void *open_vtbl[] = { fn_QueryInterface, fn_AddRef, fn_Release, open_window };
static void **start_handler = started_vtbl, **open_handler = open_vtbl;

static HRESULT WINAPI started( void *iface, void *params )
{
    void *factory_, *queue = NULL;
    boolean queued = FALSE;

    if ((factory_ = factory( L"Microsoft.UI.Xaml.Application", L"{9fd96657-5294-5a65-a1db-4fea143597da}" )))
        said( "new Application", CALL( factory_, 6, &app_outer, &app_inner, &app_instance ) );
    if ((factory_ = factory( L"Microsoft.UI.Xaml.XamlTypeInfo.XamlControlsXamlMetaDataProvider",
                             L"{2d7eb3fd-ecdb-5084-b7e0-12f9598381ef}" )))
        said( "Initialize", CALL( factory_, 6 ) );
    said( "new XamlControlsXamlMetaDataProvider",
          RoActivateInstance( str( L"Microsoft.UI.Xaml.XamlTypeInfo.XamlControlsXamlMetaDataProvider" ), (IInspectable **)&app_types ) );
    if ((factory_ = factory( L"Microsoft.UI.Dispatching.DispatcherQueue", L"{cd3382ea-a455-5124-b63a-ca40d34ca23c}" )))
        said( "its queue", CALL( factory_, 6, &queue ) );
    if (queue) said( "TryEnqueue", CALL( queue, 7, &open_handler, &queued ) );
    return S_OK;
}

int main(void)
{
    void *app;
    int count;
    WCHAR **argv = CommandLineToArgvW( GetCommandLineW(), &count );

    if (count > 1) return run_copy( argv + 1, count - 1 );
    said( "RoInitialize", RoInitialize( RO_INIT_SINGLETHREADED ) );
    if ((app = factory( L"Microsoft.UI.Xaml.Application", L"{4e0d09f5-4358-512c-a987-503b52848e95}" )))
        said( "Application.Start", CALL( app, 7, &start_handler ) );
    printf( "wx: %d bad\n", bad );
    return !!bad;
}
