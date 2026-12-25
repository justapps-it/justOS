/* Films and music as Windows programs play them (scripts/gui/films.steps):
 * films.exe <film> <music>. With Media Foundation's source reader, every
 * picture and every sound, counted; then DirectShow plays the music, and the
 * film in a window with its sound. */
#define COBJMACROS
#define INITGUID
#include <windows.h>
#include <stdio.h>
#include <dshow.h>
#include <mfapi.h>
#include <mfidl.h>
#include <mfreadwrite.h>
#include <mferror.h>

static void say(const char *what, HRESULT hr)
{
    printf("films: %s %08lx\n", what, (unsigned long)hr);
    fflush(stdout);
}

static HRESULT ask(IMFSourceReader *reader, DWORD stream, const GUID *major, const GUID *sub)
{
    IMFMediaType *type;
    HRESULT hr = MFCreateMediaType(&type);
    if (FAILED(hr))
        return hr;
    IMFMediaType_SetGUID(type, &MF_MT_MAJOR_TYPE, major);
    IMFMediaType_SetGUID(type, &MF_MT_SUBTYPE, sub);
    hr = IMFSourceReader_SetCurrentMediaType(reader, stream, NULL, type);
    IMFMediaType_Release(type);
    return hr;
}

/* Reads a stream to its end: how many samples, bytes and seconds. */
static void read_all(IMFSourceReader *reader, DWORD stream, const char *name)
{
    DWORD flags = 0, samples = 0, start = GetTickCount();
    unsigned long long bytes = 0, colours = 0;
    LONGLONG time = 0, last = 0;
    HRESULT hr = S_OK;

    while (!(flags & MF_SOURCE_READERF_ENDOFSTREAM))
    {
        IMFSample *sample = NULL;
        IMFMediaBuffer *buffer;
        BYTE *data;
        DWORD len;

        hr = IMFSourceReader_ReadSample(reader, stream, 0, NULL, &flags, &time, &sample);
        if (FAILED(hr))
            break;
        if (!sample)
            continue;
        last = time;
        if (SUCCEEDED(IMFSample_ConvertToContiguousBuffer(sample, &buffer)))
        {
            if (SUCCEEDED(IMFMediaBuffer_Lock(buffer, &data, NULL, &len)))
            {
                DWORD i;
                for (i = 0; i + 8 < len; i += 997)
                    colours += data[i] != data[i + 8];
                bytes += len;
                IMFMediaBuffer_Unlock(buffer);
            }
            IMFMediaBuffer_Release(buffer);
        }
        samples++;
        IMFSample_Release(sample);
    }
    printf("films: %s %lu samples, %llu bytes, to %.2f s, differing %llu, read in %lu ms, %08lx\n", name,
            samples, bytes, last / 1e7, colours, GetTickCount() - start, (unsigned long)hr);
    fflush(stdout);
}

static void foundation(const WCHAR *file, BOOL video)
{
    IMFAttributes *attributes;
    IMFSourceReader *reader;
    IMFMediaType *type;
    UINT64 size = 0;
    HRESULT hr;

    MFCreateAttributes(&attributes, 1);
    IMFAttributes_SetUINT32(attributes, &MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, TRUE);
    hr = MFCreateSourceReaderFromURL(file, attributes, &reader);
    say("source reader", hr);
    if (FAILED(hr))
        return;
    if (video)
    {
        say("pictures as RGB32", ask(reader, MF_SOURCE_READER_FIRST_VIDEO_STREAM, &MFMediaType_Video, &MFVideoFormat_RGB32));
        if (SUCCEEDED(IMFSourceReader_GetCurrentMediaType(reader, MF_SOURCE_READER_FIRST_VIDEO_STREAM, &type)))
        {
            IMFMediaType_GetUINT64(type, &MF_MT_FRAME_SIZE, &size);
            printf("films: size %ux%u\n", (UINT)(size >> 32), (UINT)size);
            IMFMediaType_Release(type);
        }
    }
    say("sound as PCM", ask(reader, MF_SOURCE_READER_FIRST_AUDIO_STREAM, &MFMediaType_Audio, &MFAudioFormat_PCM));
    if (video)
        read_all(reader, MF_SOURCE_READER_FIRST_VIDEO_STREAM, "video");
    else
        read_all(reader, MF_SOURCE_READER_FIRST_AUDIO_STREAM, "audio");
    IMFSourceReader_Release(reader);
    IMFAttributes_Release(attributes);
}

static void pump(DWORD ms)
{
    DWORD end = GetTickCount() + ms;
    MSG msg;
    while ((LONG)(end - GetTickCount()) > 0)
    {
        while (PeekMessageW(&msg, 0, 0, 0, PM_REMOVE))
        {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Sleep(5);
    }
}

static void direct_show(const WCHAR *file, BOOL video)
{
    IGraphBuilder *graph;
    IMediaControl *control;
    IMediaSeeking *seeking;
    IVideoWindow *window;
    LONGLONG at = 0;
    HRESULT hr;

    hr = CoCreateInstance(&CLSID_FilterGraph, NULL, CLSCTX_INPROC_SERVER, &IID_IGraphBuilder, (void **)&graph);
    if (FAILED(hr))
    {
        say("filter graph", hr);
        return;
    }
    say(video ? "DirectShow film" : "DirectShow music", hr = IGraphBuilder_RenderFile(graph, file, NULL));
    if (SUCCEEDED(hr))
    {
        IGraphBuilder_QueryInterface(graph, &IID_IMediaControl, (void **)&control);
        IGraphBuilder_QueryInterface(graph, &IID_IMediaSeeking, (void **)&seeking);
        if (video && SUCCEEDED(IGraphBuilder_QueryInterface(graph, &IID_IVideoWindow, (void **)&window)))
        {
            BSTR name = SysAllocString(L"Film");
            IVideoWindow_put_Caption(window, name);
            IVideoWindow_SetWindowPosition(window, 480, 200, 660, 520);
            IVideoWindow_Release(window);
        }
        say("run", IMediaControl_Run(control));
        pump(2500);
        IMediaSeeking_GetCurrentPosition(seeking, &at);
        printf("films: after 2.5 s it is at %.2f s\n", at / 1e7);
        printf(video ? "shown:%ls\n" : "heard:%ls\n", wcsrchr(file, '\\') + 1);
        fflush(stdout);
        if (video)
        {
            IMediaControl_Pause(control);
            pump(12000);
        }
        IMediaControl_Stop(control);
        IMediaSeeking_Release(seeking);
        IMediaControl_Release(control);
    }
    IGraphBuilder_Release(graph);
}

int main(void)
{
    int argc;
    WCHAR **argv = CommandLineToArgvW(GetCommandLineW(), &argc);

    if (argc < 3)
        return 2;
    CoInitializeEx(NULL, COINIT_APARTMENTTHREADED);
    say("MFStartup", MFStartup(MF_VERSION, MFSTARTUP_FULL));
    foundation(argv[1], TRUE);
    foundation(argv[1], FALSE);
    foundation(argv[2], FALSE);
    direct_show(argv[2], FALSE);
    direct_show(argv[1], TRUE);
    printf("done:%ls\n", wcsrchr(argv[1], '\\') + 1);
    return 0;
}
