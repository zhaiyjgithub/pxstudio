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
#include <boost/test/unit_test.hpp>

#include <algorithm>
#include <atomic>
#include <chrono>
#include <stdexcept>
#include <string>
#include <thread>
#include <vector>

#include "../pv/util/eventloop.h"

using namespace pv::util;

namespace {
struct Fixture {
    EventLoop loop;
    std::vector<int> order;
};
} // namespace

BOOST_AUTO_TEST_SUITE(EventLoopSuite)

BOOST_FIXTURE_TEST_CASE(tasks_run_in_fifo_order, Fixture)
{
    for (int i = 0; i < 5; i++)
        loop.post([this, i]() { order.push_back(i); });
    BOOST_CHECK(loop.process_events());
    BOOST_CHECK((order == std::vector<int>{0, 1, 2, 3, 4}));
    BOOST_CHECK(!loop.process_events());
}

BOOST_FIXTURE_TEST_CASE(timers_run_by_due_time_then_sequence, Fixture)
{
    loop.post_after(20, [this]() { order.push_back(3); });
    loop.post_after(0, [this]() { order.push_back(1); });
    loop.post_after(0, [this]() { order.push_back(2); });
    BOOST_CHECK(loop.run_until([this]() { return order.size() == 3; }, 1000));
    BOOST_CHECK((order == std::vector<int>{1, 2, 3}));
}

BOOST_FIXTURE_TEST_CASE(timer_zero_runs_after_queued_tasks, Fixture)
{
    loop.post_after(0, [this]() { order.push_back(10); });
    loop.post([this]() { order.push_back(1); });
    loop.post([this]() { order.push_back(2); });
    loop.process_events();
    BOOST_CHECK((order == std::vector<int>{1, 2, 10}));
}

BOOST_FIXTURE_TEST_CASE(timer_not_due_does_not_run, Fixture)
{
    loop.post_after(10000, [this]() { order.push_back(1); });
    BOOST_CHECK(!loop.process_events());
    BOOST_CHECK(order.empty());
}

BOOST_FIXTURE_TEST_CASE(cancel_prevents_run, Fixture)
{
    TimerId id = loop.post_after(0, [this]() { order.push_back(1); });
    BOOST_CHECK(loop.cancel(id));
    BOOST_CHECK(!loop.cancel(id));
    loop.process_events();
    BOOST_CHECK(order.empty());
    TimerId done = loop.post_after(0, []() {});
    loop.process_events();
    BOOST_CHECK(!loop.cancel(done));
}

BOOST_FIXTURE_TEST_CASE(repeating_timer_repeats_until_cancelled, Fixture)
{
    int count = 0;
    TimerId id = 0;
    id = loop.post_every(5, [&]() {
        if (++count == 3)
            loop.cancel(id);
    });
    BOOST_CHECK(loop.run_until([&]() { return count >= 3; }, 2000));
    loop.run_until([]() { return false; }, 40);
    BOOST_CHECK_EQUAL(count, 3);
}

BOOST_FIXTURE_TEST_CASE(post_from_other_thread_wakes_run, Fixture)
{
    std::thread t([this]() {
        std::this_thread::sleep_for(std::chrono::milliseconds(30));
        loop.post([this]() {
            order.push_back(7);
            loop.quit();
        });
    });
    loop.run();
    t.join();
    BOOST_CHECK((order == std::vector<int>{7}));
}

BOOST_FIXTURE_TEST_CASE(timer_wakes_run, Fixture)
{
    loop.post_after(20, [this]() {
        order.push_back(1);
        loop.quit();
    });
    loop.run();
    BOOST_CHECK((order == std::vector<int>{1}));
}

BOOST_FIXTURE_TEST_CASE(invoke_is_direct_on_loop_thread_and_queued_elsewhere, Fixture)
{
    loop.invoke([this]() { order.push_back(1); });
    BOOST_CHECK_EQUAL(order.size(), 1u);
    std::thread t([this]() { loop.invoke([this]() { order.push_back(2); }); });
    t.join();
    BOOST_CHECK_EQUAL(order.size(), 1u);
    loop.process_events();
    BOOST_CHECK((order == std::vector<int>{1, 2}));
}

BOOST_FIXTURE_TEST_CASE(invoke_and_wait_returns_result_and_rethrows, Fixture)
{
    BOOST_CHECK_EQUAL(loop.invoke_and_wait([]() { return 5; }), 5);
    std::atomic<bool> stop{false};
    int got = 0;
    bool thrown = false;
    std::thread::id ran_on;
    std::thread t([&]() {
        got = loop.invoke_and_wait([&]() {
            ran_on = std::this_thread::get_id();
            return 42;
        });
        try {
            loop.invoke_and_wait([]() -> int { throw std::runtime_error("boom"); });
        } catch (const std::runtime_error &e) {
            thrown = std::string(e.what()) == "boom";
        }
        stop = true;
    });
    loop.run_until([&]() { return stop.load(); }, 5000);
    t.join();
    BOOST_CHECK_EQUAL(got, 42);
    BOOST_CHECK(thrown);
    BOOST_CHECK(ran_on == std::this_thread::get_id());
}

BOOST_FIXTURE_TEST_CASE(process_events_is_reentrant, Fixture)
{
    loop.post([this]() {
        order.push_back(1);
        loop.post([this]() { order.push_back(3); });
        loop.process_events(); /* runs the task posted above, not this one again */
        order.push_back(2);
    });
    loop.process_events();
    BOOST_CHECK((order == std::vector<int>{1, 3, 2}));
}

BOOST_FIXTURE_TEST_CASE(run_until_times_out_and_succeeds_early, Fixture)
{
    auto t0 = std::chrono::steady_clock::now();
    BOOST_CHECK(!loop.run_until([]() { return false; }, 60, 10));
    auto ms = std::chrono::duration_cast<std::chrono::milliseconds>(
                  std::chrono::steady_clock::now() - t0).count();
    BOOST_CHECK_GE(ms, 55);
    BOOST_CHECK_LT(ms, 1000);

    bool flag = false;
    loop.post_after(10, [&]() { flag = true; });
    t0 = std::chrono::steady_clock::now();
    BOOST_CHECK(loop.run_until([&]() { return flag; }, 5000, 1000));
    ms = std::chrono::duration_cast<std::chrono::milliseconds>(
             std::chrono::steady_clock::now() - t0).count();
    BOOST_CHECK_LT(ms, 1000);
}

BOOST_FIXTURE_TEST_CASE(run_until_off_the_loop_thread_polls, Fixture)
{
    std::atomic<bool> flag{false};
    bool ok = false, timed_out = false;
    std::thread t([&]() {
        ok = loop.run_until([&]() { return flag.load(); }, 2000, 5);
        timed_out = !loop.run_until([]() { return false; }, 30, 5);
    });
    std::this_thread::sleep_for(std::chrono::milliseconds(20));
    flag = true;
    t.join();
    BOOST_CHECK(ok);
    BOOST_CHECK(timed_out);
}

BOOST_FIXTURE_TEST_CASE(run_until_dispatches_inside_a_task, Fixture)
{
    bool inner = false;
    loop.post([&]() {
        loop.post([&]() { inner = true; });
        BOOST_CHECK(loop.run_until([&]() { return inner; }, 1000));
        order.push_back(1);
    });
    loop.process_events();
    BOOST_CHECK(inner);
    BOOST_CHECK_EQUAL(order.size(), 1u);
}

BOOST_FIXTURE_TEST_CASE(dispatch_hook_wraps_every_callback_and_nests, Fixture)
{
    int depth = 0, max_depth = 0, calls = 0;
    loop.set_dispatch_hook([&](const EventLoop::Task &fn) {
        calls++;
        max_depth = std::max(max_depth, ++depth);
        fn();
        --depth;
    });
    loop.post([&]() {
        BOOST_CHECK_EQUAL(depth, 1);
        loop.post([&]() { BOOST_CHECK_EQUAL(depth, 2); });
        loop.process_events();
        BOOST_CHECK_EQUAL(depth, 1);
    });
    loop.post_after(0, []() {});
    loop.process_events();
    BOOST_CHECK_EQUAL(calls, 3);
    BOOST_CHECK_EQUAL(max_depth, 2);
    BOOST_CHECK_EQUAL(depth, 0);
}

BOOST_FIXTURE_TEST_CASE(instance_is_cleared_with_the_loop, Fixture)
{
    EventLoop::set_instance(&loop);
    BOOST_CHECK(EventLoop::instance() == &loop);
    {
        EventLoop other;
        EventLoop::set_instance(&other);
    }
    BOOST_CHECK(EventLoop::instance() == nullptr);
}

BOOST_AUTO_TEST_SUITE_END()
