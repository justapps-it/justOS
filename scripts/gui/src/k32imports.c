/* Which of a program's imports from kernel32 are answered by another DLL:
 * Mozilla's launcher (Zotero, Firefox) copies its own into the child it
 * starts, and only if it finds them where it expects. */
#include <windows.h>
#include <stdio.h>
#include <string.h>

int main( int argc, char **argv )
{
    HMODULE k32 = GetModuleHandleA( "kernel32.dll" ), exe, owner;
    char *base, name[MAX_PATH];
    IMAGE_NT_HEADERS *nt;
    IMAGE_IMPORT_DESCRIPTOR *d;
    int total = 0, away = 0;

    if (argc < 2 || !(exe = LoadLibraryExA( argv[1], NULL, DONT_RESOLVE_DLL_REFERENCES )))
    {
        printf( "cannot map the program %lu\n", GetLastError() );
        return 1;
    }
    base = (char *)exe;
    nt = (IMAGE_NT_HEADERS *)(base + ((IMAGE_DOS_HEADER *)base)->e_lfanew);
    d = (IMAGE_IMPORT_DESCRIPTOR *)(base + nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT].VirtualAddress);
    for (; d->Name; d++)
    {
        IMAGE_THUNK_DATA *t = (IMAGE_THUNK_DATA *)(base + (d->OriginalFirstThunk ? d->OriginalFirstThunk : d->FirstThunk));
        IMAGE_THUNK_DATA *u = t;
        printf( "imports %s\n", base + d->Name );
        /* what an unfilled slot calls: the address of its name */
        for (; u->u1.AddressOfData; u++)
            if (!IMAGE_SNAP_BY_ORDINAL( u->u1.Ordinal ) && u->u1.AddressOfData >= 0x565c0 && u->u1.AddressOfData < 0x56700)
                printf( "name at %llx: %s from %s\n", (unsigned long long)u->u1.AddressOfData,
                        (const char *)((IMAGE_IMPORT_BY_NAME *)(base + u->u1.AddressOfData))->Name, base + d->Name );
        if (_stricmp( base + d->Name, "kernel32.dll" )) continue;
        for (; t->u1.AddressOfData; t++, total++)
        {
            const char *fn = (const char *)((IMAGE_IMPORT_BY_NAME *)(base + t->u1.AddressOfData))->Name;
            FARPROC p = GetProcAddress( k32, fn );
            owner = NULL;
            GetModuleHandleExA( GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                                (const char *)p, &owner );
            if (owner == k32) continue;
            name[0] = 0;
            if (owner) GetModuleFileNameA( owner, name, sizeof(name) );
            printf( "away %s in %s\n", fn, name );
            away++;
        }
    }
    printf( "kernel32 imports %d, elsewhere %d\n", total, away );
    return 0;
}
