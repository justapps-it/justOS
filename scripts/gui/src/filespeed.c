/* How long a Windows program waits for the things it asks about files, and
 * that names are found in any case: "bad" lines are errors.
 *
 * Programs look for hundreds of files that are not there when they start
 * (libraries in each folder of the path), and ask for the information of
 * every file they go through (GetFileInformationByHandle). */
#include <windows.h>
#include <stdio.h>

static const char file[] = "C:\\filespeed\\a.txt";
static unsigned int bad;

/* FILE_STAT_BASIC_INFORMATION, that older headers lack */
struct stat_basic
{
    LARGE_INTEGER id, created, accessed, written, changed, allocated, size;
    ULONG attributes, tag, links, device, characteristics, reserved;
    LARGE_INTEGER volume;
    BYTE id128[16];
};

static double now(void)
{
    LARGE_INTEGER t, f;

    QueryPerformanceCounter( &t );
    QueryPerformanceFrequency( &f );
    return t.QuadPart * 1e6 / f.QuadPart;
}

#define MEASURE( name, count, code ) \
    do { \
        double start = now(); \
        int i; \
        for (i = 0; i < (count); i++) { code; } \
        printf( "files: %-24s %9.1f us each\n", name, (now() - start) / (count) ); \
    } while (0)

static void check( BOOL ok, const char *what )
{
    if (ok) return;
    bad++;
    printf( "files: bad: %s, error %lu\n", what, GetLastError() );
}

static HANDLE open_file( const char *name, DWORD access, DWORD how )
{
    return CreateFileA( name, access, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL, how, 0, 0 );
}

int main(void)
{
    BY_HANDLE_FILE_INFORMATION info, other;
    WIN32_FILE_ATTRIBUTE_DATA data;
    WIN32_FIND_DATAA found;
    char buffer[4096] = "x", path[MAX_PATH];
    BOOL (WINAPI *by_name)( const WCHAR *, int, void *, ULONG );
    struct stat_basic stat;
    FILE_ID_INFO id;
    HANDLE h, event;
    DWORD n;

    setvbuf( stdout, NULL, _IONBF, 0 );
    CreateDirectoryA( "C:\\filespeed", NULL );
    h = open_file( file, GENERIC_WRITE, CREATE_ALWAYS );
    check( WriteFile( h, buffer, sizeof(buffer), &n, NULL ), "write" );
    CloseHandle( h );
    event = CreateEventA( NULL, FALSE, FALSE, NULL );

    MEASURE( "a question to Wine", 3000, GetHandleInformation( (HANDLE)0x4444, &n ) );
    MEASURE( "SetEvent", 3000, SetEvent( event ) );
    MEASURE( "attributes", 1000, GetFileAttributesA( file ) );
    MEASURE( "attributes, all", 1000, GetFileAttributesExA( file, GetFileExInfoStandard, &data ) );
    MEASURE( "attributes, other case", 1000, GetFileAttributesA( "C:\\FILESPEED\\A.TXT" ) );
    MEASURE( "of nothing", 500, GetFileAttributesA( "C:\\filespeed\\none.txt" ) );
    MEASURE( "of nothing in system32", 200, GetFileAttributesA( "C:\\windows\\system32\\none.dll" ) );
    MEASURE( "open and close", 500, h = open_file( file, GENERIC_READ, OPEN_EXISTING ); CloseHandle( h ) );
    h = open_file( file, GENERIC_READ, OPEN_EXISTING );
    MEASURE( "information", 500, GetFileInformationByHandle( h, &info ) );
    MEASURE( "read", 1000, SetFilePointer( h, 0, NULL, FILE_BEGIN ); ReadFile( h, buffer, sizeof(buffer), &n, NULL ) );
    CloseHandle( h );
    MEASURE( "list a folder", 200, h = FindFirstFileA( "C:\\filespeed\\*", &found );
             while (FindNextFileA( h, &found )) ; FindClose( h ) );

    /* all of a file without opening it, as Python's os.stat() asks for it */
    by_name = (void *)GetProcAddress( LoadLibraryW( L"api-ms-win-core-file-l2-1-4" ), "GetFileInformationByName" );
    check( by_name != NULL, "GetFileInformationByName" );
    if (by_name)
    {
        MEASURE( "information by name", 1000, by_name( L"C:\\filespeed\\a.txt", 3, &stat, sizeof(stat) ) );
        memset( &stat, 0xcc, sizeof(stat) );
        check( by_name( L"C:\\filespeed\\A.txt", 3, &stat, sizeof(stat) ), "information by name" );
        h = open_file( file, GENERIC_READ, OPEN_EXISTING );
        check( GetFileInformationByHandleEx( h, FileIdInfo, &id, sizeof(id) ), "FileIdInfo" );
        CloseHandle( h );
        check( stat.size.QuadPart == sizeof(buffer) && stat.links == 1 && stat.device == 7 && !stat.tag, "its size" );
        check( stat.written.LowPart == info.ftLastWriteTime.dwLowDateTime &&
               stat.written.HighPart == (LONG)info.ftLastWriteTime.dwHighDateTime &&
               stat.attributes == info.dwFileAttributes, "its time and attributes" );
        check( stat.volume.QuadPart == (LONGLONG)id.VolumeSerialNumber && !memcmp( stat.id128, &id.FileId, 16 ), "which file it is" );
        check( by_name( L"C:\\windows", 3, &stat, sizeof(stat) ) && stat.attributes & FILE_ATTRIBUTE_DIRECTORY &&
               !stat.size.QuadPart, "a folder by name" );
        check( !by_name( L"C:\\filespeed\\none.txt", 3, &stat, sizeof(stat) ) && GetLastError() == ERROR_FILE_NOT_FOUND, "nothing by name" );
        check( !by_name( L"C:\\none\\none.txt", 3, &stat, sizeof(stat) ) && GetLastError() == ERROR_PATH_NOT_FOUND, "no folder by name" );
        check( !by_name( L"NUL", 3, &stat, sizeof(stat) ) && GetLastError() != ERROR_FILE_NOT_FOUND && GetLastError() != ERROR_PATH_NOT_FOUND,
               "a device by name" ); /* the caller opens it then */
        check( !by_name( L"C:\\windows", 3, &stat, 8 ) && GetLastError() == ERROR_BAD_LENGTH, "too little room" );
    }

    /* a name in another case is the same file, one with an accent too */
    h = open_file( "C:\\FileSpeed\\A.Txt", GENERIC_READ, OPEN_EXISTING );
    check( h != INVALID_HANDLE_VALUE, "open in another case" );
    check( GetFileInformationByHandle( h, &other ), "information" );
    check( other.nFileIndexLow == info.nFileIndexLow && other.dwVolumeSerialNumber == info.dwVolumeSerialNumber,
           "the same file in another case" );
    CloseHandle( h );
    CloseHandle( CreateFileW( L"C:\\filespeed\\Perch\x00e9.txt", GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, 0, 0 ) );
    check( GetFileAttributesW( L"C:\\filespeed\\PERCH\x00c9.TXT" ) != INVALID_FILE_ATTRIBUTES, "an accent in another case" );
    check( GetFileAttributesW( L"C:\\filespeed\\PERCHE.TXT" ) == INVALID_FILE_ATTRIBUTES, "without the accent" );

    /* the short name, that is not in the folder */
    CloseHandle( open_file( "C:\\filespeed\\a long name.text", GENERIC_WRITE, CREATE_ALWAYS ) );
    check( GetShortPathNameA( "C:\\filespeed\\a long name.text", path, sizeof(path) ), "short name" );
    check( GetFileAttributesA( path ) != INVALID_FILE_ATTRIBUTES, "the file by its short name" );

    /* a file that comes, changes the case of its name and goes */
    check( GetFileAttributesA( "C:\\filespeed\\later.txt" ) == INVALID_FILE_ATTRIBUTES, "not there yet" );
    CloseHandle( open_file( "C:\\filespeed\\later.txt", GENERIC_WRITE, CREATE_NEW ) );
    check( GetFileAttributesA( "C:\\filespeed\\LATER.txt" ) != INVALID_FILE_ATTRIBUTES, "there now" );
    check( MoveFileA( "C:\\filespeed\\later.txt", "C:\\filespeed\\Later.TXT" ), "rename to another case" );
    h = FindFirstFileA( "C:\\filespeed\\later*", &found );
    check( h != INVALID_HANDLE_VALUE && !strcmp( found.cFileName, "Later.TXT" ), "the name in its new case" );
    FindClose( h );
    check( DeleteFileA( "C:\\filespeed\\LATER.TXT" ), "delete in another case" );
    check( GetFileAttributesA( "C:\\filespeed\\later.txt" ) == INVALID_FILE_ATTRIBUTES, "gone" );

    printf( "files-done, %u bad\n", bad );
    return bad != 0;
}
