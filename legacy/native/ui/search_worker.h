#pragma once
#include "core_api.h"
#include <thread>
#include <mutex>
#include <condition_variable>
#include <deque>
#include <functional>
#include <optional>
#include <atomic>
constexpr UINT MYPAD_SEARCH_READY=WM_APP+30;
// The parent reuses a private process; every JSON line gets a fresh QuickJS VM.
class SearchWorker {
public:using Callback=std::function<void(bool,const Json&)>;
private:
    struct Job{unsigned long long epoch;Json request;Callback callback;};
    struct Result{unsigned long long epoch;bool ok;Json value;Callback callback;};
    struct Child{PROCESS_INFORMATION process{};HANDLE input{},output{};unsigned long long generation=0;};
    HWND window;std::wstring executable;std::mutex mutex;std::condition_variable wake;std::thread worker;
    Child child;HANDLE activeProcess{},processJob{};bool stopping=false,busy=false,warmRequested=true;
    unsigned long long epoch=0,processSequence=0,requestSequence=0,completed=0,terminations=0,invalidatedProcess=0;
    DWORD lastPid=0;std::optional<Job> pending;std::deque<Result> results;std::atomic<bool> initialized{false};
    static void close(HANDLE& handle){if(handle){CloseHandle(handle);handle=nullptr;}}
    void destroyChild(){
        initialized.store(false,std::memory_order_release);
        {std::lock_guard<std::mutex> lock(mutex);if(activeProcess==child.process.hProcess)activeProcess=nullptr;}
        if(child.process.hProcess){if(WaitForSingleObject(child.process.hProcess,0)==WAIT_TIMEOUT)TerminateProcess(child.process.hProcess,0xc004);WaitForSingleObject(child.process.hProcess,INFINITE);}
        close(child.input);close(child.output);close(child.process.hThread);close(child.process.hProcess);child=Child{};
    }
    bool current(unsigned long long expected){std::lock_guard<std::mutex> lock(mutex);return !stopping&&expected==epoch;}
    void ensureChild(unsigned long long expected){
        bool invalid=false;{std::lock_guard<std::mutex> lock(mutex);invalid=child.process.hProcess&&child.generation<=invalidatedProcess;}
        if(invalid)destroyChild();
        if(child.process.hProcess&&WaitForSingleObject(child.process.hProcess,0)==WAIT_OBJECT_0)destroyChild();
        if(child.process.hProcess)return;
        HANDLE inputRead{},outputWrite{};std::vector<unsigned char> attributes;
        try{
            SECURITY_ATTRIBUTES security{sizeof(security),nullptr,TRUE};
            if(!CreatePipe(&inputRead,&child.input,&security,0)||!CreatePipe(&child.output,&outputWrite,&security,0))throw std::runtime_error("Cannot create search pipes");
            if(!SetHandleInformation(child.input,HANDLE_FLAG_INHERIT,0)||!SetHandleInformation(child.output,HANDLE_FLAG_INHERIT,0))throw std::runtime_error("Cannot restrict search pipe inheritance");
            SIZE_T size=0;InitializeProcThreadAttributeList(nullptr,1,0,&size);attributes.resize(size);
            auto* list=reinterpret_cast<LPPROC_THREAD_ATTRIBUTE_LIST>(attributes.data());
            if(!InitializeProcThreadAttributeList(list,1,0,&size))throw std::runtime_error("Cannot initialize search handles");
            HANDLE inherited[]{inputRead,outputWrite};
            if(!UpdateProcThreadAttribute(list,0,PROC_THREAD_ATTRIBUTE_HANDLE_LIST,inherited,sizeof(inherited),nullptr,nullptr)){DeleteProcThreadAttributeList(list);throw std::runtime_error("Cannot restrict search handles");}
            STARTUPINFOEXW startup{};startup.StartupInfo.cb=sizeof(startup);startup.StartupInfo.dwFlags=STARTF_USESTDHANDLES|STARTF_USESHOWWINDOW;startup.StartupInfo.wShowWindow=SW_HIDE;startup.StartupInfo.hStdInput=inputRead;startup.StartupInfo.hStdOutput=outputWrite;startup.StartupInfo.hStdError=outputWrite;startup.lpAttributeList=list;
            auto command=L"\""+executable+L"\"";
            BOOL created=CreateProcessW(executable.c_str(),command.data(),nullptr,nullptr,TRUE,CREATE_NO_WINDOW|EXTENDED_STARTUPINFO_PRESENT|CREATE_SUSPENDED,nullptr,nullptr,&startup.StartupInfo,&child.process);
            DeleteProcThreadAttributeList(list);if(!created)throw std::runtime_error("Cannot start private search helper");
            if(!AssignProcessToJobObject(processJob,child.process.hProcess)||ResumeThread(child.process.hThread)==static_cast<DWORD>(-1))throw std::runtime_error("Cannot bind private helper lifetime to MyPad");
            close(inputRead);close(outputWrite);
            {std::lock_guard<std::mutex> lock(mutex);activeProcess=child.process.hProcess;child.generation=++processSequence;lastPid=child.process.dwProcessId;if(stopping||expected!=epoch){invalidatedProcess=child.generation;TerminateProcess(activeProcess,0xc001);}}
        }catch(...){close(inputRead);close(outputWrite);destroyChild();throw;}
    }
    Json evaluate(const Json& request,unsigned long long expected){
        auto started=GetTickCount64();ensureChild(expected);if(!current(expected))throw std::runtime_error("Search request was superseded");
        const auto createdAt=GetTickCount64(),wireId=++requestSequence;Json payload=request;payload["id"]=wireId;
        HANDLE done=CreateEventW(nullptr,TRUE,FALSE,nullptr);if(!done)throw std::runtime_error("Cannot create search deadline event");
        bool timedOut=false;std::thread watchdog;
        auto finishDeadline=[&]{SetEvent(done);if(watchdog.joinable())watchdog.join();CloseHandle(done);done=nullptr;};
        try{
            auto process=child.process.hProcess;
            watchdog=std::thread([&,process]{if(WaitForSingleObject(done,1500)==WAIT_TIMEOUT){timedOut=true;TerminateProcess(process,0xc002);}});
            auto line=payload.dump()+"\n";size_t offset=0;
            while(offset<line.size()){DWORD written=0;DWORD part=static_cast<DWORD>(std::min<size_t>(65536,line.size()-offset));if(!WriteFile(child.input,line.data()+offset,part,&written,nullptr)||!written)throw std::runtime_error("Search helper input was cancelled");offset+=written;}
            std::string output;char buffer[65536];bool complete=false;
            while(!complete){DWORD count=0;if(!ReadFile(child.output,buffer,sizeof(buffer),&count,nullptr)||!count)throw std::runtime_error("Search helper response was cancelled");if(output.size()+count>256*1024*1024)throw std::runtime_error("Search result exceeds the memory limit");output.append(buffer,count);complete=output.find('\n')!=std::string::npos;}
            finishDeadline();if(timedOut)throw std::runtime_error("搜索超时，已终止本次搜索；请缩小范围或调整正则");
            if(output.find('\n')+1!=output.size())throw std::runtime_error("Unexpected extra private search response");
            auto response=Json::parse(output);
            if(!response.contains("id")&&response["error"].is_string())throw std::runtime_error(response["error"].get<std::string>());
            if(response.value("id",0ULL)!=wireId)throw std::runtime_error("Search helper response identity mismatch");
            response["id"]=request.value("id",Json());response["_nativeTiming"]={{"process_create_ms",createdAt-started},{"roundtrip_ms",GetTickCount64()-createdAt},{"input_bytes",line.size()},{"process_generation",child.generation},{"wire_request",wireId},{"pid",child.process.dwProcessId}};
            {std::lock_guard<std::mutex> lock(mutex);if(stopping||expected!=epoch)throw std::runtime_error("Search request was superseded");initialized.store(true,std::memory_order_release);++completed;}return response;
        }catch(...){if(done)finishDeadline();destroyChild();if(timedOut)throw std::runtime_error("搜索超时，已终止本次搜索；请缩小范围或调整正则");throw;}
    }
    static Json warmRequest(){return {{"id",0},{"text",""},{"replace",false},{"query",{{"text",""},{"replacement",""},{"mode","literal"},{"caseSensitive",false},{"wholeWord",false}}}};}
    void rebuildAfterFailure(){unsigned long long expected;{std::lock_guard<std::mutex> lock(mutex);if(stopping||pending)return;expected=epoch;}try{evaluate(warmRequest(),expected);}catch(...){/* no retry spin; a later explicit request can retry */}}
    void run(){
        for(;;){std::optional<Job> job;unsigned long long expected;
            {std::unique_lock<std::mutex> lock(mutex);wake.wait(lock,[&]{return stopping||pending.has_value()||warmRequested;});if(stopping)break;expected=epoch;if(pending){job=std::move(pending);pending.reset();}warmRequested=false;busy=true;}
            Result result{expected,false,{},job?std::move(job->callback):Callback{}};
            try{result.value=evaluate(job?job->request:warmRequest(),expected);result.ok=true;}
            catch(const std::exception& error){result.value={{"error",error.what()}};if(job&&current(expected))rebuildAfterFailure();}
            {std::lock_guard<std::mutex> lock(mutex);busy=false;if(job&&expected==epoch&&!stopping)results.push_back(std::move(result));}
            PostMessageW(window,MYPAD_SEARCH_READY,0,0);
        }
        destroyChild();
    }
public:
    SearchWorker(HWND target,const std::wstring& directory):window(target),executable(directory+L"\\mypad_search.exe"){
        processJob=CreateJobObjectW(nullptr,nullptr);if(!processJob)throw std::runtime_error("Cannot create search lifetime job");
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION limits{};limits.BasicLimitInformation.LimitFlags=JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if(!SetInformationJobObject(processJob,JobObjectExtendedLimitInformation,&limits,sizeof(limits))){close(processJob);throw std::runtime_error("Cannot configure search lifetime job");}
        try{worker=std::thread([this]{run();});}catch(...){close(processJob);throw;}
    }
    ~SearchWorker(){finish();}
    bool ready()const{return initialized.load(std::memory_order_acquire);}
    void cancel(){std::lock_guard<std::mutex> lock(mutex);++epoch;pending.reset();results.clear();if(busy){initialized.store(false,std::memory_order_release);warmRequested=true;if(activeProcess){++terminations;invalidatedProcess=processSequence;TerminateProcess(activeProcess,0xc001);}}wake.notify_one();}
    void submit(Json request,Callback callback){std::lock_guard<std::mutex> lock(mutex);if(stopping)return;++epoch;pending=Job{epoch,std::move(request),std::move(callback)};results.clear();warmRequested=false;if(busy&&activeProcess){initialized.store(false,std::memory_order_release);++terminations;invalidatedProcess=processSequence;TerminateProcess(activeProcess,0xc001);}wake.notify_one();}
    void dispatch(){std::deque<Result> available;unsigned long long currentEpoch;{std::lock_guard<std::mutex> lock(mutex);available.swap(results);currentEpoch=epoch;}for(auto& result:available)if(result.epoch==currentEpoch&&result.callback)result.callback(result.ok,result.value);}
    Json diagnostics(){std::lock_guard<std::mutex> lock(mutex);return {{"ready",ready()},{"processes_created",processSequence},{"completed_requests",completed},{"terminations",terminations},{"last_pid",lastPid},{"busy",busy}};}
    void finish(){if(!worker.joinable()){close(processJob);return;}{std::lock_guard<std::mutex> lock(mutex);stopping=true;pending.reset();if(activeProcess)TerminateProcess(activeProcess,0xc001);}wake.notify_one();worker.join();close(processJob);}
};
