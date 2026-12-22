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
#ifndef PXCORE_UTIL_SIGNAL_H
#define PXCORE_UTIL_SIGNAL_H

#include <atomic>
#include <functional>
#include <memory>
#include <mutex>
#include <tuple>
#include <utility>
#include <vector>

#include "eventloop.h"

namespace pv {
namespace util {

enum class ConnectionType {
    Direct, /* the slot runs in the emitting thread, inside fire() */
    Queued  /* the slot runs on the EventLoop (the core thread) later */
};

namespace detail {
struct ConnectionState {
    std::atomic<bool> active{true};
};
struct SignalBase {
    virtual ~SignalBase() = default;
    virtual void remove(const ConnectionState *state) = 0;
};
} // namespace detail

/* A handle to one connect(); copyable, and valid after the signal is gone. */
class Connection
{
public:
    Connection() = default;
    bool connected() const { return _state && _state->active.load(); }
    void disconnect()
    {
        if (!_state)
            return;
        _state->active = false;
        if (std::shared_ptr<detail::SignalBase> sig = _signal.lock())
            sig->remove(_state.get());
    }

private:
    template <typename... A>
    friend class Signal;
    std::shared_ptr<detail::ConnectionState> _state;
    std::weak_ptr<detail::SignalBase> _signal;
};

/*
 * A signal with any number of slots, emitted from any thread.
 *
 * A Direct slot runs inside fire() (not named emit: Qt defines it as a macro), in the emitting thread. A Queued slot is posted to
 * EventLoop::instance() with a copy of the arguments, and is dropped when
 *   - the connection was disconnected before the loop ran it,
 *   - the guard passed to connect() has expired (the guard stands for the Qt context object:
 *     the receiver keeps a shared_ptr<void> alive for as long as it exists),
 *   - or there is no EventLoop.
 * While a queued slot runs, the guard is held, so the receiver is not destroyed under it.
 */
template <typename... Args>
class Signal
{
public:
    typedef std::function<void(Args...)> Slot;

    Signal() : _impl(std::make_shared<Impl>()) {}
    Signal(const Signal &) = delete;
    Signal &operator=(const Signal &) = delete;

    Connection connect(Slot slot, ConnectionType type = ConnectionType::Direct,
                       std::weak_ptr<void> guard = std::weak_ptr<void>())
    {
        const std::weak_ptr<void> none;
        Entry e;
        e.state = std::make_shared<detail::ConnectionState>();
        e.slot = std::make_shared<Slot>(std::move(slot));
        e.type = type;
        e.has_guard = guard.owner_before(none) || none.owner_before(guard);
        e.guard = std::move(guard);
        Connection c;
        c._state = e.state;
        c._signal = _impl;
        {
            std::lock_guard<std::mutex> lock(_impl->mutex);
            _impl->entries.push_back(std::move(e));
        }
        return c;
    }

    void disconnect(Connection &c) { c.disconnect(); }

    void disconnect_all()
    {
        std::vector<Entry> removed;
        {
            std::lock_guard<std::mutex> lock(_impl->mutex);
            removed.swap(_impl->entries);
        }
        for (Entry &e : removed)
            e.state->active = false;
    }

    size_t slot_count() const
    {
        std::lock_guard<std::mutex> lock(_impl->mutex);
        return _impl->entries.size();
    }

    void fire(Args... args)
    {
        std::vector<Entry> entries;
        {
            std::lock_guard<std::mutex> lock(_impl->mutex);
            entries = _impl->entries;
        }
        for (Entry &e : entries) {
            if (!e.state->active.load())
                continue;
            if (e.type == ConnectionType::Direct) {
                (*e.slot)(args...);
                continue;
            }
            EventLoop *loop = EventLoop::instance();
            if (!loop)
                continue;
            std::tuple<std::decay_t<Args>...> copy{args...};
            loop->post([e, copy]() mutable {
                std::shared_ptr<void> keep;
                if (e.has_guard) {
                    keep = e.guard.lock();
                    if (!keep)
                        return;
                }
                if (!e.state->active.load())
                    return;
                std::apply(*e.slot, std::move(copy));
            });
        }
    }

    void operator()(Args... args) { fire(args...); }

private:
    struct Entry {
        std::shared_ptr<detail::ConnectionState> state;
        std::shared_ptr<Slot> slot;
        ConnectionType type = ConnectionType::Direct;
        bool has_guard = false;
        std::weak_ptr<void> guard;
    };
    struct Impl : detail::SignalBase {
        mutable std::mutex mutex;
        std::vector<Entry> entries;
        void remove(const detail::ConnectionState *state) override
        {
            std::lock_guard<std::mutex> lock(mutex);
            for (size_t i = 0; i < entries.size(); i++) {
                if (entries[i].state.get() == state) {
                    entries.erase(entries.begin() + i);
                    return;
                }
            }
        }
    };
    std::shared_ptr<Impl> _impl;
};

} // namespace util
} // namespace pv

#endif
