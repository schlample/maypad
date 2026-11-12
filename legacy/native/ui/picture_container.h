#pragma once
#include "core_api.h"
#include <richole.h>
// Generated RTF may contain inert DIB pictures only. There is no
// embedded application, external moniker, drag/drop or in-place activation path.
class PictureContainer final:public IRichEditOleCallback {
    volatile LONG references=1;
public:
    unsigned storageRequests=0;
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID id,void** value)override{if(!value)return E_POINTER;*value=nullptr;if(id==IID_IUnknown||id==IID_IRichEditOleCallback){*value=static_cast<IRichEditOleCallback*>(this);AddRef();return S_OK;}return E_NOINTERFACE;}
    ULONG STDMETHODCALLTYPE AddRef()override{return InterlockedIncrement(&references);}
    ULONG STDMETHODCALLTYPE Release()override{auto count=InterlockedDecrement(&references);if(!count)delete this;return count;}
    HRESULT STDMETHODCALLTYPE GetNewStorage(LPSTORAGE* storage)override{if(!storage)return E_POINTER;*storage=nullptr;ILockBytes* bytes=nullptr;auto status=CreateILockBytesOnHGlobal(nullptr,TRUE,&bytes);if(FAILED(status))return status;status=StgCreateDocfileOnILockBytes(bytes,STGM_CREATE|STGM_READWRITE|STGM_SHARE_EXCLUSIVE,0,storage);bytes->Release();if(SUCCEEDED(status))++storageRequests;return status;}
    HRESULT STDMETHODCALLTYPE GetInPlaceContext(LPOLEINPLACEFRAME*,LPOLEINPLACEUIWINDOW*,LPOLEINPLACEFRAMEINFO)override{return E_NOTIMPL;}
    HRESULT STDMETHODCALLTYPE ShowContainerUI(BOOL)override{return S_OK;}
    HRESULT STDMETHODCALLTYPE QueryInsertObject(LPCLSID id,LPSTORAGE,LONG)override{return id&&*id==CLSID_StaticDib?S_OK:E_ACCESSDENIED;}
    HRESULT STDMETHODCALLTYPE DeleteObject(LPOLEOBJECT)override{return S_OK;}
    HRESULT STDMETHODCALLTYPE QueryAcceptData(LPDATAOBJECT,CLIPFORMAT*,DWORD,BOOL,HGLOBAL)override{return S_OK;}
    HRESULT STDMETHODCALLTYPE ContextSensitiveHelp(BOOL)override{return E_NOTIMPL;}
    HRESULT STDMETHODCALLTYPE GetClipboardData(CHARRANGE*,DWORD,LPDATAOBJECT*)override{return E_NOTIMPL;}
    HRESULT STDMETHODCALLTYPE GetDragDropEffect(BOOL,DWORD,LPDWORD effect)override{if(effect)*effect=DROPEFFECT_NONE;return S_OK;}
    HRESULT STDMETHODCALLTYPE GetContextMenu(WORD,LPOLEOBJECT,CHARRANGE*,HMENU* menu)override{if(menu)*menu=nullptr;return E_NOTIMPL;}
};
