#pragma once
#include "core_api.h"
#include "../vendor/scintilla/Sci_Position.h"
#include "../vendor/scintilla/Scintilla.h"
class Editor {
public:
    HWND window{};HMODULE module{};unsigned created=0,released=0;
    void create(HWND parent,const std::wstring& directory){module=LoadLibraryExW((directory+L"\\Scintilla.dll").c_str(),nullptr,LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_SYSTEM32);if(!module)throw std::runtime_error("Cannot load native text control");window=CreateWindowExW(0,L"Scintilla",L"",WS_CHILD|WS_VISIBLE|WS_TABSTOP|WS_CLIPSIBLINGS,0,0,100,100,parent,nullptr,GetModuleHandleW(nullptr),nullptr);if(!window)throw std::runtime_error("Cannot create native text control");call(SCI_SETCODEPAGE,SC_CP_UTF8);call(SCI_SETEOLMODE,SC_EOL_LF);call(SCI_SETTECHNOLOGY,SC_TECHNOLOGY_DIRECTWRITE);call(SCI_SETMARGINWIDTHN,0,0);call(SCI_SETMARGINWIDTHN,1,0);call(SCI_SETMARGINLEFT,0,10);call(SCI_SETMARGINRIGHT,0,10);}
    LRESULT call(UINT message,WPARAM w=0,LPARAM l=0)const{return SendMessageW(window,message,w,l);}
    intptr_t makeBuffer(const std::string& value){auto document=call(SCI_CREATEDOCUMENT,value.size(),0);if(!document)throw std::runtime_error("Cannot allocate native text buffer");++created;call(SCI_SETDOCPOINTER,0,document);call(SCI_SETCODEPAGE,SC_CP_UTF8);setText(value);return document;}
    void attach(intptr_t buffer){call(SCI_SETDOCPOINTER,0,buffer);}
    void release(intptr_t buffer){if(buffer){call(SCI_RELEASEDOCUMENT,0,buffer);++released;}}
    std::string text()const{auto length=call(SCI_GETLENGTH);if(length<0||length>512*1024*1024)throw std::runtime_error("Native text buffer exceeds supported snapshot range");std::string result(static_cast<size_t>(length)+1,'\0');call(SCI_GETTEXT,result.size(),reinterpret_cast<LPARAM>(result.data()));result.resize(static_cast<size_t>(length));return result;}
    void setText(const std::string& value){call(SCI_CLEARALL);call(SCI_ADDTEXT,value.size(),reinterpret_cast<LPARAM>(value.data()));call(SCI_EMPTYUNDOBUFFER);}
    void replace(size_t from,size_t to,const std::string& value){call(SCI_BEGINUNDOACTION);call(SCI_SETTARGETSTART,from);call(SCI_SETTARGETEND,to);call(SCI_REPLACETARGET,value.size(),reinterpret_cast<LPARAM>(value.data()));call(SCI_ENDUNDOACTION);}
};
