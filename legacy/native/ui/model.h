#pragma once
#include "core_api.h"
#include <chrono>
#include <filesystem>
#include <vector>
#include <map>
#include <algorithm>
inline long long unixMs(){return std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::system_clock::now().time_since_epoch()).count();}
inline std::string uniqueId(){GUID id{};if(FAILED(CoCreateGuid(&id)))throw std::runtime_error("Cannot create a document identity");wchar_t text[40]{};StringFromGUID2(id,text,40);auto value=utf8(text);return value.substr(1,value.size()-2);}
inline Json defaultSession(){return {{"tabs",Json::array()},{"active",""},{"sidebar",false},{"theme","system"},{"wrap",true},{"lineNumbers",false},{"fontSize",15},{"recent",Json::array()}};}
inline Json newDocument(const std::string& text=""){return {{"id",uniqueId()},{"text",text},{"customTitle",""},{"mode","text"},{"path",nullptr},{"encoding","UTF-8"},{"bom",false},{"lineEnding","CRLF"},{"mixed",false},{"fingerprint",nullptr},{"version",1},{"savedText",""},{"modifiedAt",unixMs()},{"pinned",false},{"deletedAt",nullptr},{"cursor",0},{"large",false},{"loaded",true}};}
inline const std::string& textOf(const Json& document,const char* key="text"){static const std::string empty;auto found=document.find(key);return found!=document.end()&&found->is_string()?found->get_ref<const std::string&>():empty;}
inline std::string formatOf(const Json& d){return Json::array({d.value("encoding","UTF-8"),d.value("bom",false),d.value("lineEnding","CRLF")}).dump();}
inline std::string titleOf(const Json& d){
    auto name=d.value("customTitle",std::string());if(!name.empty())return name;
    if(d.contains("path")&&d["path"].is_string())return utf8(std::filesystem::path(wide(d["path"].get<std::string>())).filename().wstring());
    if(d.contains("displayTitle"))return d.value("displayTitle",std::string("未命名"));
    const auto& source=textOf(d);std::string result;bool started=false;unsigned characters=0;
    for(size_t i=0;i<source.size();){const auto c=static_cast<unsigned char>(source[i]);if(!started&&(c==' '||c=='\t'||c=='\r'||c=='\n')){++i;continue;}started=true;if(c=='\n'||c=='\r'||characters>=30)break;size_t count=c<0x80?1:c<0xe0?2:c<0xf0?3:4;result.append(source,i,std::min(count,source.size()-i));i+=count;++characters;}
    return result.empty()?"未命名":result;
}
inline size_t utf16ToByte(const std::string& text,size_t target){size_t units=0,index=0;while(index<text.size()&&units<target){auto c=static_cast<unsigned char>(text[index]);size_t bytes=c<0x80?1:c<0xe0?2:c<0xf0?3:4;if(units+(bytes==4?2:1)>target)break;units+=bytes==4?2:1;index+=bytes;}return std::min(index,text.size());}
inline size_t byteToUtf16(const std::string& text,size_t target){size_t units=0,index=0;target=std::min(target,text.size());while(index<target){auto c=static_cast<unsigned char>(text[index]);size_t bytes=c<0x80?1:c<0xe0?2:c<0xf0?3:4;if(index+bytes>target)break;units+=bytes==4?2:1;index+=bytes;}return units;}
struct NativeDocument {
    Json data;intptr_t buffer=0;long long acknowledged=0;bool bodyDirty=false;size_t contentGeneration=0;unsigned long long access=0;
    bool dirty()const{if(!data.contains("path")||!data["path"].is_string())return false;bool body=data.value("loaded",true)?bodyDirty:data.value("unloadedDirty",false);return body||data.value("externalChanged",false)||(data.contains("savedFormat")&&data["savedFormat"].is_string()&&data["savedFormat"].get<std::string>()!=formatOf(data));}
    bool meaningful()const{return !textOf(data).empty()||!data.value("customTitle",std::string()).empty()||data.value("unloadedDirty",false)||(data.contains("displayTitle")&&data["displayTitle"]!="未命名")||(data.contains("path")&&data["path"].is_string());}
};
