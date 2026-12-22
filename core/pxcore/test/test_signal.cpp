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

#include <memory>
#include <string>
#include <thread>
#include <vector>

#include "../pv/util/eventloop.h"
#include "../pv/util/signal.h"

using namespace pv::util;

namespace {
struct Fixture {
    EventLoop loop;
    Fixture() { EventLoop::set_instance(&loop); }
    ~Fixture() { EventLoop::set_instance(nullptr); }
};
} // namespace

BOOST_AUTO_TEST_SUITE(SignalSuite)

BOOST_FIXTURE_TEST_CASE(direct_slots_run_in_emit_in_connection_order, Fixture)
{
    Signal<int, std::string> sig;
    std::vector<std::string> got;
    sig.connect([&](int a, std::string b) { got.push_back("a" + std::to_string(a) + b); });
    sig.connect([&](int a, std::string b) { got.push_back("b" + std::to_string(a) + b); });
    sig.emit(1, "x");
    sig(2, "y");
    BOOST_CHECK((got == std::vector<std::string>{"a1x", "b1x", "a2y", "b2y"}));
}

BOOST_FIXTURE_TEST_CASE(queued_slot_runs_on_the_loop_with_copied_arguments, Fixture)
{
    Signal<std::string> sig;
    std::string got;
    std::thread::id where;
    sig.connect([&](std::string s) { got = s; where = std::this_thread::get_id(); },
                ConnectionType::Queued);
    std::string text = "hello";
    std::thread t([&]() { sig.emit(text); });
    t.join();
    text = "changed";
    BOOST_CHECK(got.empty());
    loop.process_events();
    BOOST_CHECK_EQUAL(got, "hello");
    BOOST_CHECK(where == std::this_thread::get_id());
}

BOOST_FIXTURE_TEST_CASE(queued_slot_dropped_after_guard_expires, Fixture)
{
    Signal<> sig;
    int calls = 0;
    auto alive = std::make_shared<int>(0);
    sig.connect([&]() { calls++; }, ConnectionType::Queued, alive);
    sig.emit();
    alive.reset(); /* the receiver is gone before the loop runs the event */
    loop.process_events();
    BOOST_CHECK_EQUAL(calls, 0);
}

BOOST_FIXTURE_TEST_CASE(queued_slot_runs_while_guard_lives, Fixture)
{
    Signal<> sig;
    int calls = 0;
    auto alive = std::make_shared<int>(0);
    sig.connect([&]() { calls++; }, ConnectionType::Queued, alive);
    sig.emit();
    loop.process_events();
    BOOST_CHECK_EQUAL(calls, 1);
}

BOOST_FIXTURE_TEST_CASE(queued_slot_dropped_after_disconnect, Fixture)
{
    Signal<> sig;
    int calls = 0;
    Connection c = sig.connect([&]() { calls++; }, ConnectionType::Queued);
    sig.emit();
    sig.disconnect(c); /* the event is already queued */
    loop.process_events();
    BOOST_CHECK_EQUAL(calls, 0);
    BOOST_CHECK(!c.connected());
    BOOST_CHECK_EQUAL(sig.slot_count(), 0u);
}

BOOST_FIXTURE_TEST_CASE(disconnect_leaves_the_other_slots, Fixture)
{
    Signal<> sig;
    int a = 0, b = 0;
    Connection ca = sig.connect([&]() { a++; });
    sig.connect([&]() { b++; });
    sig.emit();
    ca.disconnect();
    sig.emit();
    BOOST_CHECK_EQUAL(a, 1);
    BOOST_CHECK_EQUAL(b, 2);
}

BOOST_FIXTURE_TEST_CASE(slot_may_disconnect_itself_and_connection_outlives_the_signal, Fixture)
{
    Connection c;
    {
        Signal<> sig;
        int calls = 0;
        c = sig.connect([&]() { calls++; c.disconnect(); });
        sig.emit();
        sig.emit();
        BOOST_CHECK_EQUAL(calls, 1);
    }
    c.disconnect(); /* the signal is gone: no effect, no crash */
    BOOST_CHECK(!c.connected());
}

BOOST_FIXTURE_TEST_CASE(queued_without_a_loop_is_dropped, Fixture)
{
    EventLoop::set_instance(nullptr);
    Signal<> sig;
    int calls = 0;
    sig.connect([&]() { calls++; }, ConnectionType::Queued);
    sig.emit();
    BOOST_CHECK_EQUAL(calls, 0);
}

BOOST_AUTO_TEST_SUITE_END()
