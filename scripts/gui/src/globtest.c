/* Windows.Globalization as a program sees it: numbers, dates and the calendar;
 * and the addresses of Windows.Foundation.
 * Prints what is wrong and "glob: N bad". */
#define COBJMACROS
#define INITGUID
#include <windows.h>
#include <roapi.h>
#include <winstring.h>
#include <stdio.h>

DEFINE_GUID(I_UriFactory, 0x44a9796f, 0x723e, 0x4fdf, 0xa2, 0x18, 0x03, 0x3e, 0x75, 0xb0, 0xc0, 0x84);
DEFINE_GUID(I_UriEscape, 0xc1d432ba, 0xc824, 0x4452, 0xa7, 0xfd, 0x51, 0x2b, 0xc3, 0xbb, 0xe9, 0xa1);
DEFINE_GUID(I_UriCanonical, 0x758d9661, 0x221c, 0x480f, 0xa3, 0x39, 0x50, 0x65, 0x66, 0x73, 0xf4, 0x6f);

static int bad, done;

static void say(const char *what, HRESULT hr, HSTRING got, const WCHAR *want)
{
    char a[200], b[200];
    const WCHAR *text = WindowsGetStringRawBuffer(got, NULL);
    done++;
    if (hr == S_OK && !wcscmp(text, want)) return;
    bad++;
    WideCharToMultiByte(CP_UTF8, 0, text, -1, a, sizeof(a), NULL, NULL);
    WideCharToMultiByte(CP_UTF8, 0, want, -1, b, sizeof(b), NULL, NULL);
    printf("BAD %s: %08lx [%s] not [%s]\n", what, hr, a, b);
}

static void same(const char *what, HRESULT hr, double got, double want)
{
    done++;
    if (hr == S_OK && got == want) return;
    bad++;
    printf("BAD %s: %08lx %.17g not %.17g\n", what, hr, got, want);
}

static HSTRING str(const WCHAR *s)
{
    HSTRING h;
    WindowsCreateString(s, wcslen(s), &h);
    return h;
}

/* any interface, by the number of its method */
#define CALL(obj, slot, ...) (((HRESULT (WINAPI ***)())(obj))[0][slot](obj, ##__VA_ARGS__))
#define CALLD(obj, slot, type, v, out) (((HRESULT (WINAPI ***)(void *, type, void *))(obj))[0][slot](obj, v, out))

/* one language, as an IIterable<HSTRING> */
static WCHAR lang[16];
static BOOL at_end;
static HRESULT WINAPI l_qi(void *t, REFIID i, void **o) { *o = t; return S_OK; }
static ULONG WINAPI l_ref(void *t) { return 1; }
static HRESULT WINAPI l_no(void *t) { return E_NOTIMPL; }
static HRESULT WINAPI i_current(void *t, HSTRING *o) { *o = str(lang); return S_OK; }
static HRESULT WINAPI i_has(void *t, boolean *o) { *o = !at_end; return S_OK; }
static HRESULT WINAPI i_next(void *t, boolean *o) { at_end = TRUE; *o = FALSE; return S_OK; }
static void *iter_v[] = { l_qi, l_ref, l_ref, l_no, l_no, l_no, i_current, i_has, i_next, l_no };
static void **iter = iter_v;
static HRESULT WINAPI l_first(void *t, void **o) { at_end = FALSE; *o = &iter; return S_OK; }
static void *langs_v[] = { l_qi, l_ref, l_ref, l_no, l_no, l_no, l_first };
static void **langs = langs_v;

static void *factory(const WCHAR *name, const GUID *iid)
{
    void *out = NULL;
    HSTRING s = str(name);
    HRESULT hr = RoGetActivationFactory(s, iid, &out);
    if (hr) printf("BAD factory of %ls: %08lx\n", name, hr), bad++;
    WindowsDeleteString(s);
    return out;
}

static void *query(void *obj, const GUID *iid)
{
    void *out = NULL;
    HRESULT hr = IUnknown_QueryInterface((IUnknown *)obj, iid, &out);
    if (hr) printf("BAD interface %08lx: %08lx\n", iid->Data1, hr), bad++;
    return out;
}

DEFINE_GUID(I_DecimalFactory, 0x0d018c9a, 0xe393, 0x46b8, 0xb8, 0x30, 0x7a, 0x69, 0xc8, 0xf8, 0x9f, 0xbb);
DEFINE_GUID(I_PercentFactory, 0xb7828aef, 0xfed4, 0x4018, 0xa6, 0xe2, 0xe0, 0x99, 0x61, 0xe0, 0x37, 0x65);
DEFINE_GUID(I_Formatter, 0xa5007c49, 0x7676, 0x4db7, 0x86, 0x31, 0x1b, 0x6f, 0xf2, 0x65, 0xca, 0xa9);
DEFINE_GUID(I_Parser, 0xe6659412, 0x4a13, 0x4a53, 0x83, 0xa1, 0x39, 0x2f, 0xbe, 0x4c, 0xff, 0x9f);
DEFINE_GUID(I_RounderOption, 0x3b088433, 0x646f, 0x4efe, 0x8d, 0x48, 0x66, 0xeb, 0x2e, 0x49, 0xe7, 0x36);
DEFINE_GUID(I_Digits, 0xf5941bca, 0x6646, 0x4913, 0x8c, 0x76, 0x1b, 0x19, 0x1f, 0xf9, 0x4d, 0xfd);
DEFINE_GUID(I_Increment, 0x70a64ff8, 0x66ab, 0x4155, 0x9d, 0xa1, 0x73, 0x9e, 0x46, 0x76, 0x45, 0x43);
DEFINE_GUID(I_Rounder, 0x5473c375, 0x38ed, 0x4631, 0xb8, 0x0c, 0xef, 0x34, 0xfc, 0x48, 0xb7, 0xf5);
DEFINE_GUID(I_DateFactory, 0xec8d8a53, 0x1a2e, 0x412d, 0x88, 0x15, 0x3b, 0x74, 0x5f, 0xb1, 0xa2, 0xa0);
DEFINE_GUID(I_Date2, 0x27c91a86, 0xbdaa, 0x4fd0, 0x9e, 0x36, 0x67, 0x1d, 0x5a, 0xa5, 0xee, 0x03);
DEFINE_GUID(I_CalendarFactory2, 0xb44b378c, 0xca7e, 0x4590, 0x9e, 0x72, 0xea, 0x2b, 0xec, 0x1a, 0x51, 0x15);

/* 25 December 2026, 14:05:09 UTC, a Friday */
#define WHEN 134426811090000000LL

static HRESULT activate(const WCHAR *name, void **out)
{
    HSTRING s = str(name);
    HRESULT hr = RoActivateInstance(s, (IInspectable **)out);
    WindowsDeleteString(s);
    return hr;
}

static void number(const WCHAR *language, double value, int fraction, int grouped, const WCHAR *want)
{
    void *f = factory(L"Windows.Globalization.NumberFormatting.DecimalFormatter", &I_DecimalFactory), *o = NULL, *n;
    HSTRING got = NULL;
    HRESULT hr;
    if (!f) return;
    wcscpy(lang, language);
    if ((hr = CALL(f, 6, &langs, (HSTRING)0, &o))) { say("decimal formatter", hr, 0, want); return; }
    CALL(o, 11, fraction);
    CALL(o, 13, grouped);
    n = query(o, &I_Formatter);
    hr = CALLD(n, 8, double, value, &got);
    say("number", hr, got, want);
}

static void parse(const WCHAR *language, const WCHAR *text, int is_number, double want)
{
    void *f = factory(L"Windows.Globalization.NumberFormatting.DecimalFormatter", &I_DecimalFactory), *o = NULL, *p, *ref = NULL;
    double got = 0;
    char name[80];
    HRESULT hr;
    if (!f) return;
    wcscpy(lang, language);
    if (CALL(f, 6, &langs, (HSTRING)0, &o)) return;
    p = query(o, &I_Parser);
    hr = CALL(p, 8, str(text), &ref);
    sprintf(name, "parse %ls", text);
    same(name, hr, ref != NULL, is_number);
    if (ref && is_number)
    {
        hr = CALL(ref, 6, &got);
        same(name, hr, got, want);
    }
}

static void date(const WCHAR *language, const WCHAR *template, const WCHAR *want)
{
    void *f = factory(L"Windows.Globalization.DateTimeFormatting.DateTimeFormatter", &I_DateFactory), *o = NULL, *d;
    HSTRING got = NULL;
    HRESULT hr;
    char name[100];
    if (!f) return;
    sprintf(name, "%ls %ls", language, template);
    wcscpy(lang, language);
    if ((hr = CALL(f, 7, str(template), &langs, &o))) { say(name, hr, 0, want); return; }
    d = query(o, &I_Date2);
    hr = CALL(d, 6, (INT64)WHEN, str(L"UTC"), &got);
    say(name, hr, got, want);
}

int main(void)
{
    void *o = NULL, *p, *r, *q;
    double d;
    HSTRING s;
    INT64 t;
    HRESULT hr;
    int v;

    setvbuf(stdout, NULL, _IONBF, 0);
    RoInitialize(RO_INIT_MULTITHREADED);

    number(L"en-US", 1234567.5, 2, 1, L"1,234,567.50");
    number(L"en-US", 1234567.5, 0, 0, L"1234567.5");
    number(L"it-IT", 1234567.125, 0, 1, L"1.234.567,125");
    number(L"en-IN", 12345678.0, 0, 1, L"1,23,45,678");
    number(L"en-US", 0.0, 0, 0, L"0");
    number(L"en-US", 0.1, 0, 0, L"0.1");
    number(L"en-US", -0.3, 2, 0, L"-0.30");
    number(L"en-US", 1e21, 0, 0, L"1000000000000000000000");
    number(L"en-US", 0.000125, 0, 0, L"0.000125");
    parse(L"en-US", L"1,234.5", 1, 1234.5);
    parse(L"it-IT", L" -1234,5 ", 1, -1234.5);
    parse(L"en-US", L"12a", 0, 0);
    parse(L"en-US", L"", 0, 0);

    if ((p = factory(L"Windows.Globalization.NumberFormatting.PercentFormatter", &I_PercentFactory)))
    {
        wcscpy(lang, L"en-US");
        s = NULL;
        CALL(p, 6, &langs, (HSTRING)0, &o);
        CALL(o, 11, 0);
        hr = CALLD(query(o, &I_Formatter), 8, double, 0.07, &s);
        say("percent", hr, s, L"7%");
    }

    hr = activate(L"Windows.Globalization.NumberFormatting.IncrementNumberRounder", &r);
    same("increment rounder", hr, 0, 0);
    if (!hr)
    {
        q = query(r, &I_Increment);
        ((HRESULT (WINAPI ***)(void *, double))q)[0][9](q, 0.01);
        r = query(r, &I_Rounder);
        hr = CALLD(r, 11, double, 1.005, &d); same("round 1.005", hr, d, 1.01);
        hr = CALLD(r, 11, double, 2.344, &d); same("round 2.344", hr, d, 2.34);
        hr = CALLD(r, 11, double, -7.0, &d); same("round -7", hr, d, -7);
        /* and in a formatter, as a NumberBox has it */
        activate(L"Windows.Globalization.NumberFormatting.DecimalFormatter", &o);
        q = query(o, &I_RounderOption);
        hr = CALL(q, 7, r);
        same("put rounder", hr, 0, 0);
    }
    hr = activate(L"Windows.Globalization.NumberFormatting.SignificantDigitsNumberRounder", &r);
    same("digits rounder", hr, 0, 0);
    if (!hr)
    {
        q = query(r, &I_Digits);
        CALL(q, 9, 3);
        r = query(r, &I_Rounder);
        hr = CALLD(r, 11, double, 12345.0, &d); same("three digits", hr, d, 12300);
        hr = CALLD(r, 11, double, 0.0123456, &d); same("three small digits", hr, d, 0.0123);
    }

    date(L"en-US", L"longdate", L"Friday, December 25, 2026");
    date(L"en-US", L"shortdate", L"12/25/2026");
    date(L"en-US", L"month year", L"December 2026");
    date(L"en-US", L"month day", L"December 25");
    date(L"en-US", L"month.full", L"December");
    date(L"en-US", L"dayofweek.abbreviated", L"Fri");
    date(L"en-US", L"day", L"25");
    date(L"en-US", L"year", L"2026");
    date(L"en-US", L"hour minute", L"2:05 PM");
    date(L"en-US", L"longtime", L"2:05:09 PM");
    date(L"it-IT", L"longdate", L"venerd\x00ec 25 dicembre 2026");
    date(L"it-IT", L"shortdate", L"25/12/2026");
    date(L"it-IT", L"hour minute", L"14:05");
    date(L"it-IT", L"day month", L"25 dicembre");
    date(L"en-US", L"{day.integer(2)}/{month.integer(2)}/{year.abbreviated}", L"25/12/26");

    if ((p = factory(L"Windows.Globalization.Calendar", &I_CalendarFactory2)))
    {
        void *c = NULL, *c2 = NULL;
        wcscpy(lang, L"en-US");
        hr = CALL(p, 6, &langs, str(L"GregorianCalendar"), str(L"12HourClock"), str(L"UTC"), &c);
        same("calendar", hr, 0, 0);
        if (!hr)
        {
            /* the slots are those of ICalendar, from 6 */
#define GET(slot, name, want) v = -1; hr = CALL(c, slot, &v); same(name, hr, v, want)
            hr = CALL(c, 17, (INT64)WHEN); same("set", hr, 0, 0);
            GET(30, "year", 2026);
            GET(39, "month", 12);
            GET(52, "day", 25);
            GET(57, "day of the week", 5);
            GET(65, "period", 2);
            GET(73, "hour", 2);
            GET(78, "minute", 5);
            hr = CALL(c, 6, &c2); same("clone", hr, 0, 0);
            hr = CALL(c, 41, 2); same("two months more", hr, 0, 0);
            GET(39, "month", 2);
            GET(30, "year", 2027);
            hr = CALL(c, 53, 28); same("day 28", hr, 0, 0);
            GET(50, "last day", 28);
            hr = CALL(c, 53, 29); same("day 29 refused", hr == E_INVALIDARG ? 0 : 1, 0, 0);
            hr = CALL(c, 54, 1); same("a day more", hr, 0, 0);
            GET(39, "month", 3);
            GET(52, "day", 1);
            hr = CALL(c2, 16, &t); same("the clone's time", hr, t == WHEN, 1);
            v = 0; hr = CALL(c, 93, c2, &v); same("compare", hr, v, 1);
            hr = CALL(c, 7); same("least", hr, 0, 0);
            GET(30, "first year", 1);
            hr = CALL(c, 54, -1); same("before it", hr == E_INVALIDARG ? 0 : 1, 0, 0);
            hr = CALL(c, 8); same("most", hr, 0, 0);
            GET(30, "last year", 9999);
        }
    }
    if ((p = factory(L"Windows.Foundation.Uri", &I_UriFactory)))
    {
        HSTRING out = NULL;
        void *u = NULL, *u2 = NULL, *q;
        boolean yes = 0;

        hr = CALL(p, 6, str(L"ms-appx:///Assets/icon.png"), &u);
        same("uri", hr, 0, 0);
        if (u)
        {
            hr = CALL(u, 4, &out); say("class of a uri", hr, out, L"Windows.Foundation.Uri");
            hr = CALL(u, 16, &out); say("raw uri", hr, out, L"ms-appx:///Assets/icon.png");
            hr = CALL(u, 17, &out); say("scheme", hr, out, L"ms-appx");
            hr = CALL(u, 13, &out); say("path", hr, out, L"/Assets/icon.png");
            if ((q = query(u, &IID_IAgileObject))) IUnknown_Release((IUnknown *)q);
            if ((q = query(u, &IID_IMarshal))) IUnknown_Release((IUnknown *)q);
            if ((q = query(u, &I_UriCanonical)))
            {
                hr = CALL(q, 6, &out); say("canonical", hr, out, L"ms-appx:///Assets/icon.png");
            }
            hr = CALL(p, 6, str(L"ms-appx:///Assets/icon.png"), &u2);
            if (!hr) { hr = CALL(u, 21, u2, &yes); same("equal", hr, yes, 1); }
            hr = CALL(u, 22, str(L"/Other/a.png"), &u2); same("combine", hr, 0, 0);
            if (!hr) { hr = CALL(u2, 13, &out); say("combined", hr, out, L"/Other/a.png"); }
        }
        hr = CALL(p, 7, str(L"https://just.example/a/b.html"), str(L"../c.html?x=1"), &u); same("relative", hr, 0, 0);
        if (!hr) { hr = CALL(u, 6, &out); say("relative uri", hr, out, L"https://just.example/c.html?x=1"); }
        if ((q = query(p, &I_UriEscape)))
        {
            hr = CALL(q, 7, str(L"a b/\u00e8"), &out); say("escape", hr, out, L"a%20b%2F%C3%A8");
            hr = CALL(q, 6, str(L"a%20b%2F%C3%A8"), &out); say("unescape", hr, out, L"a b/\u00e8");
        }
    }
    printf("glob: %d bad of %d\n", bad, done);
    return bad != 0;
}
