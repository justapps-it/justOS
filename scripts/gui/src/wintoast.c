/* A program that shows a notification as those of today do (Chromium,
 * Electron, WinToast): its text as XML, a toast of it, and a word when the
 * user opens it. Says "wt: …" for each step. */
#define COBJMACROS
#define INITGUID
#include <windows.h>
#include <roapi.h>
#include <winstring.h>
#include <stdio.h>

/* Only the methods used, in the order the interfaces have them. */
typedef struct obj { void **vtbl; } obj;
#define CALL( o, n, ... ) (((HRESULT (WINAPI *)())((obj *)(o))->vtbl[n])( o, ##__VA_ARGS__ ))
#define QI( o, iid, out ) CALL( o, 0, &iid, (void **)out )

DEFINE_GUID( IID_XmlDocumentIO, 0x6cd0e74e,0xee65,0x4489,0x9e,0xbf,0xca,0x43,0xe8,0x7b,0xa6,0x37 );
DEFINE_GUID( IID_XmlDocument, 0xf7f3a506,0x1e87,0x42d6,0xbc,0xfb,0xb8,0xc8,0x09,0xfa,0x54,0x94 );
DEFINE_GUID( IID_XmlNode, 0x1c741d59,0x2122,0x47d5,0xa8,0x56,0x83,0xf3,0xd4,0x21,0x48,0x75 );
DEFINE_GUID( IID_Statics, 0x50ac103f,0xd235,0x4598,0xbb,0xef,0x98,0xfe,0x4d,0x1a,0x3a,0xd4 );
DEFINE_GUID( IID_Factory, 0x04124b20,0x82c6,0x4229,0xb1,0x09,0xfd,0x9e,0xd4,0x66,0x2b,0x53 );
DEFINE_GUID( IID_Toast2, 0x9dfb9fd1,0x143a,0x490e,0x90,0xbf,0xb9,0xfb,0xa7,0x13,0x2d,0xe7 );
DEFINE_GUID( IID_Activated, 0xe3bf92f3,0xc197,0x436f,0x82,0x65,0x06,0x25,0x82,0x4f,0x8d,0xac );

static int bad;
static void check( const char *what, HRESULT hr )
{
    printf( "wt: %s %s %lx\n", what, FAILED(hr) ? "BAD" : "ok", hr );
    fflush( stdout );
    if (FAILED(hr)) bad++;
}

static HSTRING str( const WCHAR *s )
{
    HSTRING h;
    WindowsCreateString( s, wcslen( s ), &h );
    return h;
}

static HRESULT WINAPI on_QueryInterface( void *iface, REFIID iid, void **out ) { *out = iface; return S_OK; }
static ULONG WINAPI on_AddRef( void *iface ) { return 2; }
static ULONG WINAPI on_Release( void *iface ) { return 1; }
static HRESULT WINAPI on_Activated( void *iface, void *toast, IUnknown *args )
{
    HSTRING text = NULL;
    obj *activated;

    check( "arguments", QI( args, IID_Activated, &activated ) );
    CALL( activated, 6, &text );
    printf( "wt: opened with %ls\nwt: %d bad\n", WindowsGetStringRawBuffer( text, NULL ), bad );
    fflush( stdout );
    ExitProcess( bad );
}
static void *on_vtbl[] = { on_QueryInterface, on_AddRef, on_Release, on_Activated };
static obj on_activated = { on_vtbl };

int main(void)
{
    obj *insp, *io, *doc, *manager, *factory, *notifier, *toast, *toast2, *template, *list, *node, *text, *text_node, *ret;
    INT64 token;
    int setting = -1, count = 0;

    RoInitialize( RO_INIT_MULTITHREADED );
    check( "document", RoActivateInstance( str( L"Windows.Data.Xml.Dom.XmlDocument" ), (IInspectable **)&insp ) );
    if (bad) return 1;
    check( "io", QI( insp, IID_XmlDocumentIO, &io ) );
    check( "load", CALL( io, 6, str( L"<toast launch='chat=7'><visual><binding template='ToastGeneric'>"
                                     L"<text>Giulia</text><text>Ci vediamo stasera?</text></binding></visual></toast>" ) ) );
    check( "xml", QI( insp, IID_XmlDocument, &doc ) );
    check( "manager", RoGetActivationFactory( str( L"Windows.UI.Notifications.ToastNotificationManager" ), &IID_Statics, (void **)&manager ) );
    check( "factory", RoGetActivationFactory( str( L"Windows.UI.Notifications.ToastNotification" ), &IID_Factory, (void **)&factory ) );
    check( "notifier", CALL( manager, 7, str( L"justOS.Test" ), &notifier ) );
    check( "setting", CALL( notifier, 8, &setting ) );
    if (setting) check( "not enabled", E_FAIL );

    /* WinToast's way: a template, its texts filled in. */
    check( "template", CALL( manager, 8, 5, &template ) );
    check( "texts", CALL( template, 16, str( L"text" ), &list ) );
    CALL( list, 6, &count );
    if (count != 2) check( "two texts", E_FAIL );
    check( "text", CALL( list, 7, 0, &node ) );
    check( "new text", CALL( template, 11, str( L"Titolo" ), &text ) );
    check( "node", QI( text, IID_XmlNode, &text_node ) );
    check( "append", CALL( node, 22, text_node, &ret ) );

    check( "toast", CALL( factory, 6, doc, &toast ) );
    check( "toast2", QI( toast, IID_Toast2, &toast2 ) );
    check( "tag", CALL( toast2, 6, str( L"7" ) ) );
    check( "activated", CALL( toast, 11, &on_activated, &token ) );
    check( "show", CALL( notifier, 6, toast ) );
    printf( "wt: shown, %d-bad\n", bad );
    fflush( stdout );
    Sleep( 120000 );
    printf( "wt: BAD not opened\n" );
    return 1;
}
