/* What a parent writes into a child it started suspended, the child sees:
 * Mozilla's launcher (Zotero, Firefox) fills the child's import table so.
 * Writes into the child's read-only data, data, and reports the address of
 * kernel32 and of an import in both. */
#include <windows.h>
#include <winternl.h>
#include <stdio.h>

static const volatile char ro[12288] = "original";
static volatile char rw[12288] = "original";

int main( int argc, char **argv )
{
    char *base = (char *)GetModuleHandleW( NULL ), *child_base = NULL, got[9] = {0};
    STARTUPINFOA si = { sizeof(si) };
    PROCESS_INFORMATION pi;
    PROCESS_BASIC_INFORMATION info;
    char path[MAX_PATH], cmd[MAX_PATH + 16];
    NTSTATUS (WINAPI *query)( HANDLE, int, void *, ULONG, ULONG * );
    const volatile char *src[2] = { ro + 4096, rw + 4096 };
    const char *name[2] = { "rdata", "data" };
    SIZE_T n;
    DWORD old;
    int i;

    if (argc > 1)
    {
        printf( "child: base %p kernel32 %p rdata '%.8s' data '%.8s'\n", base,
                GetModuleHandleW( L"kernel32.dll" ), (const char *)ro + 4096, (const char *)rw + 4096 );
        return 0;
    }
    setvbuf( stdout, NULL, _IONBF, 0 );
    GetModuleFileNameA( NULL, path, sizeof(path) );
    snprintf( cmd, sizeof(cmd), "\"%s\" child", path );
    if (!CreateProcessA( path, cmd, NULL, NULL, TRUE, CREATE_SUSPENDED, NULL, NULL, &si, &pi ))
    {
        printf( "CreateProcess failed %lu\n", GetLastError() );
        return 1;
    }
    query = (void *)GetProcAddress( GetModuleHandleA( "ntdll.dll" ), "NtQueryInformationProcess" );
    query( pi.hProcess, 0, &info, sizeof(info), NULL );
    if (!ReadProcessMemory( pi.hProcess, (char *)info.PebBaseAddress + 2 * sizeof(void *), &child_base, sizeof(child_base), &n ))
        printf( "reading the PEB failed %lu\n", GetLastError() );
    printf( "parent: base %p kernel32 %p child base %p\n", base, GetModuleHandleW( L"kernel32.dll" ), child_base );
    for (i = 0; i < 2; i++)
    {
        char *at = child_base + ((const char *)src[i] - base);
        BOOL prot = VirtualProtectEx( pi.hProcess, at, 8, PAGE_READWRITE, &old );
        DWORD e1 = prot ? 0 : GetLastError();
        BOOL wrote = WriteProcessMemory( pi.hProcess, at, "written!", 8, &n );
        DWORD e2 = wrote ? 0 : GetLastError();
        if (prot) VirtualProtectEx( pi.hProcess, at, 8, old, &old );
        memset( got, 0, sizeof(got) );
        ReadProcessMemory( pi.hProcess, at, got, 8, &n );
        printf( "parent: %s protect %d (%lu) write %d (%lu) reads back '%s'\n", name[i], prot, e1, wrote, e2, got );
    }
    ResumeThread( pi.hThread );
    WaitForSingleObject( pi.hProcess, 60000 );
    return 0;
}
