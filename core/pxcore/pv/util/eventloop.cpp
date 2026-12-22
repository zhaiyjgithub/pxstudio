/*
 * This file is part of the PXTOOL project.
 * PXTOOL is based on PulseView.
 *
 * Copyright (C) 2026 DreamSourceLab <support@dreamsourcelab.com>
 *
 * This program is free software; you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation; either version 2 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program; if not, write to the Free Software
 * Foundation, Inc., 51 Franklin St, Fifth Floor, Boston, MA  02110-1301 USA
 */
#include "eventloop.h"

#include <algorithm>
#include <atomic>

namespace pv {
namespace util {

namespace {
std::atomic<EventLoop *> g_instance{nullptr};
} // namespace

EventLoop::EventLoop()
    : _owner(std::this_thread::get_id()), _next_seq(1), _quit(false)
{
}

EventLoop::~EventLoop()
{
    EventLoop *self = this;
    g_instance.compare_exchange_strong(self, nullptr);
}

EventLoop *EventLoop::instance()
{
    return g_instance.load();
}

void EventLoop::set_instance(EventLoop *loop)
{
    g_instance.store(loop);
}

bool EventLoop::on_loop_thread() const
{
    return std::this_thread::get_id() == _owner;
}

void EventLoop::set_dispatch_hook(DispatchHook hook)
{
    std::lock_guard<std::mutex> lock(_mutex);
    _hook = std::move(hook);
}

void EventLoop::post(Task fn)
{
    {
        std::lock_guard<std::mutex> lock(_mutex);
        _tasks.push_back(std::move(fn));
    }
    _cv.notify_all();
}

TimerId EventLoop::post_after(int64_t ms, Task fn)
{
    std::lock_guard<std::mutex> lock(_mutex);
    const TimerId id = _next_seq++;
    const TimerKey key{Clock::now() + std::chrono::milliseconds(std::max<int64_t>(ms, 0)), id};
    _timers[key] = Timer{id, 0, std::make_shared<Task>(std::move(fn))};
    _timer_index[id] = key;
    _cv.notify_all();
    return id;
}

TimerId EventLoop::post_every(int64_t ms, Task fn)
{
    std::lock_guard<std::mutex> lock(_mutex);
    const int64_t interval = std::max<int64_t>(ms, 1);
    const TimerId id = _next_seq++;
    const TimerKey key{Clock::now() + std::chrono::milliseconds(interval), id};
    _timers[key] = Timer{id, interval, std::make_shared<Task>(std::move(fn))};
    _timer_index[id] = key;
    _cv.notify_all();
    return id;
}

bool EventLoop::cancel(TimerId id)
{
    std::lock_guard<std::mutex> lock(_mutex);
    auto it = _timer_index.find(id);
    if (it == _timer_index.end())
        return false;
    _timers.erase(it->second);
    _timer_index.erase(it);
    return true;
}

void EventLoop::invoke(Task fn)
{
    if (on_loop_thread())
        fn();
    else
        post(std::move(fn));
}

void EventLoop::quit()
{
    {
        std::lock_guard<std::mutex> lock(_mutex);
        _quit = true;
    }
    _cv.notify_all();
}

void EventLoop::dispatch(const Task &fn)
{
    DispatchHook hook;
    {
        std::lock_guard<std::mutex> lock(_mutex);
        hook = _hook;
    }
    if (hook)
        hook(fn);
    else
        fn();
}

/* One turn: the tasks that were queued when it began, then the timers due now. */
bool EventLoop::dispatch_turn()
{
    bool ran = false;
    size_t count;
    {
        std::lock_guard<std::mutex> lock(_mutex);
        count = _tasks.size();
    }
    for (size_t i = 0; i < count; i++) {
        Task fn;
        {
            std::lock_guard<std::mutex> lock(_mutex);
            if (_tasks.empty())
                break;
            fn = std::move(_tasks.front());
            _tasks.pop_front();
        }
        dispatch(fn);
        ran = true;
    }

    const Clock::time_point now = Clock::now();
    for (;;) {
        std::shared_ptr<Task> fn;
        {
            std::lock_guard<std::mutex> lock(_mutex);
            auto it = _timers.begin();
            if (it == _timers.end() || it->first.due > now)
                break;
            Timer timer = it->second;
            const Clock::time_point due = it->first.due;
            _timers.erase(it);
            fn = timer.fn;
            if (timer.interval_ms > 0) {
                /* Re-armed before the callback, so it can cancel itself; a loop that fell behind
                 * does not fire the missed runs in a burst. */
                const TimerKey key{
                    std::max(now, due) + std::chrono::milliseconds(timer.interval_ms),
                    _next_seq++};
                _timers[key] = timer;
                _timer_index[timer.id] = key;
            } else {
                _timer_index.erase(timer.id);
            }
        }
        dispatch(*fn);
        ran = true;
    }
    return ran;
}

bool EventLoop::has_ready_work_locked() const
{
    if (!_tasks.empty())
        return true;
    return !_timers.empty() && _timers.begin()->first.due <= Clock::now();
}

/* Sleeps until work is ready, quit() or max_ms (< 0: no limit). */
void EventLoop::wait_for_work(int64_t max_ms, bool stop_on_quit)
{
    std::unique_lock<std::mutex> lock(_mutex);
    if (has_ready_work_locked() || (stop_on_quit && _quit))
        return;
    Clock::time_point until = Clock::time_point::max();
    if (max_ms >= 0)
        until = Clock::now() + std::chrono::milliseconds(max_ms);
    if (!_timers.empty())
        until = std::min(until, _timers.begin()->first.due);
    if (until == Clock::time_point::max())
        _cv.wait(lock, [&] { return has_ready_work_locked() || (stop_on_quit && _quit); });
    else
        _cv.wait_until(lock, until,
                       [&] { return has_ready_work_locked() || (stop_on_quit && _quit); });
}

void EventLoop::run()
{
    if (!on_loop_thread())
        return;
    {
        std::lock_guard<std::mutex> lock(_mutex);
        _quit = false;
    }
    for (;;) {
        dispatch_turn();
        {
            std::lock_guard<std::mutex> lock(_mutex);
            if (_quit)
                return;
        }
        wait_for_work(-1, true);
    }
}

bool EventLoop::process_events()
{
    if (!on_loop_thread())
        return false;
    return dispatch_turn();
}

bool EventLoop::run_until(const std::function<bool()> &pred, int64_t timeout_ms, int64_t poll_ms)
{
    if (!on_loop_thread()) {
        /* Another thread cannot dispatch the loop: poll. */
        const Clock::time_point until = Clock::now() + std::chrono::milliseconds(timeout_ms);
        for (;;) {
            if (pred())
                return true;
            if (Clock::now() >= until)
                return false;
            std::this_thread::sleep_for(std::chrono::milliseconds(std::max<int64_t>(poll_ms, 1)));
        }
    }
    const Clock::time_point deadline = Clock::now() + std::chrono::milliseconds(timeout_ms);
    for (;;) {
        if (pred())
            return true;
        const Clock::time_point now = Clock::now();
        if (now >= deadline)
            return false;
        dispatch_turn();
        if (pred())
            return true;
        const int64_t left =
            std::chrono::duration_cast<std::chrono::milliseconds>(deadline - Clock::now()).count();
        if (left <= 0)
            return false;
        wait_for_work(std::min<int64_t>(std::max<int64_t>(poll_ms, 1), left), false);
    }
}

void pump_events(int64_t ms)
{
    EventLoop *loop = EventLoop::instance();
    if (loop && loop->on_loop_thread())
        loop->run_until([]() { return false; }, ms, ms);
    else
        std::this_thread::sleep_for(std::chrono::milliseconds(ms));
}

} // namespace util
} // namespace pv
