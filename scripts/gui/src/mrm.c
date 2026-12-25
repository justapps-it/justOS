/* Resources of WinUI 3 programs: mrm.exe FOLDER [PRI]
 *
 * The Windows App SDK's MRM.dll (in FOLDER) reads the program's .pri file, a
 * catalogue of its strings, pictures and pages, and picks the variant for the
 * languages, the scale and the theme in use. This asks for all that a .pri
 * file has, as WinUI does, and says what does not come.
 */
#include <windows.h>
#include <stdio.h>

struct data { UINT32 size; void *data; };

int main(void)
{
    HRESULT (WINAPI *path_from_name)( const WCHAR *, WCHAR ** );
    HRESULT (WINAPI *create_manager)( const WCHAR *, void ** );
    HRESULT (WINAPI *create_context)( void *, void ** );
    HRESULT (WINAPI *get_names)( void *, UINT32 *, WCHAR *** );
    HRESULT (WINAPI *get_qualifier)( void *, const WCHAR *, WCHAR ** );
    HRESULT (WINAPI *get_child)( void *, void *, const WCHAR *, void ** );
    HRESULT (WINAPI *get_count)( void *, void *, UINT32 * );
    HRESULT (WINAPI *by_index)( void *, void *, void *, UINT32, int *, WCHAR **, WCHAR **, struct data * );
    HRESULT (WINAPI *from_uri)( void *, void *, const WCHAR *, int *, WCHAR **, struct data * );
    HRESULT (WINAPI *by_id)( void *, void *, void *, const WCHAR *, int *, WCHAR **, struct data * );
    WCHAR **argv, *path = NULL, **names, *value, *name, *string, dll[MAX_PATH], uri[1024];
    unsigned int bad = 0, good = 0;
    void *manager, *context, *files;
    struct data data;
    UINT32 count, i;
    HMODULE mrm;
    int argc, type;
    HRESULT hr;

    setvbuf( stdout, NULL, _IONBF, 0 );
    argv = CommandLineToArgvW( GetCommandLineW(), &argc );
    if (argc < 2) return 2;
    SetDllDirectoryW( argv[1] );
    swprintf( dll, MAX_PATH, L"%ls\\MRM.dll", argv[1] );
    if (!(mrm = LoadLibraryExW( dll, NULL, LOAD_WITH_ALTERED_SEARCH_PATH )))
    {
        printf( "mrm: no library, error %lu\n", GetLastError() );
        return 1;
    }
    path_from_name = (void *)GetProcAddress( mrm, "MrmGetFilePathFromName" );
    create_manager = (void *)GetProcAddress( mrm, "MrmCreateResourceManager" );
    create_context = (void *)GetProcAddress( mrm, "MrmCreateResourceContext" );
    get_names = (void *)GetProcAddress( mrm, "MrmGetAllQualifierNames" );
    get_qualifier = (void *)GetProcAddress( mrm, "MrmGetQualifier" );
    get_child = (void *)GetProcAddress( mrm, "MrmGetChildResourceMap" );
    get_count = (void *)GetProcAddress( mrm, "MrmGetResourceCount" );
    by_index = (void *)GetProcAddress( mrm, "MrmLoadStringOrEmbeddedResourceByIndex" );
    from_uri = (void *)GetProcAddress( mrm, "MrmLoadStringOrEmbeddedFromResourceUri" );
    by_id = (void *)GetProcAddress( mrm, "MrmLoadStringOrEmbeddedResource" );

    hr = path_from_name( NULL, &path );
    printf( "mrm: the program's file %#lx %ls\n", hr, path ? path : L"" );
    hr = create_manager( argc > 2 ? argv[2] : path, &manager );
    printf( "mrm: manager %#lx\n", hr );
    if (FAILED(hr)) return 1;
    hr = create_context( manager, &context );
    printf( "mrm: context %#lx\n", hr );
    if (FAILED(hr)) return 1;
    if (SUCCEEDED(hr = get_names( context, &count, &names )))
        for (i = 0; i < count; i++)
        {
            value = NULL;
            hr = get_qualifier( context, names[i], &value );
            printf( "mrm: qualifier %ls %#lx %ls\n", names[i], hr, value ? value : L"" );
        }
    else printf( "mrm: qualifiers %#lx\n", hr );

    hr = get_child( manager, NULL, L"Files", &files );
    printf( "mrm: Files %#lx\n", hr );
    if (FAILED(hr)) files = NULL;
    hr = get_count( manager, files, &count );
    printf( "mrm: count %#lx %u\n", hr, count );
    for (i = 0; SUCCEEDED(hr) && i < count; i++)
    {
        HRESULT found, id, u;

        name = string = NULL;
        memset( &data, 0, sizeof(data) );
        found = by_index( manager, context, files, i, &type, &name, &string, &data );
        id = u = E_FAIL;
        if (name)
        {
            string = NULL;
            id = by_id( manager, context, files, name, &type, &string, &data );
            swprintf( uri, ARRAYSIZE(uri), L"ms-resource:///Files/%ls", name );
            string = NULL;
            u = from_uri( manager, context, uri, &type, &string, &data );
        }
        if (FAILED(found) || FAILED(id) || FAILED(u))
        {
            if (bad++ < 12) printf( "mrm: %u %ls: by index %#lx, by name %#lx, by address %#lx\n", i, name ? name : L"?", found, id, u );
        }
        else if (good++ < 6) printf( "mrm: %u %ls: type %d, %u bytes, %.60ls\n", i, name, type, data.size, string ? string : L"" );
    }
    printf( "mrm: done, %u good, %u bad\n", good, bad );
    return bad != 0;
}
