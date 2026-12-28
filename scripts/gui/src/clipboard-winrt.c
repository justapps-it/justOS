#define COBJMACROS
#include <windows.h>
#include <stdio.h>
#include <objbase.h>
#include <shellapi.h>
#include <shlobj.h>
#include <initguid.h>
#include <roapi.h>
#include <winstring.h>
#define WIDL_using_Windows_Foundation
#define WIDL_using_Windows_Foundation_Collections
#include "windows.foundation.h"
#define WIDL_using_Windows_Storage
#define WIDL_using_Windows_Storage_Streams
#define WIDL_using_Windows_UI
#define WIDL_using_Windows_Security_EnterpriseData
#define WIDL_using_Windows_ApplicationModel_DataTransfer
#include "windows.storage.h"
#include "windows.storage.streams.h"
#include "windows.applicationmodel.datatransfer.h"
#include "robuffer.h"
static int bad; static FILE *out;
#define T(x) do { HRESULT hr_ = (x); if (FAILED(hr_)) { bad++; fprintf(out, "FAIL %d %s %08lx\n", __LINE__, #x, hr_); } } while (0)
#define C(x) do { if (!(x)) { bad++; fprintf(out, "WRONG %d %s\n", __LINE__, #x); } } while (0)
static HSTRING hs(const WCHAR *s){HSTRING h;WindowsCreateString(s,wcslen(s),&h);return h;}
static void *fac(const WCHAR *n,const GUID *iid){void *o=NULL;HRESULT hr=RoGetActivationFactory(hs(n),iid,&o);if(FAILED(hr)){bad++;fprintf(out,"nofac %ls %08lx\n",n,hr);}return o;}
static void *act(const WCHAR *n,const GUID *iid){IInspectable*i;void*o=NULL;HRESULT hr=RoActivateInstance(hs(n),&i);if(FAILED(hr)){bad++;fprintf(out,"noact %ls %08lx\n",n,hr);return 0;}hr=IInspectable_QueryInterface(i,iid,&o);if(FAILED(hr)){bad++;fprintf(out,"noqi %ls %08lx\n",n,hr);}return o;}
static int events; 
static HRESULT WINAPI hq(IEventHandler_IInspectable*i,REFIID r,void**o){*o=i;return S_OK;}
static ULONG WINAPI ha(IEventHandler_IInspectable*i){return 2;}
static HRESULT WINAPI hi(IEventHandler_IInspectable*i,IInspectable*a,IInspectable*b){events++;return S_OK;}
static IEventHandler_IInspectableVtbl hv={hq,ha,ha,hi}; static IEventHandler_IInspectable handler={&hv};
static HRESULT WINAPI pi_(IDataProviderHandler*i,IDataProviderRequest*r){IPropertyValueStatics*p=fac(L"Windows.Foundation.PropertyValue",&IID_IPropertyValueStatics);IInspectable*v;T(IPropertyValueStatics_CreateString(p,hs(L"late"),&v));return IDataProviderRequest_SetData(r,v);}
static IDataProviderHandlerVtbl pv={(void*)hq,(void*)ha,(void*)ha,pi_}; static IDataProviderHandler provider={&pv};
static void pump(int ms){MSG m;DWORD e=GetTickCount()+ms;while((int)(e-GetTickCount())>0){while(PeekMessageW(&m,0,0,0,1))DispatchMessageW(&m);Sleep(5);}}
static BYTE bmp[54+4*4];
static const WCHAR *gettext(IDataPackageView*v,const WCHAR*f){IAsyncOperation_HSTRING*o;HSTRING s=0;HRESULT hr=IDataPackageView_GetCustomTextAsync(v,hs(f),&o);if(SUCCEEDED(hr))hr=IAsyncOperation_HSTRING_GetResults(o,&s);if(FAILED(hr)){bad++;fprintf(out,"text %ls %08lx\n",f,hr);}return WindowsGetStringRawBuffer(s,NULL);}
static UINT64 bitmapsize(IDataPackageView*v){IAsyncOperation_RandomAccessStreamReference*o;IRandomAccessStreamReference*r;IAsyncOperation_IRandomAccessStreamWithContentType*o2;IRandomAccessStreamWithContentType*t;IRandomAccessStream*s;UINT64 z=0;T(IDataPackageView_GetBitmapAsync(v,&o));T(IAsyncOperation_RandomAccessStreamReference_GetResults(o,&r));T(IRandomAccessStreamReference_OpenReadAsync(r,&o2));T(IAsyncOperation_IRandomAccessStreamWithContentType_GetResults(o2,&t));T(IRandomAccessStreamWithContentType_QueryInterface(t,&IID_IRandomAccessStream,(void**)&s));T(IRandomAccessStream_get_Size(s,&z));return z;}
int main(void)
{
    IClipboardStatics *cb; IDataPackage *p; IDataPackageView *v; IStandardDataFormatsStatics *f; IHtmlFormatHelperStatics *html; IBufferFactory*bf;
    IRandomAccessStream *ms,*ms2; IOutputStream *os; IBuffer *b; IBufferByteAccess *ba; BYTE *d; IAsyncOperationWithProgress_UINT32_UINT32 *w; IRandomAccessStreamReferenceStatics *rs; IRandomAccessStreamReference *r;
    IPropertyValueStatics *pvs; IInspectable *cv; HSTRING s,h; EventRegistrationToken tok; IUriRuntimeClassFactory *uf; IUriRuntimeClass *uri; UINT64 z; UINT32 n; boolean yes; IVectorView_HSTRING *fm; IDataPackagePropertySet *ps; IDataPackagePropertySetView *psv; IMap_HSTRING_IInspectable *map; IMapView_HSTRING_IInspectable *mapv; HANDLE g; HDROP hd; WCHAR path[260];
    out=fopen("C:\\cb.txt","w"); setvbuf(out,0,_IONBF,0);
    RoInitialize(RO_INIT_SINGLETHREADED);
    cb=fac(L"Windows.ApplicationModel.DataTransfer.Clipboard",&IID_IClipboardStatics);
    f=fac(L"Windows.ApplicationModel.DataTransfer.StandardDataFormats",&IID_IStandardDataFormatsStatics);
    html=fac(L"Windows.ApplicationModel.DataTransfer.HtmlFormatHelper",&IID_IHtmlFormatHelperStatics);
    pvs=fac(L"Windows.Foundation.PropertyValue",&IID_IPropertyValueStatics);
    uf=fac(L"Windows.Foundation.Uri",&IID_IUriRuntimeClassFactory);
    p=act(L"Windows.ApplicationModel.DataTransfer.DataPackage",&IID_IDataPackage);
    if(!cb||!p||!f||!html){fprintf(out,"cb bad %d\n",bad);return 1;}
    T(IClipboardStatics_add_ContentChanged(cb,&handler,&tok));
    T(IDataPackage_SetText(p,hs(L"ciao \x00e8")));
    T(IHtmlFormatHelperStatics_CreateHtmlFormat(html,hs(L"<b>gi\x00e0</b>"),&h));
    T(IHtmlFormatHelperStatics_GetStaticFragment(html,h,&s)); C(!wcscmp(WindowsGetStringRawBuffer(s,0),L"<b>gi\x00e0</b>"));
    T(IDataPackage_SetHtmlFormat(p,h));
    T(IUriRuntimeClassFactory_CreateUri(uf,hs(L"https://example.com/a"),&uri)); T(IDataPackage_SetUri(p,uri));
    /* a 2x2 picture in a memory stream */
    { BITMAPFILEHEADER *fh=(void*)bmp; BITMAPINFOHEADER *ih=(void*)(bmp+14); fh->bfType=0x4d42;fh->bfSize=sizeof(bmp);fh->bfOffBits=54;ih->biSize=40;ih->biWidth=2;ih->biHeight=2;ih->biPlanes=1;ih->biBitCount=32;ih->biSizeImage=16;memset(bmp+54,0x80,16);bmp[54]=0x12; }
    ms=act(L"Windows.Storage.Streams.InMemoryRandomAccessStream",&IID_IRandomAccessStream); bf=fac(L"Windows.Storage.Streams.Buffer",&IID_IBufferFactory);
    T(IBufferFactory_Create(bf,sizeof(bmp),&b)); T(IBuffer_QueryInterface(b,&IID_IBufferByteAccess,(void**)&ba)); T(IBufferByteAccess_Buffer(ba,&d)); memcpy(d,bmp,sizeof(bmp)); T(IBuffer_put_Length(b,sizeof(bmp)));
    T(IRandomAccessStream_QueryInterface(ms,&IID_IOutputStream,(void**)&os)); T(IOutputStream_WriteAsync(os,b,&w));
    T(IRandomAccessStream_CloneStream(ms,&ms2)); T(IRandomAccessStream_get_Size(ms2,&z)); C(z==sizeof(bmp)); T(IRandomAccessStream_get_Position(ms2,&z)); C(z==0);
    rs=fac(L"Windows.Storage.Streams.RandomAccessStreamReference",&IID_IRandomAccessStreamReferenceStatics); T(IRandomAccessStreamReferenceStatics_CreateFromStream(rs,ms,&r)); T(IDataPackage_SetBitmap(p,r));
    T(IPropertyValueStatics_CreateString(pvs,hs(L"mio"),&cv)); T(IDataPackage_SetData(p,hs(L"jo.custom"),cv));
    T(IDataPackage_SetDataProvider(p,hs(L"jo.late"),&provider));
    T(IDataPackage_get_Properties(p,&ps)); T(IDataPackagePropertySet_put_Title(ps,hs(L"titolo"))); T(IDataPackagePropertySet_QueryInterface(ps,&IID_IMap_HSTRING_IInspectable,(void**)&map)); T(IMap_HSTRING_IInspectable_Insert(map,hs(L"k"),cv,&yes));
    T(IDataPackage_put_RequestedOperation(p,DataPackageOperation_Copy));
    T(IClipboardStatics_SetContent(cb,p)); pump(500); C(events>=1);
    /* as the other programs see it */
    C(OpenClipboard(0));
    g=GetClipboardData(CF_UNICODETEXT); C(g&&!wcscmp(GlobalLock(g),L"ciao \x00e8"));
    g=GetClipboardData(RegisterClipboardFormatW(L"HTML Format")); C(g&&strstr(GlobalLock(g),"<b>gi\xc3\xa0</b>"));
    g=GetClipboardData(CF_DIB); C(g!=0); if(g){BITMAPINFOHEADER*i=GlobalLock(g);C(i->biWidth==2&&i->biHeight==2&&i->biBitCount==32);C(((BYTE*)(i+1))[0]==0x12);}
    C(GetClipboardData(CF_BITMAP)!=0);
    g=GetClipboardData(RegisterClipboardFormatW(L"UniformResourceLocatorW")); C(g&&!wcscmp(GlobalLock(g),L"https://example.com/a"));
    g=GetClipboardData(RegisterClipboardFormatW(L"jo.custom")); C(g&&!wcscmp(GlobalLock(g),L"mio"));
    g=GetClipboardData(RegisterClipboardFormatW(L"jo.late")); C(g&&!wcscmp(GlobalLock(g),L"late"));
    CloseClipboard();
    T(IClipboardStatics_GetContent(cb,&v)); C(!wcscmp(gettext(v,L"Text"),L"ciao \x00e8")); C(!wcscmp(gettext(v,L"jo.custom"),L"mio"));
    T(IDataPackageView_get_Properties(v,&psv)); T(IDataPackagePropertySetView_get_Title(psv,&s)); C(!wcscmp(WindowsGetStringRawBuffer(s,0),L"titolo"));
    T(IDataPackagePropertySetView_QueryInterface(psv,&IID_IMapView_HSTRING_IInspectable,(void**)&mapv)); T(IMapView_HSTRING_IInspectable_get_Size(mapv,&n)); C(n==1);
    /* what another program copies */
    GetSystemDirectoryW(path,260); events=0;
    C(OpenClipboard(0)); EmptyClipboard();
    { DROPFILES *df; WCHAR *q; HGLOBAL m=GlobalAlloc(GMEM_MOVEABLE|GMEM_ZEROINIT,4096); df=GlobalLock(m); df->pFiles=sizeof(*df); df->fWide=1; q=(WCHAR*)(df+1); wcscpy(q,L"C:\\windows\\notepad.exe"); wcscpy(q+wcslen(q)+1,path); GlobalUnlock(m); SetClipboardData(CF_HDROP,m);
      m=GlobalAlloc(GMEM_MOVEABLE,40); wcscpy(GlobalLock(m),L"altro"); GlobalUnlock(m); SetClipboardData(CF_UNICODETEXT,m);
      m=GlobalAlloc(GMEM_MOVEABLE,sizeof(bmp)-14); memcpy(GlobalLock(m),bmp+14,sizeof(bmp)-14); GlobalUnlock(m); SetClipboardData(CF_DIB,m); }
    CloseClipboard(); pump(500); C(events>=1);
    T(IClipboardStatics_GetContent(cb,&v)); T(IDataPackageView_get_AvailableFormats(v,&fm)); T(IVectorView_HSTRING_get_Size(fm,&n));
    { UINT32 i; for(i=0;i<n;i++){IVectorView_HSTRING_GetAt(fm,i,&s);fprintf(out,"format %ls\n",WindowsGetStringRawBuffer(s,0));} }
    T(IStandardDataFormatsStatics_get_StorageItems(f,&s)); T(IDataPackageView_Contains(v,s,&yes)); C(yes); T(IDataPackageView_Contains(v,hs(L"jo.custom"),&yes)); C(!yes);
    C(!wcscmp(gettext(v,L"Text"),L"altro"));
    { IAsyncOperation_IVectorView_IStorageItem *o; IVectorView_IStorageItem *items; IStorageItem *it; T(IDataPackageView_GetStorageItemsAsync(v,&o)); T(IAsyncOperation_IVectorView_IStorageItem_GetResults(o,&items)); T(IVectorView_IStorageItem_get_Size(items,&n)); C(n==2); T(IVectorView_IStorageItem_GetAt(items,0,&it)); T(IStorageItem_get_Name(it,&s)); C(!wcsicmp(WindowsGetStringRawBuffer(s,0),L"notepad.exe"));
      /* and the files back */
      p=act(L"Windows.ApplicationModel.DataTransfer.DataPackage",&IID_IDataPackage); { IIterable_IStorageItem *itb; T(IVectorView_IStorageItem_QueryInterface(items,&IID_IIterable_IStorageItem,(void**)&itb)); T(IDataPackage_SetStorageItemsReadOnly(p,itb)); } }
    z=bitmapsize(v); C(z==sizeof(bmp));
    T(IClipboardStatics_SetContent(cb,p)); C(OpenClipboard(0)); hd=GetClipboardData(CF_HDROP); C(hd&&DragQueryFileW(hd,~0u,0,0)==2); C(hd&&DragQueryFileW(hd,0,path,260)); C(!wcsicmp(path,L"C:\\windows\\notepad.exe")); CloseClipboard();
    T(IClipboardStatics_remove_ContentChanged(cb,tok)); pump(100); events=0; T(IClipboardStatics_Clear(cb)); pump(300); C(events==0);
    T(IClipboardStatics_GetContent(cb,&v)); T(IDataPackageView_get_AvailableFormats(v,&fm)); T(IVectorView_HSTRING_get_Size(fm,&n)); C(n==0);
    fprintf(out,"cb bad %d\n",bad); fclose(out); return 0;
}
