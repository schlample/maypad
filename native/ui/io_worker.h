#pragma once
#include "core_api.h"
#include <thread>
#include <mutex>
#include <condition_variable>
#include <deque>
#include <functional>
#include <memory>
constexpr UINT MYPAD_IO_READY=WM_APP+10;
constexpr UINT MYPAD_CORE_EVENT=WM_APP+49;
class IoWorker {
public:
    using Callback=std::function<void(bool,const Json&)>;
private:
    struct Job{Json request;Callback callback;std::function<Json()> task;};
    struct Result{bool ok;Json value;Callback callback;};
    std::shared_ptr<CoreApi> core;HWND window;std::thread thread;std::mutex mutex;std::condition_variable wake;std::deque<Job> jobs;std::deque<Result> results;bool stopping=false;
    void run(){for(;;){Job job;{std::unique_lock<std::mutex> lock(mutex);wake.wait(lock,[&]{return stopping||!jobs.empty();});if(jobs.empty()&&stopping)return;job=std::move(jobs.front());jobs.pop_front();}Result result;result.callback=std::move(job.callback);try{result.value=job.task?job.task():core->call(job.request);result.ok=true;}catch(const std::exception& error){result.value={{"error",error.what()}};result.ok=false;}{std::lock_guard<std::mutex> lock(mutex);results.push_back(std::move(result));}PostMessageW(window,MYPAD_IO_READY,0,0);}}
public:
    IoWorker(std::shared_ptr<CoreApi> api,HWND target):core(std::move(api)),window(target){thread=std::thread([this]{run();});}
    ~IoWorker(){finish();}
    void submit(Json request,Callback callback){std::lock_guard<std::mutex> lock(mutex);if(stopping)throw std::runtime_error("Native IO worker is closing");jobs.push_back({std::move(request),std::move(callback),{}});wake.notify_one();}
    void submitTask(std::function<Json()> task,Callback callback){std::lock_guard<std::mutex> lock(mutex);if(stopping)throw std::runtime_error("Native IO worker is closing");jobs.push_back({{},std::move(callback),std::move(task)});wake.notify_one();}
    void discardPending(){std::lock_guard<std::mutex> lock(mutex);jobs.clear();}
    void dispatch(){std::deque<Result> ready;{std::lock_guard<std::mutex> lock(mutex);ready.swap(results);}for(auto& result:ready)if(result.callback)result.callback(result.ok,result.value);}
    void finish(){if(!thread.joinable())return;{std::lock_guard<std::mutex> lock(mutex);stopping=true;}wake.notify_one();thread.join();}
};
