/* The strings of a program that keeps them beside it, in
 * <language>\<file>.mui, as Microsoft's own do: muitest FILE STRING-ID TEXT */
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>

static int bad;

static void ok(const char *what, int good)
{
    printf("mui: %s %s\n", good ? "ok " : "BAD", what);
    if (!good) bad++;
}

int main(void)
{
    int argc;
    WCHAR **argv = CommandLineToArgvW(GetCommandLineW(), &argc);
    WCHAR text[256], lang[64], path[MAX_PATH];
    ULONG lang_len, path_len, n = 0;
    ULONGLONG at = 0;
    HMODULE mod;
    HRSRC res;
    int id;

    if (argc < 4) return 2;
    id = _wtoi(argv[2]);

    mod = LoadLibraryExW(argv[1], NULL, LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE);
    ok("the file opens", mod != NULL);
    text[0] = 0;
    LoadStringW(mod, id, text, 256);
    printf("mui: string %d is \"%ls\"\n", id, text);
    ok("its string", !wcscmp(text, argv[3]));
    res = FindResourceExW(mod, (WCHAR *)RT_STRING, MAKEINTRESOURCEW(id / 16 + 1), MAKELANGID(LANG_ENGLISH, SUBLANG_ENGLISH_US));
    ok("in English", res && SizeofResource(mod, res) && LockResource(LoadResource(mod, res)));
    ok("not in Swahili", !FindResourceExW(mod, (WCHAR *)RT_STRING, MAKEINTRESOURCEW(id / 16 + 1), 0x441));
    ok("it closes", FreeLibrary(mod));

    mod = LoadLibraryExW(argv[1], NULL, LOAD_LIBRARY_AS_DATAFILE);
    text[0] = 0;
    LoadStringW(mod, id, text, 256);
    ok("as plain data", mod && !wcscmp(text, argv[3]));
    FreeLibrary(mod);

    for (;;)
    {
        lang_len = 64;
        path_len = MAX_PATH;
        lang[0] = 0;
        if (!GetFileMUIPath(MUI_LANGUAGE_NAME | MUI_USER_PREFERRED_UI_LANGUAGES, argv[1], lang, &lang_len,
                            path, &path_len, &at))
            break;
        printf("mui: %ls %ls\n", lang, path);
        n++;
    }
    ok("the files are listed", n && GetLastError() == ERROR_NO_MORE_FILES);
    printf("mui: %d bad\n", bad);
    return bad;
}
