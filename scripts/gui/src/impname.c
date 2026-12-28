/* impname FILE RVA: which imported function a slot that was never filled in
 * stands for (it still holds the RVA of the function's name), and every
 * module the file imports from. */
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>

int main(int argc, char **argv)
{
    BYTE *base;
    IMAGE_NT_HEADERS *nt;
    IMAGE_DATA_DIRECTORY *dir;
    IMAGE_IMPORT_DESCRIPTOR *imp;
    ULONG_PTR rva;

    if (argc < 3) return 2;
    rva = strtoul(argv[2], NULL, 16);
    base = (BYTE *)LoadLibraryExA(argv[1], NULL, DONT_RESOLVE_DLL_REFERENCES);
    if (!base) { printf("load error %lu\n", GetLastError()); return 1; }
    nt = (IMAGE_NT_HEADERS *)(base + ((IMAGE_DOS_HEADER *)base)->e_lfanew);
    dir = &nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT];
    printf("imports at %lx size %lx iat %lx size %lx\n", dir->VirtualAddress, dir->Size,
           nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IAT].VirtualAddress,
           nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IAT].Size);
    for (imp = (IMAGE_IMPORT_DESCRIPTOR *)(base + dir->VirtualAddress); imp->Name; imp++)
    {
        IMAGE_THUNK_DATA *t = (IMAGE_THUNK_DATA *)(base + (imp->OriginalFirstThunk ?
                                                imp->OriginalFirstThunk : imp->FirstThunk));
        ULONG n;
        for (n = 0; t[n].u1.AddressOfData; n++)
            if (t[n].u1.AddressOfData == rva)
                printf("FOUND %s!%s slot %lx\n", (char *)(base + imp->Name),
                       (char *)((IMAGE_IMPORT_BY_NAME *)(base + rva))->Name,
                       (ULONG)(imp->FirstThunk + n * sizeof(*t)));
        printf("module %s count %lu slots %lx\n", (char *)(base + imp->Name), n, imp->FirstThunk);
    }
    dir = &nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT];
    if (dir->VirtualAddress)
    {
        IMAGE_DELAYLOAD_DESCRIPTOR *d = (IMAGE_DELAYLOAD_DESCRIPTOR *)(base + dir->VirtualAddress);
        for (; d->DllNameRVA; d++) printf("delayed %s\n", (char *)(base + d->DllNameRVA));
    }
    return 0;
}
