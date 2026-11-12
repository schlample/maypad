#pragma once
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <cstddef>
#include <string>
#include <stdexcept>
#include "../vendor/nlohmann/json.hpp"
// cdecl UTF-8 JSON ABI. Only mypad_core_free releases returned storage.
using MyPadCoreRequest=char*(__cdecl*)(const unsigned char*,size_t);
using MyPadCoreFree=void(__cdecl*)(char*);
using MyPadCoreVersion=unsigned(__cdecl*)();
// Request envelope: {op:string,handle?:uint64,...}; response:
// {ok:true,result:any} or {ok:false,error:string}. Context IDs are never reused.
// Own the context across all in-flight jobs; join workers and close before DLL unload.
using Json=nlohmann::json;
inline std::wstring wide(const std::string& text){
    if(text.empty())return {};int n=MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,text.data(),static_cast<int>(text.size()),nullptr,0);if(n<=0)throw std::runtime_error("Invalid UTF-8 text");std::wstring value(n,L'\0');MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,text.data(),static_cast<int>(text.size()),value.data(),n);return value;
}
inline std::string utf8(const std::wstring& text){
    if(text.empty())return {};int n=WideCharToMultiByte(CP_UTF8,WC_ERR_INVALID_CHARS,text.data(),static_cast<int>(text.size()),nullptr,0,nullptr,nullptr);if(n<=0)throw std::runtime_error("Invalid Unicode text");std::string value(n,'\0');WideCharToMultiByte(CP_UTF8,WC_ERR_INVALID_CHARS,text.data(),static_cast<int>(text.size()),value.data(),n,nullptr,nullptr);return value;
}
class CoreApi {
    HMODULE module{};MyPadCoreRequest request{};MyPadCoreFree release{};
public:
    explicit CoreApi(const std::wstring& directory){
        module=LoadLibraryExW((directory+L"\\mypad_core.dll").c_str(),nullptr,LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_SYSTEM32);if(!module)throw std::runtime_error("Cannot load MyPad native data service");
        request=reinterpret_cast<MyPadCoreRequest>(GetProcAddress(module,"mypad_core_request"));release=reinterpret_cast<MyPadCoreFree>(GetProcAddress(module,"mypad_core_free"));auto version=reinterpret_cast<MyPadCoreVersion>(GetProcAddress(module,"mypad_core_version"));
        if(!request||!release||!version||version()!=1)throw std::runtime_error("MyPad native service ABI version mismatch");
    }
    CoreApi(const CoreApi&)=delete;CoreApi& operator=(const CoreApi&)=delete;
    // Keep the Rust service mapped until process shutdown. Owned contexts and
    // application worker threads close first; do not unload code under callbacks.
    Json call(const Json& value)const{
        const auto body=value.dump();char* response=request(reinterpret_cast<const unsigned char*>(body.data()),body.size());if(!response)throw std::runtime_error("Missing native service response");
        Json result;try{result=Json::parse(response);}catch(...){release(response);throw;}release(response);
        if(!result.value("ok",false))throw std::runtime_error(result.value("error",std::string("Native operation failed")));return result.at("result");
    }
};
