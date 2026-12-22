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

#include "viewstate.h"

#include <algorithm>
#include <math.h>

#include "../config/appconfig.h"
#include "../sigsession.h"

using namespace std;

namespace pv {
namespace model {

namespace {
const Rgba DefaultCursorColour = rgba(17, 133, 209);
const double MaxViewRate = 1.0;
const double MaxPixelsPerSample = 100;
}

ViewState::ViewState(SigSession *session)
    : _session(session), _width(1000), _scale(10), _maxscale(1e9), _minscale(MinScale), _offset(0),
      _trig_index(-1), _trig_hoff(0), _next_cursor_key(1), _measure_valid(false),
      _measure_channel(-1), _measure_index(0)
{
}

void ViewState::changed()
{
    if (on_changed)
        on_changed();
}

void ViewState::set_width(int width_px)
{
    _width = max(width_px, 1);
}

double ViewState::samples_per_pixel() const
{
    return _session->cur_snap_samplerate() * _scale;
}

double ViewState::offset_samples() const
{
    return _offset * samples_per_pixel();
}

double ViewState::pixel2index(double x) const
{
    return (_offset + x) * samples_per_pixel();
}

double ViewState::index2pixel(uint64_t index) const
{
    const double spp = samples_per_pixel();
    return spp > 0 ? index / spp - _offset : 0;
}

int64_t ViewState::min_offset() const
{
    if (MaxViewRate > 1)
        return (int64_t)floor(_width * (1 - MaxViewRate));
    return 0;
}

int64_t ViewState::max_offset() const
{
    return (int64_t)ceil((_session->cur_snap_sampletime() / _scale) - (_width * MaxViewRate));
}

void ViewState::set_scale_offset(double scale, int64_t offset)
{
    const double pre_scale = _scale;
    const int64_t pre_offset = _offset;

    _scale = max(min(scale, _maxscale), _minscale);
    _offset = (int64_t)floor(max(min(offset, max_offset()), min_offset()));

    if (_scale != pre_scale || _offset != pre_offset)
        changed();
}

bool ViewState::zoom(double steps)
{
    return zoom(steps, _width / 2);
}

bool ViewState::zoom(double steps, int anchor)
{
    bool ret = true;
    const double pre_scale = _scale;
    const int64_t pre_offset = _offset;

    if (_session->get_device()->get_work_mode() != DSO) {
        _scale *= std::pow(3.0 / 2.0, -steps);
        _scale = max(min(_scale, _maxscale), _minscale);
    } else {
        if (_session->is_running_status() && _session->is_instant())
            return ret;

        double hori_res = -1;
        if (hori_knob) {
            if (steps > 0.5)
                hori_res = hori_knob(-1);
            else if (steps < -0.5)
                hori_res = hori_knob(1);
        }

        if (hori_res > 0) {
            const double scale = _session->cur_view_time() / _width;
            _scale = max(min(scale, _maxscale), _minscale);
        } else {
            ret = false;
        }
    }

    _offset = (int64_t)floor((_offset + anchor) * (pre_scale / _scale) - anchor);
    _offset = max(min(_offset, max_offset()), min_offset());

    if (_scale != pre_scale || _offset != pre_offset)
        changed();
    return ret;
}

void ViewState::auto_set_max_scale()
{
    const double limit_time = _session->cur_sampletime();
    _maxscale = limit_time / (_width * MaxViewRate);
    if (_maxscale < MinScale)
        _maxscale = MinScale;
    if (_scale != _maxscale) {
        _scale = _maxscale;
        changed();
    }
}

void ViewState::zoom_fit()
{
    if (_session->get_device()->get_work_mode() == DSO) {
        // The oscilloscope shows its ten divisions: the scale is the time
        // per division, not the whole capture.
        update_scale_offset();
        set_scale_offset(_scale, 0);
        return;
    }
    auto_set_max_scale();
    set_scale_offset(_scale, 0);
}

void ViewState::show_region(uint64_t start, uint64_t end, bool keep)
{
    if (start > end)
        std::swap(start, end);

    const double samplerate = (double)_session->cur_snap_samplerate();
    if (samplerate <= 0)
        return;

    if (keep) {
        changed();
    } else if (_session->get_map_zoom() == 0) {
        const double ideal_scale = (end - start) * 2.0 / samplerate / _width;
        const double new_scale = max(min(ideal_scale, _maxscale), _minscale);
        const double new_off = (start + end) * 0.5 / (samplerate * new_scale) - (_width / 2);
        set_scale_offset(new_scale, (int64_t)new_off);
    } else {
        const double new_off = (start + end) * 0.5 / (samplerate * _scale) - (_width / 2);
        set_scale_offset(_scale, (int64_t)new_off);
    }
}

void ViewState::capture_init()
{
    const int mode = _session->get_device()->get_work_mode();
    _maxscale = _session->cur_sampletime() / (_width * MaxViewRate);
    if (_maxscale < MinScale)
        _maxscale = MinScale;
    if (mode == ANALOG)
        set_scale_offset(_maxscale, 0);
    _trig_hoff = 0;
}

void ViewState::update_scale_offset()
{
    const double pre_scale = _scale;
    const int64_t pre_offset = _offset;

    if (_session->get_device()->get_work_mode() != DSO) {
        _maxscale = _session->cur_sampletime() / (_width * MaxViewRate);
        const double samplerate = (double)_session->cur_snap_samplerate();
        _minscale = samplerate > 0 ? (1.0 / samplerate) / MaxPixelsPerSample : MinScale;
    } else {
        _scale = _session->cur_view_time() / _width;
        _maxscale = 1e9;
        _minscale = MinScale;
    }
    if (_maxscale < _minscale)
        _maxscale = _minscale;

    _scale = max(min(_scale, _maxscale), _minscale);
    _offset = max(min(_offset, max_offset()), min_offset());

    if (_scale != pre_scale || _offset != pre_offset)
        changed();
}

void ViewState::scroll_to_logic_last_data()
{
    if (_width <= 0 || _scale <= 0 || !_session->have_view_data())
        return;
    const double time = _session->get_logic_data_view_time();
    set_scale_offset(_scale, (int64_t)ceil((time / _scale) - (_width * MaxViewRate)) + 10);
}

double ViewState::hori_res() const
{
    return (double)_session->get_device()->get_time_base();
}

void ViewState::set_trig_index(int64_t index)
{
    _trig_index = index;

    const double samplerate = (double)_session->cur_snap_samplerate();
    if (index >= 0 && samplerate > 0 &&
        (ds_trigger_get_en() || _session->get_device()->is_virtual() ||
         _session->get_device()->get_work_mode() == DSO) &&
        AppConfig::Instance().appOptions.trigPosDisplayInMid) {
        const double time = index / samplerate;
        set_scale_offset(_scale, (int64_t)((time / _scale) - (_width / 2)));
    }
}

void ViewState::auto_trig(int index)
{
    if (on_auto_trig)
        on_auto_trig(index);
}

uint64_t ViewState::add_cursor(uint64_t sample_index, Rgba colour)
{
    Cursor c;
    c.key = _next_cursor_key++;
    c.index = sample_index;
    c.colour = colour ? colour : DefaultCursorColour;
    _cursors.push_back(c);
    changed();
    return c.key;
}

bool ViewState::del_cursor(uint64_t key)
{
    for (auto it = _cursors.begin(); it != _cursors.end(); ++it) {
        if (it->key == key) {
            _cursors.erase(it);
            changed();
            return true;
        }
    }
    return false;
}

bool ViewState::del_cursor_at(int pos)
{
    if (pos < 0 || pos >= (int)_cursors.size())
        return false;
    auto it = _cursors.begin();
    std::advance(it, pos);
    _cursors.erase(it);
    changed();
    return true;
}

void ViewState::clear_cursors()
{
    if (_cursors.empty())
        return;
    _cursors.clear();
    changed();
}

uint64_t ViewState::cursor_samples(int pos) const
{
    if (pos < 0 || pos >= (int)_cursors.size())
        return 0;
    auto it = _cursors.begin();
    std::advance(it, pos);
    return it->index;
}

bool ViewState::set_cursor_index(uint64_t key, uint64_t sample_index)
{
    for (auto &c : _cursors) {
        if (c.key == key) {
            c.index = sample_index;
            changed();
            return true;
        }
    }
    return false;
}

void ViewState::set_cursor_middle(int pos)
{
    if (pos < 0 || pos >= (int)_cursors.size())
        return;
    const double samplerate = (double)_session->cur_snap_samplerate();
    if (samplerate <= 0)
        return;
    set_scale_offset(_scale, (int64_t)(cursor_samples(pos) / (samplerate * _scale) - (_width / 2)));
}

void ViewState::set_measure_point(int channel, uint64_t sample_index)
{
    _measure_valid = true;
    _measure_channel = channel;
    _measure_index = sample_index;
}

void ViewState::clear_measure_point()
{
    _measure_valid = false;
}

bool ViewState::measure_point(int &channel, uint64_t &sample_index) const
{
    if (!_measure_valid)
        return false;
    channel = _measure_channel;
    sample_index = _measure_index;
    return true;
}

} // namespace model
} // namespace pv
