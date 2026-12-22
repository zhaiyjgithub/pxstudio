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

#include <string>
#include "../util/strutil.h"
#include <cstdint>
#include "analogsignal.h"

#include <algorithm>
#include <assert.h>
#include <cmath>

#include "../data/analogsnapshot.h"
#include "../dsvdef.h"
#include "../log.h"
#include "../sigsession.h"

using namespace std;

namespace pv {
namespace model {

namespace {
const Rgba SignalColours[4] = {
    rgba(238, 178, 17),  // dsYellow
    rgba(0, 153, 37),    // dsGreen
    rgba(213, 15, 37),   // dsRed
    rgba(17, 133, 209),  // dsBlue
};
}

AnalogSignal::AnalogSignal(SigSession *s, data::AnalogSnapshot *data, sr_channel *probe)
    : Signal(s, probe), _data(data), _zero_offset(0), _auto_range(true), _volts_per_div(1.0)
{
    _colour = SignalColours[probe->index % countof(SignalColours)];

    uint32_t ui32;

    bool ret = session->get_device()->get_config_byte(SR_CONF_UNIT_BITS, _bits);
    if (!ret) {
        _bits = DefaultBits;
        dsv_warn("Warning: config_get SR_CONF_UNIT_BITS failed, set to %d(default).", DefaultBits);
    }

    ret = session->get_device()->get_config_uint32(SR_CONF_REF_MIN, ui32);
    _ref_min = ret ? (double)ui32 : 1;

    ret = session->get_device()->get_config_uint32(SR_CONF_REF_MAX, ui32);
    _ref_max = ret ? (double)ui32 : ((1 << _bits) - 1);

    if (!session->get_device()->get_config_uint16(SR_CONF_PROBE_OFFSET, _zero_offset, _probe, NULL))
        dsv_err("ERROR: config_get SR_CONF_PROBE_OFFSET failed.");
}

AnalogSignal::AnalogSignal(AnalogSignal *s, data::AnalogSnapshot *data, sr_channel *probe)
    : Signal(*s, probe), _data(data), _auto_range(s->auto_range()),
      _volts_per_div(s->volts_per_div())
{
    _bits = s->get_bits();
    _ref_min = s->get_ref_min();
    _ref_max = s->get_ref_max();
    _zero_offset = s->get_zero_offset();
}

AnalogSignal::~AnalogSignal()
{
}

void AnalogSignal::set_data(data::AnalogSnapshot *data)
{
    assert(data);
    _data = data;
}

void AnalogSignal::set_volts_per_div(double value)
{
    if (value > 0.0 && std::isfinite(value)) {
        _volts_per_div = value;
        _auto_range = false;
    }
}

bool AnalogSignal::display_range(double &display_min, double &display_max)
{
    if (!_data || !_data->is_float())
        return false;

    const int order = _data->get_ch_order(get_index());
    if (order < 0)
        return false;

    if (_auto_range) {
        display_min = _data->channel_min(order);
        display_max = _data->channel_max(order);
        if (!std::isfinite(display_min) || !std::isfinite(display_max) ||
            display_min == display_max) {
            const double center = std::isfinite(display_min) ? display_min : 0.0;
            display_min = center - 0.5;
            display_max = center + 0.5;
        }
        const double padding = (display_max - display_min) * 0.05;
        display_min -= padding;
        display_max += padding;
    } else {
        const double span = NumSpanY * _volts_per_div;
        display_min = -span;
        display_max = span;
    }
    return true;
}

int AnalogSignal::get_hw_offset()
{
    int hw_offset = 0;
    session->get_device()->get_config_uint16(SR_CONF_PROBE_HW_OFFSET, hw_offset, _probe, NULL);
    return hw_offset;
}

int AnalogSignal::commit_settings()
{
    int ret;

    ret = session->get_device()->set_config_bool(SR_CONF_PROBE_EN, enabled(), _probe);
    ret = session->get_device()->set_config_uint64(SR_CONF_PROBE_VDIV, _probe->vdiv, _probe, NULL);
    ret = session->get_device()->set_config_byte(SR_CONF_PROBE_COUPLING, _probe->coupling, _probe, NULL);
    ret = session->get_device()->set_config_uint16(SR_CONF_PROBE_OFFSET, _probe->offset, _probe, NULL);
    session->get_device()->set_config_byte(SR_CONF_TRIGGER_VALUE, _probe->trig_value, _probe, NULL);

    return ret;
}

uint64_t AnalogSignal::get_vdiv()
{
    uint64_t vdiv = 0;
    session->get_device()->get_config_uint64(SR_CONF_PROBE_VDIV, vdiv, _probe, NULL);
    return vdiv;
}

uint8_t AnalogSignal::get_acCoupling()
{
    int coupling = 0;
    session->get_device()->get_config_byte(SR_CONF_PROBE_COUPLING, coupling, _probe, NULL);
    return coupling;
}

bool AnalogSignal::get_mapDefault()
{
    bool isDefault = true;
    session->get_device()->get_config_bool(SR_CONF_PROBE_MAP_DEFAULT, isDefault, _probe, NULL);
    return isDefault;
}

std::string AnalogSignal::get_mapUnit()
{
    std::string unit;
    session->get_device()->get_config_string(SR_CONF_PROBE_MAP_UNIT, unit, _probe, NULL);
    return unit;
}

double AnalogSignal::get_mapMin()
{
    double min = -1;
    session->get_device()->get_config_double(SR_CONF_PROBE_MAP_MIN, min, _probe, NULL);
    return min;
}

double AnalogSignal::get_mapMax()
{
    double max = 1;
    session->get_device()->get_config_double(SR_CONF_PROBE_MAP_MAX, max, _probe, NULL);
    return max;
}

uint64_t AnalogSignal::get_factor()
{
    uint64_t factor;
    if (session->get_device()->get_config_uint64(SR_CONF_PROBE_FACTOR, factor, _probe, NULL))
        return factor;
    dsv_err("ERROR: config_get SR_CONF_PROBE_FACTOR failed.");
    return 1;
}

int AnalogSignal::ratio2value(double ratio)
{
    return ratio * (_ref_max - _ref_min) + _ref_min;
}

double AnalogSignal::value2ratio(int value)
{
    return max(0.0, (value - _ref_min) / (_ref_max - _ref_min));
}

void AnalogSignal::set_zero_ratio(double ratio)
{
    if (session->is_running_status())
        return;

    _zero_offset = ratio2value(ratio);
    session->get_device()->set_config_uint16(SR_CONF_PROBE_OFFSET, _zero_offset, _probe, NULL);
}

void AnalogSignal::set_zero_offset(int value)
{
    _zero_offset = value;
    session->get_device()->set_config_uint16(SR_CONF_PROBE_OFFSET, _zero_offset, _probe, NULL);
}

double AnalogSignal::get_zero_ratio()
{
    return value2ratio(_zero_offset);
}

std::string AnalogSignal::get_voltage(double ratio, int p)
{
    const double mapRange = (get_mapMax() - get_mapMin()) * 1000;
    const std::string mapUnit = get_mapUnit();
    const double v = ratio * mapRange;

    return abs(v) >= 1000 ? pv::util::number(v / 1000.0, 'f', p) + mapUnit
                          : pv::util::number(v, 'f', p) + "m" + mapUnit;
}

} // namespace model
} // namespace pv
