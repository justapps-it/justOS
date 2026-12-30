/* Writes with WriteFile, reads through a read-only view: as the database
 * library bbolt does. Each line says what the view shows after a write. */
#include <windows.h>
#include <stdio.h>
#include <string.h>
static HANDLE f;
static void put(DWORD off, char c, DWORD len)
{
    static char b[16384];
    OVERLAPPED o = { .Offset = off };
    DWORD n;
    memset(b, c, len);
    if (!WriteFile(f, b, len, &n, &o) || n != len) printf("write at %lu failed %lu\n", off, GetLastError());
}
static const char *view(DWORD size, HANDLE *m)
{
    *m = CreateFileMappingW(f, NULL, PAGE_READONLY, 0, size, NULL);
    return *m ? MapViewOfFile(*m, FILE_MAP_READ, 0, 0, 0) : NULL;
}
static void see(const char *what, const char *v, DWORD off, char want)
{
    printf("%-34s at %5lu want %c got %c %s\n", what, off, want, v[off] ? v[off] : '0', (v[off] ? v[off] : '0') == want ? "ok" : "STALE");
}
int main(void)
{
    LARGE_INTEGER end;
    OVERLAPPED lock = { 0 };
    HANDLE m;
    const char *v;
    DeleteFileW(L"C:\\mapwrite.db");
    f = CreateFileW(L"C:\\mapwrite.db", GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL, OPEN_ALWAYS, 0, NULL);
    LockFileEx(f, LOCKFILE_EXCLUSIVE_LOCK, 0, 1, 0, &lock);
    put(0, 'A', 16384);
    FlushFileBuffers(f);
    end.QuadPart = 32768;
    SetFileInformationByHandle(f, FileEndOfFileInfo, &end, sizeof(end));
    if (!(v = view(32768, &m))) { printf("no view %lu\n", GetLastError()); return 1; }
    see("after mapping", v, 0, 'A');
    see("after mapping", v, 8192, 'A');
    put(0, 'B', 4096);
    see("write over a page read", v, 0, 'B');
    put(12288, 'C', 4096);
    see("write over a page not yet read", v, 12288, 'C');
    see("page past the data, read", v, 20480, '0');
    put(20480, 'D', 4096);
    see("write past the data", v, 20480, 'D');
    put(24576, 'E', 4096);
    FlushFileBuffers(f);
    see("write, then flush", v, 24576, 'E');
    see("after flush, first page", v, 0, 'B');
    UnmapViewOfFile(v);
    CloseHandle(m);
    end.QuadPart = 65536;
    SetFileInformationByHandle(f, FileEndOfFileInfo, &end, sizeof(end));
    if (!(v = view(65536, &m))) { printf("no second view %lu\n", GetLastError()); return 1; }
    see("mapped again", v, 0, 'B');
    see("mapped again", v, 20480, 'D');
    put(40960, 'F', 4096);
    see("write in the grown part", v, 40960, 'F');
    put(4096, 'G', 4096);
    see("write after mapping again", v, 4096, 'G');
    return 0;
}
