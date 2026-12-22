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
#ifndef PXCORE_UTIL_EVENTLOOP_H
#define PXCORE_UTIL_EVENTLOOP_H

#include <chrono>
#include <condition_variable>
#include <cstdint>
#include <deque>
#include <exception>
#include <functional>
#include <future>
#include <map>
#include <memory>
#include <mutex>
#include <thread>
#include <type_traits>
#include <unordered_map>
#include <utility>

namespace pv {
namespace util {

typedef uint64_t TimerId;

/*
 * The core thread's dispatcher (what QCoreApplication was): a FIFO of tasks and
 * a set of timers, run by the thread that owns the loop.
 *
 * The loop is owned by the thread that constructed it. run() blocks that thread
 * until quit(); process_events() and run_until() dispatch from inside a running
 * task (nested loops). One turn runs the tasks queued when it began, in order,
 * then the timers that are due, ordered by (due time, creation sequence); so a
 * timer of 0 ms runs after the tasks posted before it. Every task and timer
 * callback goes through the dispatch hook when one is set.
 *
 * post(), post_after(), post_every(), cancel(), invoke() and quit() may be
 * called from any thread.
 */
class EventLoop
{
public:
    typedef std::function<void()> Task;
    typedef std::function<void(const Task &)> DispatchHook;

    EventLoop();
    ~EventLoop();
    EventLoop(const EventLoop &) = delete;
    EventLoop &operator=(const EventLoop &) = delete;

    /* The loop signals and queued connections post to; set by the owner. */
    static EventLoop *instance();
    static void set_instance(EventLoop *loop);

    bool on_loop_thread() const;

    /* Runs the loop until quit(); on the owner thread only. Returns at once
     * (without dispatching) when called from another thread. */
    void run();
    void quit();

    /* FIFO, any thread. */
    void post(Task fn);
    /* A single shot / a repeating timer; the first run is `ms` from now. */
    TimerId post_after(int64_t ms, Task fn);
    TimerId post_every(int64_t ms, Task fn);
    /* False when the timer already ran (single shot) or does not exist. Safe from inside the
     * timer's own callback. */
    bool cancel(TimerId id);

    /* Runs fn at once on the loop thread, else posts it. */
    void invoke(Task fn);

    /* Runs fn on the loop thread and returns its result (or rethrows its exception). Direct
     * when called on the loop thread. Blocks until the loop has run it. */
    template <typename F>
    auto invoke_and_wait(F &&fn) -> typename std::invoke_result<F>::type
    {
        typedef typename std::invoke_result<F>::type R;
        if (on_loop_thread())
            return fn();
        std::packaged_task<R()> task(std::forward<F>(fn));
        std::future<R> result = task.get_future();
        post([&task]() { task(); });
        return result.get();
    }

    /* Dispatches what is ready now without waiting; true when something ran.
     * Re-entrant: a nested call runs the work that is still pending. */
    bool process_events();

    /* A nested wait on the loop thread: keeps dispatching until pred() is true or timeout_ms
     * has passed; pred is checked at least every poll_ms. Returns pred()'s last value. */
    bool run_until(const std::function<bool()> &pred, int64_t timeout_ms, int64_t poll_ms = 10);

    /* Every task and timer callback runs as hook(callback); the hook must call it. */
    void set_dispatch_hook(DispatchHook hook);

private:
    typedef std::chrono::steady_clock Clock;
    struct TimerKey {
        Clock::time_point due;
        uint64_t seq;
        bool operator<(const TimerKey &o) const
        {
            return due != o.due ? due < o.due : seq < o.seq;
        }
    };
    struct Timer {
        TimerId id;
        int64_t interval_ms; /* > 0 repeats */
        std::shared_ptr<Task> fn;
    };

    bool dispatch_turn();
    void dispatch(const Task &fn);
    void wait_for_work(int64_t max_ms, bool stop_on_quit);
    bool has_ready_work_locked() const;

    const std::thread::id _owner;
    mutable std::mutex _mutex;
    std::condition_variable _cv;
    std::deque<Task> _tasks;
    std::map<TimerKey, Timer> _timers;
    std::unordered_map<TimerId, TimerKey> _timer_index;
    uint64_t _next_seq;
    bool _quit;
    DispatchHook _hook;
};

/* Helpers for code that may run before the loop exists or off the loop thread. */

/* Dispatches what is ready now (QCoreApplication::processEvents); no-op without a loop. */
inline void process_events()
{
    if (EventLoop *loop = EventLoop::instance())
        loop->process_events();
}

/* Runs f on the loop thread and returns its result; directly when there is no loop. */
template <typename F>
auto invoke_on_core(F &&f) -> typename std::invoke_result<F>::type
{
    if (EventLoop *loop = EventLoop::instance())
        return loop->invoke_and_wait(std::forward<F>(f));
    return f();
}

/* Runs fn on the next turn of the loop, after the tasks already queued (QTimer::singleShot(0)). */
inline void defer(EventLoop::Task fn)
{
    if (EventLoop *loop = EventLoop::instance())
        loop->post_after(0, std::move(fn));
}

/* Waits ms milliseconds, dispatching the loop's work meanwhile (a nested loop with a timer);
 * sleeps when called off the loop thread or without a loop. */
void pump_events(int64_t ms);

} // namespace util
} // namespace pv

#endif
