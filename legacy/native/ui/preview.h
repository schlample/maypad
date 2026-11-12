#pragma once
#include "core_api.h"
#include <richedit.h>
#include <richole.h>
#include <tom.h>
#include <algorithm>
#include <cstring>
#include "picture_container.h"
inline void enableNativePictures(HWND window){auto* callback=new PictureContainer;auto accepted=SendMessageW(window,EM_SETOLECALLBACK,0,reinterpret_cast<LPARAM>(callback));callback->Release();if(!accepted)throw std::runtime_error("Cannot initialize native picture container");}
struct RtfInput{const std::string* text;size_t position{};};
inline DWORD CALLBACK readRtf(DWORD_PTR cookie,LPBYTE buffer,LONG capacity,LONG* count){auto& input=*reinterpret_cast<RtfInput*>(cookie);size_t size=std::min(static_cast<size_t>(capacity),input.text->size()-input.position);std::memcpy(buffer,input.text->data()+input.position,size);input.position+=size;*count=static_cast<LONG>(size);return 0;}
inline DWORD CALLBACK writeRtf(DWORD_PTR cookie,LPBYTE buffer,LONG count,LONG* written){reinterpret_cast<std::string*>(cookie)->append(reinterpret_cast<char*>(buffer),count);*written=count;return 0;}
inline void streamRtf(HWND window,const std::string& rtf){RtfInput input{&rtf};EDITSTREAM stream{};stream.dwCookie=reinterpret_cast<DWORD_PTR>(&input);stream.pfnCallback=readRtf;SendMessageW(window,EM_STREAMIN,SF_RTF,reinterpret_cast<LPARAM>(&stream));if(stream.dwError)throw std::runtime_error("Native Markdown stream failed");}
inline std::wstring previewText(HWND window,bool visibleOnly=false){GETTEXTLENGTHEX length{GTL_PRECISE|GTL_NUMCHARS,1200};auto n=SendMessageW(window,EM_GETTEXTLENGTHEX,reinterpret_cast<WPARAM>(&length),0);if(n<0||n>8*1024*1024)throw std::runtime_error("Unexpected preview text length");std::wstring value(static_cast<size_t>(n)+1,L'\0');GETTEXTEX request{};request.cb=static_cast<DWORD>(value.size()*sizeof(wchar_t));request.codepage=1200;request.flags=visibleOnly?GT_NOHIDDENTEXT:GT_DEFAULT;auto got=SendMessageW(window,EM_GETTEXTEX,reinterpret_cast<WPARAM>(&request),reinterpret_cast<LPARAM>(value.data()));if(got<0)throw std::runtime_error("Cannot read native preview");value.resize(static_cast<size_t>(got));return value;}
inline std::string previewRtf(HWND window){std::string value;EDITSTREAM stream{};stream.dwCookie=reinterpret_cast<DWORD_PTR>(&value);stream.pfnCallback=writeRtf;SendMessageW(window,EM_STREAMOUT,SF_RTF,reinterpret_cast<LPARAM>(&stream));if(stream.dwError)throw std::runtime_error("Cannot serialize native preview");return value;}
inline CHARFORMAT2W previewFormat(HWND window,LONG from,LONG to){CHARRANGE range{from,to};SendMessageW(window,EM_EXSETSEL,0,reinterpret_cast<LPARAM>(&range));CHARFORMAT2W format{};format.cbSize=sizeof(format);SendMessageW(window,EM_GETCHARFORMAT,SCF_SELECTION,reinterpret_cast<LPARAM>(&format));return format;}
inline std::wstring previewUrl(HWND window,LONG from,LONG to){
    IRichEditOle* ole=nullptr;ITextDocument2* document=nullptr;ITextRange2* range=nullptr;BSTR url=nullptr;std::wstring result;
    if(SendMessageW(window,EM_GETOLEINTERFACE,0,reinterpret_cast<LPARAM>(&ole))&&ole){
        if(SUCCEEDED(ole->QueryInterface(__uuidof(ITextDocument2),reinterpret_cast<void**>(&document)))&&document&&SUCCEEDED(document->Range2(from,to,&range))&&range&&SUCCEEDED(range->GetURL(&url))&&url)result.assign(url,SysStringLen(url));
    }
    if(url)SysFreeString(url);if(range)range->Release();if(document)document->Release();if(ole)ole->Release();if(result.size()>=2&&result.front()==L'"'&&result.back()==L'"')result=result.substr(1,result.size()-2);return result;
}
