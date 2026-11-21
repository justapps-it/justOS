/* A Windows program that draws with 3D interfaces, for justOS's check of
 * Wine's 3D (scripts/test-win3d.sh): Direct3D 9 and 11 go through wined3d
 * to OpenGL, OpenGL through winewayland.drv's EGL, Direct3D 12 through
 * vkd3d to Vulkan; on justOS all of them end in Mesa's llvmpipe and
 * lavapipe, drawn by the processor.
 *
 *   d3dtest d3d9|d3d11|gl|d3d12 [seconds]
 *   d3dtest vulkan
 *
 * Each 3D mode opens a 256x256 window, clears it to 2080c0 and draws a
 * triangle (Direct3D 12: a square, with a cleared rectangle) of e0a020
 * covering the middle, again every frame for `seconds` (default 20). After
 * the first frame it reads back what it drew and prints
 *
 *   d3dtest: <mode> renderer <what draws>
 *   d3dtest: <mode> center=e0a020 corner=2080c0
 *
 * then "d3dtest: <mode> frames <n>" at the end. `vulkan` only lists the
 * Vulkan devices ("d3dtest: vulkan device <name> api <x.y.z>").
 *
 * Build: x86_64-w64-mingw32-gcc -O2 -o d3dtest.exe d3dtest.c -ld3d9 -ld3d11
 *        -ldxgi -lopengl32 -lgdi32 -luuid
 * (scripts/test-win3d.sh does). */
#define COBJMACROS
#define INITGUID
#include <windows.h>
#include <d3d9.h>
#include <d3d11.h>
#include <d3d12.h>
#include <dxgi1_4.h>
#include <d3dcompiler.h>
#include <GL/gl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define W 256
#define H 256
#define BG_R 32
#define BG_G 128
#define BG_B 192
#define FG_R 224
#define FG_G 160
#define FG_B 32

static const char *mode;
static int seconds = 20;

static int fail(const char *what, HRESULT hr)
{
    printf("d3dtest: %s %s failed: 0x%08lx\n", mode, what, (unsigned long)hr);
    fflush(stdout);
    return 1;
}

/* The two pixels checked, from rows of 4-byte pixels; bgr: the bytes are
 * blue, green, red (D3DFMT_X8R8G8B8) instead of red, green, blue. */
static void report(const BYTE *rows, int pitch, int bgr, int flip)
{
    int cy = flip ? H - 1 - 150 : 150, ky = flip ? H - 1 - 4 : 4;
    const BYTE *c = rows + cy * pitch + 128 * 4, *k = rows + ky * pitch + 4 * 4;
    if (bgr)
        printf("d3dtest: %s center=%02x%02x%02x corner=%02x%02x%02x\n", mode, c[2], c[1], c[0], k[2], k[1], k[0]);
    else
        printf("d3dtest: %s center=%02x%02x%02x corner=%02x%02x%02x\n", mode, c[0], c[1], c[2], k[0], k[1], k[2]);
    fflush(stdout);
}

static LRESULT CALLBACK wndproc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp)
{
    if (msg == WM_DESTROY) {
        PostQuitMessage(0);
        return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

static HWND make_window(void)
{
    WNDCLASSW wc = {0};
    RECT r = {0, 0, W, H};
    char title[64];
    WCHAR wtitle[64];
    HWND hwnd;
    wc.style = CS_OWNDC;
    wc.lpfnWndProc = wndproc;
    wc.hInstance = GetModuleHandleW(NULL);
    wc.hCursor = LoadCursorW(NULL, (LPCWSTR)IDC_ARROW);
    wc.lpszClassName = L"d3dtest";
    RegisterClassW(&wc);
    AdjustWindowRect(&r, WS_OVERLAPPEDWINDOW, FALSE);
    snprintf(title, sizeof title, "d3dtest %s", mode);
    MultiByteToWideChar(CP_UTF8, 0, title, -1, wtitle, 64);
    hwnd = CreateWindowW(L"d3dtest", wtitle, WS_OVERLAPPEDWINDOW & ~WS_THICKFRAME & ~WS_MAXIMIZEBOX,
                         CW_USEDEFAULT, CW_USEDEFAULT, r.right - r.left, r.bottom - r.top, NULL, NULL, wc.hInstance, NULL);
    ShowWindow(hwnd, SW_SHOW);
    UpdateWindow(hwnd);
    return hwnd;
}

/* Messages, and whether the program goes on (the time is not up and the
 * window is still open). */
static int pump(DWORD start)
{
    MSG msg;
    while (PeekMessageW(&msg, NULL, 0, 0, PM_REMOVE)) {
        if (msg.message == WM_QUIT)
            return 0;
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    return GetTickCount() - start < (DWORD)seconds * 1000;
}

static void frames(int n)
{
    printf("d3dtest: %s frames %d\n", mode, n);
    fflush(stdout);
}

/* ---- Direct3D 9 ---------------------------------------------------- */

struct tlvertex { float x, y, z, rhw; DWORD color; };

static int run_d3d9(HWND hwnd)
{
    IDirect3D9 *d3d = Direct3DCreate9(D3D_SDK_VERSION);
    IDirect3DDevice9 *dev = NULL;
    D3DPRESENT_PARAMETERS pp = {0};
    D3DADAPTER_IDENTIFIER9 id;
    struct tlvertex tri[3] = {
        {128, 24, 0.5f, 1, D3DCOLOR_XRGB(FG_R, FG_G, FG_B)},
        {232, 224, 0.5f, 1, D3DCOLOR_XRGB(FG_R, FG_G, FG_B)},
        {24, 224, 0.5f, 1, D3DCOLOR_XRGB(FG_R, FG_G, FG_B)},
    };
    DWORD start = GetTickCount();
    HRESULT hr;
    int n = 0;
    if (!d3d)
        return fail("Direct3DCreate9", E_FAIL);
    if (SUCCEEDED(IDirect3D9_GetAdapterIdentifier(d3d, D3DADAPTER_DEFAULT, 0, &id)))
        printf("d3dtest: d3d9 renderer %s\n", id.Description);
    pp.Windowed = TRUE;
    pp.SwapEffect = D3DSWAPEFFECT_DISCARD;
    pp.BackBufferFormat = D3DFMT_X8R8G8B8;
    pp.BackBufferWidth = W;
    pp.BackBufferHeight = H;
    pp.hDeviceWindow = hwnd;
    pp.PresentationInterval = D3DPRESENT_INTERVAL_ONE;
    hr = IDirect3D9_CreateDevice(d3d, D3DADAPTER_DEFAULT, D3DDEVTYPE_HAL, hwnd, D3DCREATE_SOFTWARE_VERTEXPROCESSING, &pp, &dev);
    if (FAILED(hr))
        return fail("CreateDevice", hr);
    IDirect3DDevice9_SetRenderState(dev, D3DRS_CULLMODE, D3DCULL_NONE);
    IDirect3DDevice9_SetRenderState(dev, D3DRS_LIGHTING, FALSE);
    IDirect3DDevice9_SetFVF(dev, D3DFVF_XYZRHW | D3DFVF_DIFFUSE);
    do {
        IDirect3DDevice9_Clear(dev, 0, NULL, D3DCLEAR_TARGET, D3DCOLOR_XRGB(BG_R, BG_G, BG_B), 1.0f, 0);
        IDirect3DDevice9_BeginScene(dev);
        IDirect3DDevice9_DrawPrimitiveUP(dev, D3DPT_TRIANGLELIST, 1, tri, sizeof tri[0]);
        IDirect3DDevice9_EndScene(dev);
        if (n == 0) {
            IDirect3DSurface9 *back, *copy;
            D3DLOCKED_RECT lr;
            IDirect3DDevice9_GetBackBuffer(dev, 0, 0, D3DBACKBUFFER_TYPE_MONO, &back);
            IDirect3DDevice9_CreateOffscreenPlainSurface(dev, W, H, D3DFMT_X8R8G8B8, D3DPOOL_SYSTEMMEM, &copy, NULL);
            hr = IDirect3DDevice9_GetRenderTargetData(dev, back, copy);
            if (FAILED(hr))
                return fail("GetRenderTargetData", hr);
            IDirect3DSurface9_LockRect(copy, &lr, NULL, D3DLOCK_READONLY);
            report(lr.pBits, lr.Pitch, 1, 0);
            IDirect3DSurface9_UnlockRect(copy);
            IDirect3DSurface9_Release(copy);
            IDirect3DSurface9_Release(back);
        }
        hr = IDirect3DDevice9_Present(dev, NULL, NULL, NULL, NULL);
        if (FAILED(hr))
            return fail("Present", hr);
        n++;
    } while (pump(start));
    frames(n);
    IDirect3DDevice9_Release(dev);
    IDirect3D9_Release(d3d);
    return 0;
}

/* ---- Direct3D 11 --------------------------------------------------- */

static const char vs_src[] =
    "float4 main(uint id : SV_VertexID) : SV_Position\n"
    "{\n"
    "    float2 p = float2(0.0, 0.8125);\n"
    "    if (id == 1) p = float2(0.8125, -0.75);\n"
    "    if (id == 2) p = float2(-0.8125, -0.75);\n"
    "    return float4(p, 0.5, 1.0);\n"
    "}\n";
static const char ps_src[] =
    "float4 main() : SV_Target\n"
    "{\n"
    "    return float4(224.0 / 255.0, 160.0 / 255.0, 32.0 / 255.0, 1.0);\n"
    "}\n";

typedef HRESULT(WINAPI *compile_fn)(const void *, SIZE_T, const char *, const D3D_SHADER_MACRO *, ID3DInclude *, const char *,
                                    const char *, UINT, UINT, ID3DBlob **, ID3DBlob **);

static ID3DBlob *compile(compile_fn fn, const char *src, const char *target)
{
    ID3DBlob *code = NULL, *errors = NULL;
    HRESULT hr = fn(src, strlen(src), "d3dtest", NULL, NULL, "main", target, 0, 0, &code, &errors);
    if (FAILED(hr)) {
        printf("d3dtest: d3d11 compiling %s failed: 0x%08lx %s\n", target, (unsigned long)hr,
               errors ? (const char *)ID3D10Blob_GetBufferPointer(errors) : "");
        return NULL;
    }
    return code;
}

static int run_d3d11(HWND hwnd)
{
    DXGI_SWAP_CHAIN_DESC sd = {0};
    ID3D11Device *dev;
    ID3D11DeviceContext *ctx;
    IDXGISwapChain *chain;
    ID3D11Texture2D *back, *staging;
    ID3D11RenderTargetView *rtv;
    ID3D11VertexShader *vs;
    ID3D11PixelShader *ps;
    ID3D11RasterizerState *rs;
    D3D11_RASTERIZER_DESC rd = {0};
    D3D11_TEXTURE2D_DESC td;
    D3D11_VIEWPORT vp = {0, 0, W, H, 0, 1};
    D3D_FEATURE_LEVEL level;
    IDXGIDevice *dxgi;
    IDXGIAdapter *adapter;
    DXGI_ADAPTER_DESC ad;
    ID3DBlob *vsb, *psb;
    compile_fn fn;
    HMODULE comp;
    const float bg[4] = {BG_R / 255.0f, BG_G / 255.0f, BG_B / 255.0f, 1.0f};
    DWORD start = GetTickCount();
    HRESULT hr;
    int n = 0;

    sd.BufferCount = 1;
    sd.BufferDesc.Width = W;
    sd.BufferDesc.Height = H;
    sd.BufferDesc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    sd.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
    sd.OutputWindow = hwnd;
    sd.SampleDesc.Count = 1;
    sd.Windowed = TRUE;
    sd.SwapEffect = DXGI_SWAP_EFFECT_DISCARD;
    hr = D3D11CreateDeviceAndSwapChain(NULL, D3D_DRIVER_TYPE_HARDWARE, NULL, 0, NULL, 0, D3D11_SDK_VERSION, &sd, &chain, &dev,
                                       &level, &ctx);
    if (FAILED(hr))
        return fail("D3D11CreateDeviceAndSwapChain", hr);
    if (SUCCEEDED(ID3D11Device_QueryInterface(dev, &IID_IDXGIDevice, (void **)&dxgi)) &&
        SUCCEEDED(IDXGIDevice_GetAdapter(dxgi, &adapter)) && SUCCEEDED(IDXGIAdapter_GetDesc(adapter, &ad)))
        printf("d3dtest: d3d11 renderer %ls, feature level %x\n", ad.Description, level);
    comp = LoadLibraryA("d3dcompiler_47.dll");
    fn = comp ? (compile_fn)(void *)GetProcAddress(comp, "D3DCompile") : NULL;
    if (!fn)
        return fail("loading d3dcompiler_47", E_FAIL);
    if (!(vsb = compile(fn, vs_src, "vs_4_0")) || !(psb = compile(fn, ps_src, "ps_4_0")))
        return 1;
    hr = ID3D11Device_CreateVertexShader(dev, ID3D10Blob_GetBufferPointer(vsb), ID3D10Blob_GetBufferSize(vsb), NULL, &vs);
    if (FAILED(hr))
        return fail("CreateVertexShader", hr);
    hr = ID3D11Device_CreatePixelShader(dev, ID3D10Blob_GetBufferPointer(psb), ID3D10Blob_GetBufferSize(psb), NULL, &ps);
    if (FAILED(hr))
        return fail("CreatePixelShader", hr);
    rd.FillMode = D3D11_FILL_SOLID;
    rd.CullMode = D3D11_CULL_NONE;
    rd.DepthClipEnable = TRUE;
    ID3D11Device_CreateRasterizerState(dev, &rd, &rs);
    IDXGISwapChain_GetBuffer(chain, 0, &IID_ID3D11Texture2D, (void **)&back);
    ID3D11Device_CreateRenderTargetView(dev, (ID3D11Resource *)back, NULL, &rtv);
    ID3D11Texture2D_GetDesc(back, &td);
    td.Usage = D3D11_USAGE_STAGING;
    td.BindFlags = 0;
    td.CPUAccessFlags = D3D11_CPU_ACCESS_READ;
    td.MiscFlags = 0;
    ID3D11Device_CreateTexture2D(dev, &td, NULL, &staging);
    do {
        ID3D11DeviceContext_OMSetRenderTargets(ctx, 1, &rtv, NULL);
        ID3D11DeviceContext_RSSetViewports(ctx, 1, &vp);
        ID3D11DeviceContext_RSSetState(ctx, rs);
        ID3D11DeviceContext_ClearRenderTargetView(ctx, rtv, bg);
        ID3D11DeviceContext_IASetPrimitiveTopology(ctx, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        ID3D11DeviceContext_VSSetShader(ctx, vs, NULL, 0);
        ID3D11DeviceContext_PSSetShader(ctx, ps, NULL, 0);
        ID3D11DeviceContext_Draw(ctx, 3, 0);
        if (n == 0) {
            D3D11_MAPPED_SUBRESOURCE map;
            ID3D11DeviceContext_CopyResource(ctx, (ID3D11Resource *)staging, (ID3D11Resource *)back);
            hr = ID3D11DeviceContext_Map(ctx, (ID3D11Resource *)staging, 0, D3D11_MAP_READ, 0, &map);
            if (FAILED(hr))
                return fail("Map", hr);
            report(map.pData, map.RowPitch, 0, 0);
            ID3D11DeviceContext_Unmap(ctx, (ID3D11Resource *)staging, 0);
        }
        hr = IDXGISwapChain_Present(chain, 1, 0);
        if (FAILED(hr))
            return fail("Present", hr);
        n++;
    } while (pump(start));
    frames(n);
    return 0;
}

/* ---- OpenGL (WGL) -------------------------------------------------- */

static int run_gl(HWND hwnd)
{
    PIXELFORMATDESCRIPTOR pfd = {sizeof pfd, 1, PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER, PFD_TYPE_RGBA, 32};
    static BYTE pixels[W * H * 4];
    HDC dc = GetDC(hwnd);
    HGLRC rc;
    DWORD start = GetTickCount();
    int fmt, n = 0;
    pfd.cDepthBits = 24;
    fmt = ChoosePixelFormat(dc, &pfd);
    if (!fmt || !SetPixelFormat(dc, fmt, &pfd))
        return fail("SetPixelFormat", GetLastError());
    rc = wglCreateContext(dc);
    if (!rc || !wglMakeCurrent(dc, rc))
        return fail("wglCreateContext", GetLastError());
    printf("d3dtest: gl renderer %s, OpenGL %s\n", (const char *)glGetString(GL_RENDERER), (const char *)glGetString(GL_VERSION));
    do {
        glViewport(0, 0, W, H);
        glClearColor(BG_R / 255.0f, BG_G / 255.0f, BG_B / 255.0f, 1.0f);
        glClear(GL_COLOR_BUFFER_BIT);
        glBegin(GL_TRIANGLES);
        glColor3ub(FG_R, FG_G, FG_B);
        glVertex2f(0.0f, 0.8125f);
        glVertex2f(0.8125f, -0.75f);
        glVertex2f(-0.8125f, -0.75f);
        glEnd();
        if (n == 0) {
            glReadPixels(0, 0, W, H, GL_RGBA, GL_UNSIGNED_BYTE, pixels);
            report(pixels, W * 4, 0, 1);
        }
        SwapBuffers(dc);
        n++;
    } while (pump(start));
    frames(n);
    wglMakeCurrent(NULL, NULL);
    wglDeleteContext(rc);
    return 0;
}

/* ---- Direct3D 12 (vkd3d) ------------------------------------------- */

static void barrier(ID3D12GraphicsCommandList *list, ID3D12Resource *res, D3D12_RESOURCE_STATES from, D3D12_RESOURCE_STATES to)
{
    D3D12_RESOURCE_BARRIER b = {0};
    b.Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
    b.Transition.pResource = res;
    b.Transition.Subresource = D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
    b.Transition.StateBefore = from;
    b.Transition.StateAfter = to;
    ID3D12GraphicsCommandList_ResourceBarrier(list, 1, &b);
}

static int run_d3d12(HWND hwnd)
{
    ID3D12Device *dev;
    ID3D12CommandQueue *queue;
    ID3D12CommandAllocator *alloc;
    ID3D12GraphicsCommandList *list;
    ID3D12DescriptorHeap *heap;
    ID3D12Resource *bufs[2], *readback;
    ID3D12Fence *fence;
    IDXGIFactory4 *factory;
    IDXGISwapChain1 *chain1;
    IDXGISwapChain3 *chain;
    IDXGIAdapter1 *adapter;
    DXGI_ADAPTER_DESC1 ad;
    D3D12_COMMAND_QUEUE_DESC qd = {0};
    D3D12_DESCRIPTOR_HEAP_DESC hd = {0};
    DXGI_SWAP_CHAIN_DESC1 sd = {0};
    D3D12_HEAP_PROPERTIES hp = {0};
    D3D12_RESOURCE_DESC rd = {0};
    D3D12_CPU_DESCRIPTOR_HANDLE base;
    UINT step, i;
    HMODULE d3d12;
    PFN_D3D12_CREATE_DEVICE create;
    HANDLE event = CreateEventW(NULL, FALSE, FALSE, NULL);
    const float bg[4] = {BG_R / 255.0f, BG_G / 255.0f, BG_B / 255.0f, 1.0f};
    const float fg[4] = {FG_R / 255.0f, FG_G / 255.0f, FG_B / 255.0f, 1.0f};
    const D3D12_RECT square = {64, 64, 192, 192};
    UINT64 value = 0;
    DWORD start = GetTickCount();
    HRESULT hr;
    int n = 0;

    hr = CreateDXGIFactory2(0, &IID_IDXGIFactory4, (void **)&factory);
    if (FAILED(hr))
        return fail("CreateDXGIFactory2", hr);
    if (SUCCEEDED(IDXGIFactory4_EnumAdapters1(factory, 0, &adapter)) && SUCCEEDED(IDXGIAdapter1_GetDesc1(adapter, &ad)))
        printf("d3dtest: d3d12 renderer %ls\n", ad.Description);
    /* Loaded here, so that the other modes run without d3d12.dll. */
    d3d12 = LoadLibraryA("d3d12.dll");
    create = d3d12 ? (PFN_D3D12_CREATE_DEVICE)(void *)GetProcAddress(d3d12, "D3D12CreateDevice") : NULL;
    if (!create)
        return fail("loading d3d12", E_FAIL);
    hr = create(NULL, D3D_FEATURE_LEVEL_11_0, &IID_ID3D12Device, (void **)&dev);
    if (FAILED(hr))
        return fail("D3D12CreateDevice", hr);
    qd.Type = D3D12_COMMAND_LIST_TYPE_DIRECT;
    hr = ID3D12Device_CreateCommandQueue(dev, &qd, &IID_ID3D12CommandQueue, (void **)&queue);
    if (FAILED(hr))
        return fail("CreateCommandQueue", hr);
    sd.Width = W;
    sd.Height = H;
    sd.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    sd.SampleDesc.Count = 1;
    sd.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
    sd.BufferCount = 2;
    sd.SwapEffect = DXGI_SWAP_EFFECT_FLIP_DISCARD;
    hr = IDXGIFactory4_CreateSwapChainForHwnd(factory, (IUnknown *)queue, hwnd, &sd, NULL, NULL, &chain1);
    if (FAILED(hr))
        return fail("CreateSwapChainForHwnd", hr);
    IDXGISwapChain1_QueryInterface(chain1, &IID_IDXGISwapChain3, (void **)&chain);
    hd.Type = D3D12_DESCRIPTOR_HEAP_TYPE_RTV;
    hd.NumDescriptors = 2;
    ID3D12Device_CreateDescriptorHeap(dev, &hd, &IID_ID3D12DescriptorHeap, (void **)&heap);
    heap->lpVtbl->GetCPUDescriptorHandleForHeapStart(heap, &base);
    step = ID3D12Device_GetDescriptorHandleIncrementSize(dev, D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
    for (i = 0; i < 2; i++) {
        D3D12_CPU_DESCRIPTOR_HANDLE h = {base.ptr + i * step};
        IDXGISwapChain3_GetBuffer(chain, i, &IID_ID3D12Resource, (void **)&bufs[i]);
        ID3D12Device_CreateRenderTargetView(dev, bufs[i], NULL, h);
    }
    /* Where the first frame is copied to be read: rows of 256 pixels,
     * 1024 bytes (a multiple of the 256 D3D12 asks for). */
    hp.Type = D3D12_HEAP_TYPE_READBACK;
    rd.Dimension = D3D12_RESOURCE_DIMENSION_BUFFER;
    rd.Width = W * H * 4;
    rd.Height = 1;
    rd.DepthOrArraySize = 1;
    rd.MipLevels = 1;
    rd.SampleDesc.Count = 1;
    rd.Layout = D3D12_TEXTURE_LAYOUT_ROW_MAJOR;
    hr = ID3D12Device_CreateCommittedResource(dev, &hp, D3D12_HEAP_FLAG_NONE, &rd, D3D12_RESOURCE_STATE_COPY_DEST, NULL,
                                              &IID_ID3D12Resource, (void **)&readback);
    if (FAILED(hr))
        return fail("CreateCommittedResource", hr);
    ID3D12Device_CreateCommandAllocator(dev, D3D12_COMMAND_LIST_TYPE_DIRECT, &IID_ID3D12CommandAllocator, (void **)&alloc);
    ID3D12Device_CreateCommandList(dev, 0, D3D12_COMMAND_LIST_TYPE_DIRECT, alloc, NULL, &IID_ID3D12GraphicsCommandList,
                                   (void **)&list);
    ID3D12GraphicsCommandList_Close(list);
    ID3D12Device_CreateFence(dev, 0, D3D12_FENCE_FLAG_NONE, &IID_ID3D12Fence, (void **)&fence);
    do {
        UINT b = IDXGISwapChain3_GetCurrentBackBufferIndex(chain);
        D3D12_CPU_DESCRIPTOR_HANDLE h = {base.ptr + b * step};
        ID3D12CommandAllocator_Reset(alloc);
        ID3D12GraphicsCommandList_Reset(list, alloc, NULL);
        barrier(list, bufs[b], D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_STATE_RENDER_TARGET);
        ID3D12GraphicsCommandList_ClearRenderTargetView(list, h, bg, 0, NULL);
        ID3D12GraphicsCommandList_ClearRenderTargetView(list, h, fg, 1, &square);
        if (n == 0) {
            D3D12_TEXTURE_COPY_LOCATION dst = {0}, src = {0};
            barrier(list, bufs[b], D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COPY_SOURCE);
            dst.pResource = readback;
            dst.Type = D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;
            dst.PlacedFootprint.Footprint.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
            dst.PlacedFootprint.Footprint.Width = W;
            dst.PlacedFootprint.Footprint.Height = H;
            dst.PlacedFootprint.Footprint.Depth = 1;
            dst.PlacedFootprint.Footprint.RowPitch = W * 4;
            src.pResource = bufs[b];
            src.Type = D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;
            ID3D12GraphicsCommandList_CopyTextureRegion(list, &dst, 0, 0, 0, &src, NULL);
            barrier(list, bufs[b], D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_PRESENT);
        } else {
            barrier(list, bufs[b], D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_PRESENT);
        }
        ID3D12GraphicsCommandList_Close(list);
        ID3D12CommandQueue_ExecuteCommandLists(queue, 1, (ID3D12CommandList **)&list);
        hr = IDXGISwapChain3_Present(chain, 1, 0);
        if (FAILED(hr))
            return fail("Present", hr);
        /* One frame at a time: the allocator is reset at the next. */
        ID3D12CommandQueue_Signal(queue, fence, ++value);
        if (ID3D12Fence_GetCompletedValue(fence) < value) {
            ID3D12Fence_SetEventOnCompletion(fence, value, event);
            WaitForSingleObject(event, INFINITE);
        }
        if (n == 0) {
            D3D12_RANGE r = {0, W * H * 4};
            void *p;
            hr = ID3D12Resource_Map(readback, 0, &r, &p);
            if (FAILED(hr))
                return fail("Map", hr);
            /* The center and corner of the square pattern are where the
             * triangle's are. */
            report(p, W * 4, 0, 0);
            ID3D12Resource_Unmap(readback, 0, NULL);
        }
        n++;
    } while (pump(start));
    frames(n);
    return 0;
}

/* ---- Vulkan: the devices ------------------------------------------- */

/* The few Vulkan declarations needed, from the Vulkan specification. */
typedef struct {
    int sType;
    const void *pNext;
    const char *pApplicationName;
    unsigned applicationVersion;
    const char *pEngineName;
    unsigned engineVersion;
    unsigned apiVersion;
} vk_app_info;
typedef struct {
    int sType;
    const void *pNext;
    unsigned flags;
    const vk_app_info *pApplicationInfo;
    unsigned enabledLayerCount;
    const char *const *ppEnabledLayerNames;
    unsigned enabledExtensionCount;
    const char *const *ppEnabledExtensionNames;
} vk_instance_info;
typedef int(WINAPI *vk_create_instance)(const vk_instance_info *, const void *, void **);
typedef int(WINAPI *vk_enumerate)(void *, unsigned *, void **);
typedef void(WINAPI *vk_properties)(void *, void *);
typedef void *(WINAPI *vk_proc)(void *, const char *);

static int run_vulkan(void)
{
    HMODULE vk = LoadLibraryA("vulkan-1.dll");
    vk_proc get = vk ? (vk_proc)(void *)GetProcAddress(vk, "vkGetInstanceProcAddr") : NULL;
    vk_app_info app = {0, NULL, "d3dtest", 1, NULL, 0, (1u << 22) | (1u << 12)};
    vk_instance_info info = {1, NULL, 0, &app, 0, NULL, 0, NULL};
    void *inst, *devs[8];
    unsigned count = 8, i;
    int r;
    if (!get)
        return fail("loading vulkan-1", E_FAIL);
    r = ((vk_create_instance)get(NULL, "vkCreateInstance"))(&info, NULL, &inst);
    if (r)
        return fail("vkCreateInstance", r);
    r = ((vk_enumerate)get(inst, "vkEnumeratePhysicalDevices"))(inst, &count, devs);
    if (r < 0)
        return fail("vkEnumeratePhysicalDevices", r);
    for (i = 0; i < count; i++) {
        /* VkPhysicalDeviceProperties: apiVersion at 0, deviceName at 20. */
        static unsigned char props[1024];
        unsigned api;
        ((vk_properties)get(inst, "vkGetPhysicalDeviceProperties"))(devs[i], props);
        memcpy(&api, props, 4);
        printf("d3dtest: vulkan device %s api %u.%u.%u\n", (const char *)props + 20, api >> 22, (api >> 12) & 0x3ff, api & 0xfff);
    }
    printf("d3dtest: vulkan %u devices\n", count);
    fflush(stdout);
    return 0;
}

int main(int argc, char **argv)
{
    mode = argc > 1 ? argv[1] : "d3d9";
    if (argc > 2)
        seconds = atoi(argv[2]);
    if (!strcmp(mode, "vulkan"))
        return run_vulkan();
    if (!strcmp(mode, "d3d9"))
        return run_d3d9(make_window());
    if (!strcmp(mode, "d3d11"))
        return run_d3d11(make_window());
    if (!strcmp(mode, "gl"))
        return run_gl(make_window());
    if (!strcmp(mode, "d3d12"))
        return run_d3d12(make_window());
    printf("usage: d3dtest d3d9|d3d11|gl|d3d12 [seconds] | vulkan\n");
    return 2;
}
