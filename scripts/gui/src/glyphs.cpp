/* Draws a few glyphs every way Windows programs draw them and prints each as
 * text, one character a pixel: the thin strokes must all be there. GTK
 * programs lose them. */
#include <windows.h>
#include <dwrite.h>
#include <stdio.h>
#include <stdlib.h>

static const char shade[] = " .:-=+*#%@";

static void art(const unsigned char *p, int w, int h, int stride, int max, int step)
{
    for (int y = 0; y < h; y++) {
        printf("  |");
        for (int x = 0; x < w; x++) {
            int v = 0;
            for (int i = 0; i < step; i++) v += p[y * stride + x * step + i];
            v /= step;
            putchar(shade[v >= max ? 9 : v * 9 / max]);
        }
        printf("|\n");
    }
}

static void gdi(HDC dc, wchar_t c, UINT format, int levels)
{
    GLYPHMETRICS gm;
    MAT2 m = {{0, 1}, {0, 0}, {0, 0}, {0, 1}};
    static unsigned char buf[20000], out[20000];
    DWORD size = GetGlyphOutlineW(dc, c, format, &gm, sizeof(buf), buf, &m);
    printf("gdi format %u '%c': %lu bytes, box %ux%u\n", format, (char)c, size, gm.gmBlackBoxX, gm.gmBlackBoxY);
    if (size == GDI_ERROR || !size) return;
    int w = gm.gmBlackBoxX, h = gm.gmBlackBoxY, stride;
    if (format == GGO_BITMAP) {
        stride = ((w + 31) & ~31) / 8;
        for (int y = 0; y < h; y++)
            for (int x = 0; x < w; x++) out[y * w + x] = (buf[y * stride + x / 8] >> (7 - x % 8)) & 1;
        art(out, w, h, w, 1, 1);
    } else {
        stride = (w + 3) & ~3;
        art(buf, w, h, stride, levels, 1);
    }
}

/* The same as cairo's Windows fonts: the letter drawn into a bitmap. */
static void textout(HFONT font, wchar_t c, int quality)
{
    BITMAPINFO bi = {{sizeof(BITMAPINFOHEADER), 24, -24, 1, 32, BI_RGB}};
    void *bits;
    HDC dc = CreateCompatibleDC(0);
    HBITMAP bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &bits, 0, 0);
    LOGFONTW lf;
    GetObjectW(font, sizeof(lf), &lf);
    lf.lfQuality = quality;
    HFONT f = CreateFontIndirectW(&lf);
    SelectObject(dc, bmp);
    SelectObject(dc, f);
    RECT r = {0, 0, 24, 24};
    FillRect(dc, &r, (HBRUSH)GetStockObject(WHITE_BRUSH));
    SetBkMode(dc, TRANSPARENT);
    TextOutW(dc, 2, 2, &c, 1);
    GdiFlush();
    unsigned char ink[24 * 24];
    for (int i = 0; i < 24 * 24; i++) ink[i] = 255 - ((unsigned char *)bits)[i * 4 + 1];
    printf("TextOut quality %d '%c'\n", quality, (char)c);
    art(ink, 18, 22, 24, 255, 1);
    DeleteDC(dc);
}

static void dwrite(IDWriteFactory *factory, IDWriteFontFace *face, float em, wchar_t c, DWRITE_RENDERING_MODE mode,
                   const DWRITE_MATRIX *matrix = 0)
{
    UINT32 cp = c;
    UINT16 index = 0;
    float advance = 0;
    DWRITE_GLYPH_OFFSET off = {0, 0};
    face->GetGlyphIndices(&cp, 1, &index);
    DWRITE_GLYPH_RUN run = {face, em, 1, &index, &advance, &off, FALSE, 0};
    IDWriteGlyphRunAnalysis *a = 0;
    HRESULT hr = factory->CreateGlyphRunAnalysis(&run, 1.0f, matrix, mode, DWRITE_MEASURING_MODE_NATURAL, 0.0f, 0.0f, &a);
    if (FAILED(hr)) { printf("dwrite mode %d: %08lx\n", mode, hr); return; }
    for (int type = 0; type < 2; type++) {
        RECT r = {0, 0, 0, 0};
        static unsigned char buf[60000];
        a->GetAlphaTextureBounds((DWRITE_TEXTURE_TYPE)type, &r);
        int w = r.right - r.left, h = r.bottom - r.top, step = type ? 3 : 1;
        printf("dwrite mode %d texture %d '%c': %dx%d\n", mode, type, (char)c, w, h);
        if (w <= 0 || h <= 0) continue;
        hr = a->CreateAlphaTexture((DWRITE_TEXTURE_TYPE)type, &r, buf, w * h * step);
        if (SUCCEEDED(hr)) art(buf, w, h, w * step, 255, step);
        else printf("  %08lx\n", hr);
    }
    a->Release();
}

int main(void)
{
    static const wchar_t *names[] = {L"Segoe UI", L"Arial", L"Tahoma"};
    IDWriteFactory *factory = 0;
    IDWriteGdiInterop *interop = 0;
    DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory), (IUnknown **)&factory);
    factory->GetGdiInterop(&interop);
    for (int n = 0; n < 3; n++) {
        HDC dc = CreateCompatibleDC(0);
        HFONT font = CreateFontW(-13, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, 0, 0, DEFAULT_QUALITY, 0, names[n]);
        SelectObject(dc, font);
        wchar_t face_name[128] = L"";
        GetTextFaceW(dc, 128, face_name);
        printf("== %ls -> %ls\n", names[n], face_name);
        IDWriteFontFace *face = 0;
        HRESULT hr = interop->CreateFontFaceFromHdc(dc, &face);
        for (const wchar_t *c = L"lTN"; *c; c++) {
            gdi(dc, *c, GGO_BITMAP, 1);
            gdi(dc, *c, GGO_GRAY4_BITMAP, 16);
            gdi(dc, *c, GGO_GRAY8_BITMAP, 64);
            textout(font, *c, ANTIALIASED_QUALITY);
            textout(font, *c, NONANTIALIASED_QUALITY);
            if (SUCCEEDED(hr)) {
                dwrite(factory, face, 13.0f, *c, DWRITE_RENDERING_MODE_ALIASED);
                dwrite(factory, face, 13.0f, *c, DWRITE_RENDERING_MODE_NATURAL);
                /* As cairo asks, so GTK programs: one em under a matrix of the
                 * size. It must look like the line above. */
                static const DWRITE_MATRIX scaled = {13.0f, 0.0f, 0.0f, 13.0f, 0.0f, 0.0f};
                printf("as cairo:\n");
                dwrite(factory, face, 1.0f, *c, DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC, &scaled);
            }
            fflush(stdout);
        }
        if (n == 0) continue;
    }
    printf("glyphs-done\n");
    return 0;
}
