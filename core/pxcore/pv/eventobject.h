/*
 * This file is part of the PXTOOL project.
 * PXTOOL is based on PulseView.
 * 
 * Copyright (C) 2021 DreamSourceLab <support@dreamsourcelab.com>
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

#ifndef _EVENT_OBJECT_H
#define _EVENT_OBJECT_H

#include <string>
#include <cstdint>
#include "util/signal.h"

class EventObject
{
public:
    EventObject();

public:
    pv::util::Signal<std::string> show_error;
    pv::util::Signal<int> capture_state_changed;
    pv::util::Signal<> data_updated;
    pv::util::Signal<> session_error;
    pv::util::Signal<> signals_changed;
    pv::util::Signal<uint64_t> receive_trigger;
    pv::util::Signal<> frame_ended;
    pv::util::Signal<> frame_began;
    pv::util::Signal<> decode_done;
    pv::util::Signal<uint64_t> receive_data_len;
    pv::util::Signal<> cur_snap_samplerate_changed;
    pv::util::Signal<int> trigger_message;
};

class DeviceEventObject
{
public:
    DeviceEventObject();

public:
    pv::util::Signal<> device_updated;
};

#endif