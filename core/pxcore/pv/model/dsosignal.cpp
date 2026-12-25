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
#include <vector>
#include <cstdint>
#include "dsosignal.h"

#include <algorithm>
#include <assert.h>
#include <chrono>
#include <math.h>
#include <thread>

#include "../data/dsosnapshot.h"
#include "../dsvdef.h"
#include "../log.h"
#include "../sigsession.h"
#include "mathtrace.h"
#include "viewstate.h"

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

int64_t now_ms()
{
    return std::chrono::duration_cast<std::chrono::milliseconds>(
        std::chrono::steady_clock::now().time_since_epoch()).count();
}

} // namespace

const std::string DsoSignal::vDialUnit[DsoSignal::vDialUnitCount] = {
    "mV",
    "V",
};

DsoSignal::DsoSignal(SigSession *s, data::DsoSnapshot *data, sr_channel *probe)
    : Signal(s, probe), _data(data)
{
    std::vector<uint64_t> vValue;
    std::vector<std::string> vUnit(vDialUnit, vDialUnit + vDialUnitCount);

    _vDial = NULL;
    _scale = 0;
    _stop_scale = 1;
    _en_lock = false;
    _show = true;
    _vDialActive = false;
    _acCoupling = 0;
    _bits = DefaultBits;
    _ref_min = 1;
    _ref_max = 255;
    _trig_value = 0;
    _trig_delta = 0;
    _zero_offset = 0;
    _mValid = false;
    _max = _min = _high = _low = 0;
    _period = 0;
    _level_valid = false;
    _rms = _mean = _rise_time = _fall_time = _high_time = _burst_time = 0;
    _pcount = 0;
    _autoV = false;
    _autoH = false;
    _autoV_over = false;
    _auto_cnt = 0;
    _auto_deadline_ms = 0;

    GVariant *gvar_list = session->get_device()->get_config_list(NULL, SR_CONF_PROBE_VDIV);
    if (gvar_list != NULL) {
        GVariant *gvar_list_vdivs;
        if ((gvar_list_vdivs = g_variant_lookup_value(gvar_list, "vdivs", G_VARIANT_TYPE("at")))) {
            GVariant *gvar;
            GVariantIter iter;
            g_variant_iter_init(&iter, gvar_list_vdivs);
            while (NULL != (gvar = g_variant_iter_next_value(&iter))) {
                vValue.push_back(g_variant_get_uint64(gvar));
                g_variant_unref(gvar);
            }
            g_variant_unref(gvar_list_vdivs);
        }
        g_variant_unref(gvar_list);
    }
    _vDial = new Dial(vValue.size(), vDialValueStep, vValue, vUnit, false);
    _colour = SignalColours[probe->index % countof(SignalColours)];

    load_settings();
    update_scale();
}

DsoSignal::~DsoSignal()
{
    DESTROY_OBJECT(_vDial);
}

void DsoSignal::set_data(data::DsoSnapshot *data)
{
    assert(data);
    _data = data;
}

void DsoSignal::update_scale()
{
    _scale = (_ref_max > _ref_min) ? (float)(1.0 / (_ref_max - _ref_min) * _stop_scale) : 0;
}

void DsoSignal::notify_changed()
{
    session->update_view();
}

void DsoSignal::vdial_changed()
{
    // The math trace derives its own dial from its sources.
    auto math_trace = session->get_math_trace();
    if (math_trace && math_trace->enabled())
        math_trace->update_vDial();
}

void DsoSignal::set_enable(bool enable)
{
    if (session->get_device()->is_hardware_logic() && get_index() == 0)
        return;

    _en_lock = true;
    bool cur_enable;
    if (!session->get_device()->get_config_bool(SR_CONF_PROBE_EN, cur_enable, _probe, NULL)) {
        dsv_err("ERROR: config_get SR_CONF_PROBE_EN failed.");
        _en_lock = false;
        return;
    }
    if (cur_enable == enable) {
        _en_lock = false;
        return;
    }

    bool running = false;
    if (session->is_running_status()) {
        running = true;
        session->stop_capture();
    }
    while (session->is_running_status())
        std::this_thread::sleep_for(std::chrono::milliseconds(10));

    set_vDialActive(false);
    session->get_device()->set_config_bool(SR_CONF_PROBE_EN, enable, _probe, NULL);

    if (running) {
        session->stop_capture();
        session->start_capture(false);
    }

    notify_changed();
    _en_lock = false;
}

void DsoSignal::set_vDialActive(bool active)
{
    if (enabled())
        _vDialActive = active;
}

bool DsoSignal::go_vDialPre(bool manul)
{
    if (_autoV && manul)
        autoV_end();

    if (enabled() && !_vDial->isMin()) {
        if (session->is_running_status())
            session->refresh(RefreshShort);

        const double pre_vdiv = _vDial->get_value();
        _vDial->set_sel(_vDial->get_sel() - 1);

        session->get_device()->set_config_uint64(SR_CONF_PROBE_VDIV, _vDial->get_value(), _probe, NULL);

        if (session->is_stopped_status())
            set_stop_scale(_stop_scale * (pre_vdiv / _vDial->get_value()));

        session->get_device()->set_config_uint16(SR_CONF_PROBE_OFFSET, _zero_offset, _probe, NULL);

        vdial_changed();
        notify_changed();
        return true;
    }

    if (_autoV && !_autoV_over)
        autoV_end();
    return false;
}

bool DsoSignal::go_vDialNext(bool manul)
{
    if (_autoV && manul)
        autoV_end();

    if (enabled() && !_vDial->isMax()) {
        if (session->is_running_status())
            session->refresh(RefreshShort);

        const double pre_vdiv = _vDial->get_value();
        _vDial->set_sel(_vDial->get_sel() + 1);

        session->get_device()->set_config_uint64(SR_CONF_PROBE_VDIV, _vDial->get_value(), _probe, NULL);

        if (session->is_stopped_status())
            set_stop_scale(_stop_scale * (pre_vdiv / _vDial->get_value()));

        session->get_device()->set_config_uint16(SR_CONF_PROBE_OFFSET, _zero_offset, _probe, NULL);

        vdial_changed();
        notify_changed();
        return true;
    }

    if (_autoV && !_autoV_over)
        autoV_end();
    return false;
}

bool DsoSignal::set_vdiv(uint64_t value)
{
    if (!enabled())
        return false;
    if (_vDial->get_value() == value)
        return true;

    // Look the step up first: Dial::set_value keeps the selection when it
    // is not a step, and set_stop_scale needs the old value.
    const double pre_vdiv = _vDial->get_value();
    if (!_vDial->set_value(value))
        return false;

    if (_autoV)
        autoV_end();
    if (session->is_running_status())
        session->refresh(RefreshShort);

    session->get_device()->set_config_uint64(SR_CONF_PROBE_VDIV, _vDial->get_value(), _probe, NULL);
    if (session->is_stopped_status())
        set_stop_scale(_stop_scale * (pre_vdiv / _vDial->get_value()));
    session->get_device()->set_config_uint16(SR_CONF_PROBE_OFFSET, _zero_offset, _probe, NULL);

    vdial_changed();
    notify_changed();
    return true;
}

bool DsoSignal::load_settings()
{
    int v;
    uint32_t ui32;
    bool ret;

    // dso channel bits
    ret = session->get_device()->get_config_byte(SR_CONF_UNIT_BITS, v);
    if (ret) {
        _bits = (uint8_t)v;
    } else {
        _bits = DefaultBits;
        dsv_warn("Warning: config_get SR_CONF_UNIT_BITS failed, set to %d(default).", DefaultBits);
        if (session->get_device()->is_hardware())
            return false;
    }

    ret = session->get_device()->get_config_uint32(SR_CONF_REF_MIN, ui32);
    _ref_min = ret ? (double)ui32 : 1;

    ret = session->get_device()->get_config_uint32(SR_CONF_REF_MAX, ui32);
    _ref_max = ret ? (double)ui32 : ((1 << _bits) - 1);
    update_scale();

    // -- vdiv
    uint64_t vdiv;
    uint64_t vfactor;
    if (!session->get_device()->get_config_uint64(SR_CONF_PROBE_VDIV, vdiv, _probe, NULL)) {
        dsv_err("ERROR: config_get SR_CONF_PROBE_VDIV failed.");
        return false;
    }
    if (!session->get_device()->get_config_uint64(SR_CONF_PROBE_FACTOR, vfactor, _probe, NULL)) {
        dsv_err("ERROR: config_get SR_CONF_PROBE_FACTOR failed.");
        return false;
    }

    if (!_vDial->set_value(vdiv))
        dsv_warn("vdiv %llu is not one of the device's steps.", (unsigned long long)vdiv);
    _vDial->set_factor(vfactor);

    // -- coupling
    if (session->get_device()->get_config_byte(SR_CONF_PROBE_COUPLING, v, _probe, NULL)) {
        _acCoupling = uint8_t(v);
    } else {
        dsv_err("ERROR: config_get SR_CONF_PROBE_COUPLING failed.");
        return false;
    }

    // -- vpos
    if (!session->get_device()->get_config_uint16(SR_CONF_PROBE_OFFSET, _zero_offset, _probe, NULL)) {
        dsv_err("ERROR: config_get SR_CONF_PROBE_OFFSET failed.");
        return false;
    }

    // -- trig_value
    if (session->get_device()->get_config_byte(SR_CONF_TRIGGER_VALUE, _trig_value, _probe, NULL)) {
        _trig_delta = get_trig_vrate() - get_zero_ratio();
    } else {
        dsv_err("ERROR: config_get SR_CONF_TRIGGER_VALUE failed.");
        if (session->get_device()->is_hardware())
            return false;
    }

    return true;
}

int DsoSignal::commit_settings()
{
    int ret;

    ret = session->get_device()->set_config_bool(SR_CONF_PROBE_EN, enabled(), _probe, NULL);
    ret = session->get_device()->set_config_uint64(SR_CONF_PROBE_VDIV, _vDial->get_value(), _probe, NULL);
    ret = session->get_device()->set_config_uint64(SR_CONF_PROBE_FACTOR, _vDial->get_factor(), _probe, NULL);
    ret = session->get_device()->set_config_byte(SR_CONF_PROBE_COUPLING, _acCoupling, _probe, NULL);
    ret = session->get_device()->set_config_uint16(SR_CONF_PROBE_OFFSET, _zero_offset, _probe, NULL);
    session->get_device()->set_config_byte(SR_CONF_TRIGGER_VALUE, _trig_value, _probe, NULL);

    return ret;
}

uint64_t DsoSignal::get_vDialValue()
{
    return _vDial->get_value();
}

uint16_t DsoSignal::get_vDialSel()
{
    return _vDial->get_sel();
}

void DsoSignal::set_acCoupling(uint8_t coupling)
{
    if (enabled()) {
        _acCoupling = coupling;
        session->get_device()->set_config_byte(SR_CONF_PROBE_COUPLING, _acCoupling, _probe, NULL);
    }
}

int DsoSignal::ratio2value(double ratio)
{
    return ratio * (_ref_max - _ref_min) + _ref_min;
}

double DsoSignal::value2ratio(int value)
{
    return max(0.0, (value - _ref_min) / (_ref_max - _ref_min));
}

double DsoSignal::get_trig_vrate()
{
    if (session->get_device()->is_hardware_logic())
        return value2ratio(_trig_value - ratio2value(0.5)) + get_zero_ratio();
    else
        return value2ratio(_trig_value);
}

void DsoSignal::set_trig_ratio(double ratio, bool delta_change)
{
    double delta = ratio;

    if (session->get_device()->is_hardware_logic()) {
        delta = delta - get_zero_ratio();
        delta = min(delta, 0.5);
        delta = max(delta, -0.5);
        _trig_value = ratio2value(delta + 0.5);
    } else {
        if (delta < 0.06f)
            delta = 0.06f;
        if (delta > 0.945f)
            delta = 0.945f;
        _trig_value = ratio2value(delta);
    }

    if (delta_change)
        _trig_delta = get_trig_vrate() - get_zero_ratio();
    session->get_device()->set_config_byte(SR_CONF_TRIGGER_VALUE, _trig_value, _probe, NULL);
}

namespace {
/* The span of trigger values the device accepts: set_trig_ratio keeps a
 * scope's trigger between 6 % and 94.5 % of the screen. */
const double TrigRatioMin = 0.06;
const double TrigRatioMax = 0.945;
}

double DsoSignal::get_trig_level_mv()
{
    const double range = _ref_max - _ref_min;
    if (range <= 0)
        return 0;
    const double per_count = (double)_vDial->get_value() * _vDial->get_factor() * DS_CONF_DSO_VDIVS / range;
    return (get_hw_offset() - _trig_value) * per_count;
}

void DsoSignal::get_trig_level_range_mv(double &min, double &max)
{
    const double range = _ref_max - _ref_min;
    min = max = 0;
    if (range <= 0)
        return;
    const double per_count = (double)_vDial->get_value() * _vDial->get_factor() * DS_CONF_DSO_VDIVS / range;
    const bool wide = session->get_device()->is_hardware_logic();
    const int lo = wide ? (int)_ref_min : (int)ceil(_ref_min + TrigRatioMin * range - 1e-9);
    const int hi = wide ? (int)_ref_max : (int)floor(_ref_min + TrigRatioMax * range + 1e-9);
    const int hw_offset = get_hw_offset();
    // A larger sample value is a lower voltage.
    min = (hw_offset - hi) * per_count;
    max = (hw_offset - lo) * per_count;
}

bool DsoSignal::set_trig_level_mv(double level)
{
    int value;
    if (!trig_level_value(level, value))
        return false;

    _trig_value = value;
    _trig_delta = get_trig_vrate() - get_zero_ratio();
    session->get_device()->set_config_byte(SR_CONF_TRIGGER_VALUE, _trig_value, _probe, NULL);
    return true;
}

bool DsoSignal::trig_level_value(double level, int &value)
{
    const double range = _ref_max - _ref_min;
    if (range <= 0 || !std::isfinite(level))
        return false;
    const double per_count = (double)_vDial->get_value() * _vDial->get_factor() * DS_CONF_DSO_VDIVS / range;
    if (per_count <= 0)
        return false;
    double lo_mv, hi_mv;
    get_trig_level_range_mv(lo_mv, hi_mv);
    // Half a count of slack at the ends: the range itself is made of counts.
    if (level < lo_mv - per_count / 2 || level > hi_mv + per_count / 2)
        return false;

    const bool wide = session->get_device()->is_hardware_logic();
    const int lo = wide ? (int)_ref_min : (int)ceil(_ref_min + TrigRatioMin * range - 1e-9);
    const int hi = wide ? (int)_ref_max : (int)floor(_ref_min + TrigRatioMax * range + 1e-9);
    value = (int)lround(get_hw_offset() - level / per_count);
    value = std::max(lo, std::min(hi, value));
    return true;
}

double DsoSignal::get_zero_ratio()
{
    return value2ratio(_zero_offset);
}

int DsoSignal::get_hw_offset()
{
    int hw_offset = 0;
    session->get_device()->get_config_uint16(SR_CONF_PROBE_HW_OFFSET, hw_offset, _probe, NULL);
    return hw_offset;
}

void DsoSignal::set_zero_ratio(double ratio)
{
    _zero_offset = ratio2value(ratio);
    session->get_device()->set_config_uint16(SR_CONF_PROBE_OFFSET, _zero_offset, _probe, NULL);
}

void DsoSignal::set_zero_offset(int value)
{
    _zero_offset = value;
    session->get_device()->set_config_uint16(SR_CONF_PROBE_OFFSET, _zero_offset, _probe, NULL);
    notify_changed();
}

void DsoSignal::set_factor(uint64_t factor)
{
    if (!enabled())
        return;

    uint64_t prefactor = 0;
    if (!session->get_device()->get_config_uint64(SR_CONF_PROBE_FACTOR, prefactor, _probe, NULL)) {
        dsv_err("ERROR: config_get SR_CONF_PROBE_FACTOR failed.");
        return;
    }

    if (prefactor != factor) {
        session->get_device()->set_config_uint64(SR_CONF_PROBE_FACTOR, factor, _probe, NULL);
        _vDial->set_factor(factor);
        vdial_changed();
        notify_changed();
    }
}

uint64_t DsoSignal::get_factor()
{
    uint64_t factor;
    if (session->get_device()->get_config_uint64(SR_CONF_PROBE_FACTOR, factor, _probe, NULL))
        return factor;
    dsv_err("ERROR: config_get SR_CONF_PROBE_FACTOR failed.");
    return 1;
}

void DsoSignal::update_measure()
{
    if (!enabled() || _data->empty() || !_data->has_data(get_index()))
        return;
    if (!session->dso_status_is_valid())
        return;

    const int index = get_index();
    const uint16_t enabled_channels = _data->get_channel_num();
    const double samplerate = _data->samplerate();
    const int hw_offset = get_hw_offset();

    _mValid = true;
    sr_status status = session->get_dso_status();
    if (!status.measure_valid || samplerate <= 0 || enabled_channels == 0)
        return;

    _min = (index == 0) ? status.ch0_min : status.ch1_min;
    _max = (index == 0) ? status.ch0_max : status.ch1_max;

    _level_valid = (index == 0) ? status.ch0_level_valid : status.ch1_level_valid;
    _low = (index == 0) ? status.ch0_low_level : status.ch1_low_level;
    _high = (index == 0) ? status.ch0_high_level : status.ch1_high_level;

    const uint32_t count = (index == 0) ? status.ch0_cyc_cnt : status.ch1_cyc_cnt;
    const bool plevel = (index == 0) ? status.ch0_plevel : status.ch1_plevel;
    const bool startXORend = (index == 0) ? (status.ch0_cyc_llen == 0) : (status.ch1_cyc_llen == 0);
    uint16_t total_channels = g_slist_length(session->get_device()->get_channels());

    if (total_channels == 1 && _data->is_file())
        total_channels++;

    const double tfactor = (total_channels / enabled_channels) * SR_GHZ(1) * 1.0 / samplerate;

    double samples = (index == 0) ? status.ch0_cyc_tlen : status.ch1_cyc_tlen;
    _period = ((count == 0) ? 0 : samples / count) * tfactor;

    samples = (index == 0) ? status.ch0_cyc_flen : status.ch1_cyc_flen;
    _rise_time = ((count == 0) ? 0 : samples / ((plevel && startXORend) ? count : count + 1)) * tfactor;
    samples = (index == 0) ? status.ch0_cyc_rlen : status.ch1_cyc_rlen;
    _fall_time = ((count == 0) ? 0 : samples / ((!plevel && startXORend) ? count : count + 1)) * tfactor;

    samples = (index == 0) ? (status.ch0_plevel ? status.ch0_cyc_plen - status.ch0_cyc_llen :
                                                  status.ch0_cyc_tlen - status.ch0_cyc_plen + status.ch0_cyc_llen) :
                             (status.ch1_plevel ? status.ch1_cyc_plen - status.ch1_cyc_llen :
                                                  status.ch1_cyc_tlen - status.ch1_cyc_plen + status.ch1_cyc_llen);
    _high_time = ((count == 0) ? 0 : samples / count) * tfactor;

    samples = (index == 0) ? status.ch0_cyc_tlen + status.ch0_cyc_llen : status.ch1_cyc_flen + status.ch1_cyc_llen;
    _burst_time = samples * tfactor;

    _pcount = count + (plevel & !startXORend);
    _rms = (index == 0) ? status.ch0_acc_square : status.ch1_acc_square;
    _rms = sqrt(_rms / _data->get_sample_count());
    _mean = (index == 0) ? status.ch0_acc_mean : status.ch1_acc_mean;
    _mean = hw_offset - _mean / _data->get_sample_count();
}

std::string DsoSignal::get_measure(enum DSO_MEASURE_TYPE type)
{
    const std::string mNone = "--";
    std::string mString;

    if (_data->empty())
        return mNone;
    if (!_mValid)
        return mNone;

    const int hw_offset = get_hw_offset();

    switch (type) {
    case DSO_MS_AMPT:
        mString = _level_valid ? get_voltage(_high - _low, 2) : mNone;
        break;
    case DSO_MS_VHIG:
        mString = _level_valid ? get_voltage(hw_offset - _low, 2) : mNone;
        break;
    case DSO_MS_VLOW:
        mString = _level_valid ? get_voltage(hw_offset - _high, 2) : mNone;
        break;
    case DSO_MS_VP2P:
        mString = get_voltage(_max - _min, 2);
        break;
    case DSO_MS_VMAX:
        mString = get_voltage(hw_offset - _min, 2);
        break;
    case DSO_MS_VMIN:
        mString = get_voltage(hw_offset - _max, 2);
        break;
    case DSO_MS_PERD:
        mString = get_time(_period);
        break;
    case DSO_MS_FREQ:
        if (_period == 0)
            mString = mNone;
        else if (abs(_period) > 1000000)
            mString = pv::util::number(1000000000 / _period, 'f', 2) + "Hz";
        else if (abs(_period) > 1000)
            mString = pv::util::number(1000000 / _period, 'f', 2) + "kHz";
        else
            mString = pv::util::number(1000 / _period, 'f', 2) + "MHz";
        break;
    case DSO_MS_VRMS:
        mString = get_voltage(_rms, 2);
        break;
    case DSO_MS_VMEA:
        mString = get_voltage(_mean, 2);
        break;
    case DSO_MS_NOVR:
        if (_level_valid && (_high - _low != 0))
            mString = pv::util::number((_max - _high) * 100.0 / (_high - _low), 'f', 2) + "%";
        else
            mString = mNone;
        break;
    case DSO_MS_POVR:
        if (_level_valid && (_high - _low != 0))
            mString = pv::util::number((_low - _min) * 100.0 / (_high - _low), 'f', 2) + "%";
        else
            mString = mNone;
        break;
    case DSO_MS_PDUT:
        if (_level_valid && _period != 0)
            mString = pv::util::number(_high_time / _period * 100, 'f', 2) + "%";
        else
            mString = mNone;
        break;
    case DSO_MS_NDUT:
        if (_level_valid && _period != 0)
            mString = pv::util::number(100 - _high_time / _period * 100, 'f', 2) + "%";
        else
            mString = mNone;
        break;
    case DSO_MS_PWDT:
        mString = _level_valid ? get_time(_high_time) : mNone;
        break;
    case DSO_MS_NWDT:
        mString = _level_valid ? get_time(_period - _high_time) : mNone;
        break;
    case DSO_MS_RISE:
        mString = _level_valid ? get_time(_rise_time) : mNone;
        break;
    case DSO_MS_FALL:
        mString = _level_valid ? get_time(_fall_time) : mNone;
        break;
    case DSO_MS_BRST:
        mString = _level_valid ? get_time(_burst_time) : mNone;
        break;
    case DSO_MS_PCNT:
        if (_level_valid)
            mString = (_pcount > 1000000 ? pv::util::number((double)_pcount / 1000000.0, 'f', 6) + "M" :
                       _pcount > 1000 ? pv::util::number((double)_pcount / 1000.0, 'f', 3) + "K" :
                       pv::util::number((double)_pcount, 'f', 0));
        else
            mString = mNone;
        break;
    default:
        mString = "Error";
        break;
    }
    return mString;
}

bool DsoSignal::measure_value(enum DSO_MEASURE_TYPE type, double &out)
{
    if (_data->empty() || !_mValid)
        return false;

    const int hw_offset = get_hw_offset();
    const int index = get_index();
    // A raw-sample delta as volts: what get_voltage(v, p) formats as mV.
    const uint64_t k = _data->get_measure_voltage_factor(index);
    const float data_scale = _data->get_data_scale(index);
    auto volts = [&](double delta) {
        return delta * data_scale * k * _vDial->get_factor() * DS_CONF_DSO_VDIVS / 1000.0;
    };
    auto seconds = [](double ns) { return ns / 1e9; };

    switch (type) {
    case DSO_MS_AMPT:
        if (!_level_valid)
            return false;
        out = volts(_high - _low);
        return true;
    case DSO_MS_VHIG:
        if (!_level_valid)
            return false;
        out = volts(hw_offset - _low);
        return true;
    case DSO_MS_VLOW:
        if (!_level_valid)
            return false;
        out = volts(hw_offset - _high);
        return true;
    case DSO_MS_VP2P:
        out = volts(_max - _min);
        return true;
    case DSO_MS_VMAX:
        out = volts(hw_offset - _min);
        return true;
    case DSO_MS_VMIN:
        out = volts(hw_offset - _max);
        return true;
    case DSO_MS_PERD:
        out = seconds(_period);
        return true;
    case DSO_MS_FREQ:
        if (_period == 0)
            return false;
        out = 1e9 / _period;
        return true;
    case DSO_MS_VRMS:
        out = volts(_rms);
        return true;
    case DSO_MS_VMEA:
        out = volts(_mean);
        return true;
    case DSO_MS_NOVR:
        if (!_level_valid || _high - _low == 0)
            return false;
        out = (_max - _high) * 100.0 / (_high - _low);
        return true;
    case DSO_MS_POVR:
        if (!_level_valid || _high - _low == 0)
            return false;
        out = (_low - _min) * 100.0 / (_high - _low);
        return true;
    case DSO_MS_PDUT:
        if (!_level_valid || _period == 0)
            return false;
        out = _high_time / _period * 100;
        return true;
    case DSO_MS_NDUT:
        if (!_level_valid || _period == 0)
            return false;
        out = 100 - _high_time / _period * 100;
        return true;
    case DSO_MS_PWDT:
        if (!_level_valid)
            return false;
        out = seconds(_high_time);
        return true;
    case DSO_MS_NWDT:
        if (!_level_valid)
            return false;
        out = seconds(_period - _high_time);
        return true;
    case DSO_MS_RISE:
        if (!_level_valid)
            return false;
        out = seconds(_rise_time);
        return true;
    case DSO_MS_FALL:
        if (!_level_valid)
            return false;
        out = seconds(_fall_time);
        return true;
    case DSO_MS_BRST:
        if (!_level_valid)
            return false;
        out = seconds(_burst_time);
        return true;
    case DSO_MS_PCNT:
        if (!_level_valid)
            return false;
        out = (double)_pcount;
        return true;
    default:
        return false;
    }
}

double DsoSignal::trig_hoff(int64_t trig_index)
{
    if (_data->empty() || !_data->has_data(get_index()))
        return 0;
    if (!session->trigd() || get_index() != session->trigd_ch())
        return 0;

    uint8_t slope = DSO_TRIGGER_RISING;
    int v;
    if (session->get_device()->get_config_byte(SR_CONF_TRIGGER_SLOPE, v))
        slope = (uint8_t)v;

    if (trig_index < 0 || trig_index >= (int64_t)_data->get_sample_count())
        return 0;

    const uint8_t *const trig_samples = _data->get_samples(0, 0, get_index());
    for (uint16_t i = 0; i < TrigHRng; i++) {
        const int64_t i0 = trig_index - i - 1;
        const int64_t i1 = trig_index - i;
        if (i0 < 0)
            break;
        const uint8_t t0 = trig_samples[i0];
        const uint8_t t1 = trig_samples[i1];
        if ((slope == DSO_TRIGGER_RISING && t0 >= _trig_value && t1 <= _trig_value) ||
            (slope == DSO_TRIGGER_FALLING && t0 <= _trig_value && t1 >= _trig_value)) {
            const double xoff = (t1 == t0) ? 0 : (_trig_value - t0) * 1.0 / (t1 - t0);
            return i + 1 - xoff;
        }
    }
    return 0;
}

void DsoSignal::prepare_frame()
{
    if (_data->empty() || !_data->has_data(get_index()))
        return;

    update_measure();
    auto_step();

    ViewState *vs = session->view_state();
    if (!session->trigd()) {
        vs->set_trig_hoff(0);
    } else if (get_index() == session->trigd_ch()) {
        const double hoff = trig_hoff(vs->trig_index());
        if (hoff != 0)
            vs->set_trig_hoff(hoff);
    }
}

void DsoSignal::auto_step()
{
    if (!_autoV && !_autoH)
        return;

    if (session->is_stopped_status() || now_ms() > _auto_deadline_ms) {
        auto_end();
        return;
    }

    if (_autoH && _autoV && get_zero_ratio() != 0.5)
        set_zero_ratio(0.5);

    if (!_mValid || session->get_data_auto_lock())
        return;

    ViewState *vs = session->view_state();

    if (_autoH) {
        bool roll = false;
        session->get_device()->get_config_bool(SR_CONF_ROLL, roll);

        const double hori_res = vs->hori_res();
        if (_level_valid && ((!roll && _pcount < 3) || _period > 4 * hori_res))
            vs->zoom(-1);
        else if (_level_valid && _pcount > 6 && _period < 1.5 * hori_res)
            vs->zoom(1);
        else if (_level_valid)
            autoH_end();
    }

    if (_autoV) {
        const bool over_flag = _max == 0xff || _min == 0x0;
        const bool out_flag = _max >= 0xE0 || _min <= 0x20;
        const bool under_flag = _max <= 0xA0 && _min >= 0x60;
        if (over_flag) {
            if (!_autoV_over)
                _auto_cnt = 0;
            _autoV_over = true;
            go_vDialNext(false);
        } else if (out_flag) {
            go_vDialNext(false);
        } else if (!_autoV_over && under_flag) {
            go_vDialPre(false);
        } else if (!_autoH) {
            autoV_end();
        }

        if (_autoV_over && under_flag) {
            if (_auto_cnt++ > 16)
                _autoV_over = false;
        } else {
            _auto_cnt = 0;
        }

        if (_level_valid) {
            _trig_value = (_min + _max) / 2;
            set_trig_ratio(get_trig_vrate());
        }
    }

    if (_autoH || _autoV)
        session->data_auto_lock(AutoLock);
}

void DsoSignal::autoV_end()
{
    _autoV = false;
    _autoV_over = false;
    session->view_state()->auto_trig(get_index());
    _trig_value = (_min + _max) / 2;
    set_trig_ratio(get_trig_vrate());
    notify_changed();
}

void DsoSignal::autoH_end()
{
    _autoH = false;
    notify_changed();
}

void DsoSignal::auto_end()
{
    if (_autoV)
        autoV_end();
    if (_autoH)
        autoH_end();
}

void DsoSignal::auto_start()
{
    if (_autoV || _autoH)
        return;

    if (session->is_running_status()) {
        session->data_auto_lock(AutoLock);
        _autoV = true;
        _autoH = true;
        session->view_state()->auto_trig(get_index());
        _auto_deadline_ms = now_ms() + AutoTime;
    }
}

double DsoSignal::get_voltage(uint64_t index)
{
    if (!enabled() || _data->empty() || index >= _data->get_sample_count())
        return 1;

    const double value = *_data->get_samples(index, index, get_index());
    return code_to_mv(value, get_hw_offset());
}

double DsoSignal::code_to_mv(double code, int hw_offset)
{
    uint64_t k = _data->get_measure_voltage_factor(this->get_index());
    float data_scale = _data->get_data_scale(this->get_index());

    return (hw_offset - code) * data_scale * k * _vDial->get_factor() * DS_CONF_DSO_VDIVS;
}

std::string DsoSignal::get_voltage(double v, int p, bool scaled)
{
    assert(_data);

    uint64_t k = _data->get_measure_voltage_factor(this->get_index());
    float data_scale = _data->get_data_scale(this->get_index());

    if (scaled)
        v = v * k * _vDial->get_factor() * DS_CONF_DSO_VDIVS;
    else
        v = v * data_scale * k * _vDial->get_factor() * DS_CONF_DSO_VDIVS;

    return abs(v) >= 1000 ? pv::util::number(v / 1000.0, 'f', p) + "V" : pv::util::number(v, 'f', p) + "mV";
}

std::string DsoSignal::get_time(double t)
{
    return (abs(t) > 1000000000 ? pv::util::number(t / 1000000000, 'f', 2) + "S" :
            abs(t) > 1000000 ? pv::util::number(t / 1000000, 'f', 2) + "mS" :
            abs(t) > 1000 ? pv::util::number(t / 1000, 'f', 2) + "uS" :
            pv::util::number(t, 'f', 2) + "nS");
}

} // namespace model
} // namespace pv
