/*
 * This file is part of the PXTOOL project.
 * PXTOOL is based on PulseView.
 *
 * Copyright (C) 2012 Joel Holdsworth <joel@airwebreathe.org.uk>
 * Copyright (C) 2013 DreamSourceLab <support@dreamsourcelab.com>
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

#include "logicsignal.h"

#include <algorithm>
#include <assert.h>

#include "../data/logicsnapshot.h"
#include "../dsvdef.h"

using namespace std;

namespace pv {
namespace model {

LogicSignal::LogicSignal(SigSession *session, data::LogicSnapshot *data, sr_channel *probe)
    : Signal(session, probe), _data(data), _trig(NONTRIG)
{
    _colour = PROBE_COLORS[probe->index % countof(PROBE_COLORS)];
}

LogicSignal::LogicSignal(LogicSignal *s, data::LogicSnapshot *data, sr_channel *probe)
    : Signal(*s, probe), _data(data), _trig(s->get_trig())
{
    _colour = PROBE_COLORS[probe->index % countof(PROBE_COLORS)];
}

LogicSignal::~LogicSignal()
{
}

void LogicSignal::set_data(data::LogicSnapshot *data)
{
    assert(data);
    _data = data;
}

void LogicSignal::set_trig(int trig)
{
    if (trig > NONTRIG && trig <= EDGTRIG)
        _trig = (LogicSetRegions)trig;
    else
        _trig = NONTRIG;
}

bool LogicSignal::commit_trig()
{
    if (_trig == NONTRIG) {
        ds_trigger_probe_set(_index_list.front(), 'X', 'X');
        return false;
    }

    ds_trigger_set_en(true);
    if (_trig == POSTRIG)
        ds_trigger_probe_set(_index_list.front(), 'R', 'X');
    else if (_trig == HIGTRIG)
        ds_trigger_probe_set(_index_list.front(), '1', 'X');
    else if (_trig == NEGTRIG)
        ds_trigger_probe_set(_index_list.front(), 'F', 'X');
    else if (_trig == LOWTRIG)
        ds_trigger_probe_set(_index_list.front(), '0', 'X');
    else if (_trig == EDGTRIG)
        ds_trigger_probe_set(_index_list.front(), 'C', 'X');
    return true;
}

bool LogicSignal::edges(uint64_t end, uint64_t start, uint64_t &rising, uint64_t &falling)
{
    if (_data->empty() || !_data->has_data(_probe->index))
        return false;

    uint64_t index = min(start, end);
    const uint64_t sample_count = _data->get_ring_sample_count();
    end = max(start, end);
    start = index;
    if (end > (sample_count - 1))
        return false;

    const int ch_index = get_index();
    bool sample = _data->get_sample(start, ch_index);

    rising = 0;
    falling = 0;
    do {
        if (_data->get_nxt_edge(index, sample, sample_count, 1, ch_index)) {
            if (index > end)
                break;
            rising += !sample;
            falling += sample;
            sample = !sample;
        } else {
            break;
        }
    } while (index <= end);

    return true;
}

} // namespace model
} // namespace pv
