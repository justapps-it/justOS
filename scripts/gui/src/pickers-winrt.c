/* The "Open" and "Save" of programs with the new interface of Windows
 * (Windows.Storage.Pickers): opens each dialog in turn and writes to
 * C:\pk.txt what was picked. pickers.steps types the names. */
#define COBJMACROS
#include <windows.h>
#include <stdio.h>
#include <objbase.h>
#include <shlobj.h>
#include <initguid.h>
#include <roapi.h>
#include <winstring.h>
#define WIDL_using_Windows_Foundation
#define WIDL_using_Windows_Foundation_Collections
#include "windows.foundation.h"
#define WIDL_using_Windows_Storage
#include "windows.storage.h"
#define WIDL_using_Windows_Storage_Pickers
#include "pickers_private.h"

static int bad;
static FILE *out;
static HWND window;
#define T(x) do { HRESULT hr_ = (x); if (FAILED(hr_)) { bad++; fprintf( out, "FAIL %d %s %08lx\n", __LINE__, #x, hr_ ); } } while (0)
#define C(x) do { if (!(x)) { bad++; fprintf( out, "WRONG %d %s\n", __LINE__, #x ); } } while (0)

static HSTRING hs( const WCHAR *s )
{
    HSTRING h;
    WindowsCreateString( s, wcslen( s ), &h );
    return h;
}

static void *make( const WCHAR *name, const GUID *iid )
{
    IPickerWithWindow *with;
    IInspectable *object;
    void *picker = NULL;

    T(RoActivateInstance( hs( name ), &object ));
    T(IInspectable_QueryInterface( object, iid, &picker ));
    T(IInspectable_QueryInterface( object, &IID_IPickerWithWindow, (void **)&with ));
    T(IPickerWithWindow_Initialize( with, window ));
    return picker;
}

static LONG done;
static HRESULT WINAPI handler_QueryInterface( IUnknown *iface, REFIID iid, void **object ) { *object = iface; return S_OK; }
static ULONG WINAPI handler_AddRef( IUnknown *iface ) { return 2; }
static HRESULT WINAPI handler_Invoke( IUnknown *iface, void *operation, AsyncStatus status )
{
    C(status == Completed);
    InterlockedIncrement( &done );
    return S_OK;
}
static void *handler_vtbl[] = {handler_QueryInterface, handler_AddRef, handler_AddRef, handler_Invoke};
static void *handler = handler_vtbl;

/* the operation is an IAsyncOperation<T *> whatever T is */
static void *wait_for( const char *what, void *operation )
{
    IAsyncOperation_IInspectable *op = operation;
    IInspectable *result = NULL;
    AsyncStatus status = 99;
    IAsyncInfo *info;
    MSG msg;

    fprintf( out, "%s asks\n", what );
    T(IAsyncOperation_IInspectable_QueryInterface( op, &IID_IAsyncInfo, (void **)&info ));
    T(IAsyncInfo_get_Status( info, &status )); C(status == Started);
    done = 0;
    T(IAsyncOperation_IInspectable_put_Completed( op, (void *)&handler ));
    while (!done)
    {
        while (PeekMessageW( &msg, 0, 0, 0, PM_REMOVE )) DispatchMessageW( &msg );
        Sleep( 10 );
    }
    T(IAsyncInfo_get_Status( info, &status )); C(status == Completed);
    T(IAsyncOperation_IInspectable_GetResults( op, &result ));
    return result;
}

static void say( const char *what, void *object )
{
    IStorageItem *item;
    HSTRING path;

    if (!object) { fprintf( out, "%s nothing\n", what ); return; }
    T(IUnknown_QueryInterface( (IUnknown *)object, &IID_IStorageItem, (void **)&item ));
    T(IStorageItem_get_Path( item, &path ));
    fprintf( out, "%s %ls\n", what, WindowsGetStringRawBuffer( path, NULL ) );
}

int main(void)
{
    IIterable_IKeyValuePair_HSTRING_IVector_HSTRING *iterable;
    IIterator_IKeyValuePair_HSTRING_IVector_HSTRING *iterator;
    IKeyValuePair_HSTRING_IVector_HSTRING *pair;
    IMap_HSTRING_IVector_HSTRING *choices;
    IVectorView_StorageFile *files;
    IVector_HSTRING *extensions;
    IFileOpenPicker *open;
    IFileSavePicker *save;
    IFolderPicker *folder;
    IStorageFile *file;
    boolean yes;
    UINT32 n;
    HSTRING key;
    void *op;
    WCHAR *documents;

    out = fopen( "C:\\pk.txt", "w" );
    setvbuf( out, 0, _IONBF, 0 );
    SHGetKnownFolderPath( &FOLDERID_Documents, KF_FLAG_NO_PACKAGE_REDIRECTION, NULL, &documents );
    SetCurrentDirectoryW( documents );
    CreateDirectoryW( L"pk", NULL );
    fclose( fopen( "one.txt", "w" ) );
    fclose( fopen( "two.txt", "w" ) );
    fclose( fopen( "three.png", "w" ) );
    RoInitialize( RO_INIT_SINGLETHREADED );
    window = CreateWindowW( L"Static", L"Pickers", WS_OVERLAPPEDWINDOW | WS_VISIBLE, 200, 100, 900, 600, 0, 0, 0, 0 );

    open = make( L"Windows.Storage.Pickers.FileOpenPicker", &IID_IFileOpenPicker );
    T(IFileOpenPicker_get_FileTypeFilter( open, &extensions ));
    T(IVector_HSTRING_Append( extensions, hs( L".txt" ) ));
    T(IVector_HSTRING_Append( extensions, hs( L".md" ) ));
    T(IFileOpenPicker_put_SuggestedStartLocation( open, PickerLocationId_DocumentsLibrary ));
    T(IFileOpenPicker_PickSingleFileAsync( open, (void *)&op ));
    say( "open", wait_for( "open", op ) );

    T(IFileOpenPicker_PickMultipleFilesAsync( open, (void *)&op ));
    files = wait_for( "several", op );
    T(IVectorView_StorageFile_get_Size( files, &n ));
    fprintf( out, "several count %u\n", n );
    while (n--)
    {
        T(IVectorView_StorageFile_GetAt( files, n, &file ));
        say( "several", file );
    }

    T(IFileOpenPicker_PickSingleFileAsync( open, (void *)&op ));
    say( "cancelled", wait_for( "cancelled", op ) );

    save = make( L"Windows.Storage.Pickers.FileSavePicker", &IID_IFileSavePicker );
    T(IFileSavePicker_get_FileTypeChoices( save, &choices ));
    T(IFileOpenPicker_get_FileTypeFilter( make( L"Windows.Storage.Pickers.FileOpenPicker", &IID_IFileOpenPicker ), &extensions ));
    T(IVector_HSTRING_Append( extensions, hs( L".text" ) ));
    T(IMap_HSTRING_IVector_HSTRING_Insert( choices, hs( L"Testo" ), extensions, &yes )); C(!yes);
    T(IFileOpenPicker_get_FileTypeFilter( make( L"Windows.Storage.Pickers.FileOpenPicker", &IID_IFileOpenPicker ), &extensions ));
    T(IVector_HSTRING_Append( extensions, hs( L".jpg" ) ));
    T(IVector_HSTRING_Append( extensions, hs( L".png" ) ));
    T(IMap_HSTRING_IVector_HSTRING_Insert( choices, hs( L"Immagine" ), extensions, &yes )); C(!yes);
    T(IMap_HSTRING_IVector_HSTRING_Insert( choices, hs( L"Immagine" ), extensions, &yes )); C(yes);
    T(IMap_HSTRING_IVector_HSTRING_get_Size( choices, &n )); C(n == 2);
    T(IMap_HSTRING_IVector_HSTRING_HasKey( choices, hs( L"Testo" ), &yes )); C(yes);
    C(IMap_HSTRING_IVector_HSTRING_Remove( choices, hs( L"No" ) ) == E_BOUNDS);
    T(IMap_HSTRING_IVector_HSTRING_QueryInterface( choices, &IID_IIterable_IKeyValuePair_HSTRING_IVector_HSTRING, (void **)&iterable ));
    T(IIterable_IKeyValuePair_HSTRING_IVector_HSTRING_First( iterable, &iterator ));
    T(IIterator_IKeyValuePair_HSTRING_IVector_HSTRING_get_Current( iterator, &pair ));
    T(IKeyValuePair_HSTRING_IVector_HSTRING_get_Key( pair, &key )); C(!wcscmp( WindowsGetStringRawBuffer( key, NULL ), L"Testo" ));
    T(IIterator_IKeyValuePair_HSTRING_IVector_HSTRING_MoveNext( iterator, &yes )); C(yes);
    T(IIterator_IKeyValuePair_HSTRING_IVector_HSTRING_MoveNext( iterator, &yes )); C(!yes);
    T(IFileSavePicker_put_SuggestedFileName( save, hs( L"nuovo" ) ));
    T(IFileSavePicker_put_CommitButtonText( save, hs( L"Salva qui" ) ));
    T(IFileSavePicker_PickSaveFileAsync( save, (void *)&op ));
    say( "save", wait_for( "save", op ) );
    C(GetFileAttributesW( L"nuovo.text" ) != INVALID_FILE_ATTRIBUTES);

    folder = make( L"Windows.Storage.Pickers.FolderPicker", &IID_IFolderPicker );
    T(IFolderPicker_put_SuggestedStartLocation( folder, PickerLocationId_DocumentsLibrary ));
    T(IFolderPicker_PickSingleFolderAsync( folder, (void *)&op ));
    say( "folder", wait_for( "folder", op ) );

    fprintf( out, "pk bad %d\n", bad );
    return bad;
}
