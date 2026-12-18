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

#include "spectrumtrace.h"

#include <algorithm>
#include <assert.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

#include "../data/spectrumstack.h"
#include "../dsvdef.h"
#include "../sigsession.h"
#include "signal.h"

using namespace std;

namespace pv {
namespace model {

namespace {
const uint64_t length_support[5] = { 1024, 2048, 4096, 8192, 16384 };
const char *const windows_support[5] = { "Rectangle", "Hann", "Hamming", "Blackman", "Flat_top" };
const char *const view_modes[2] = { "Linear RMS", "DBV RMS" };
const int DbvRanges[4] = { 100, 120, 150, 200 };
const char *const FreqPrefixes[9] = { "", "", "", "", "K", "M", "G", "T", "P" };
const int FirstSIPrefixPower = -9;
const int LastSIPrefixPower = 15;
}

SpectrumTrace::SpectrumTrace(SigSession *session, data::SpectrumStack *spectrum_stack, int index)
    : Trace("FFT(" + QString::number(index) + ")", index, SR_CHANNEL_FFT), _session(session),
      _spectrum_stack(spectrum_stack), _enable(false), _view_mode(LinearRms),
      _dbv_range(DbvRanges[0]), _scale(1), _offset(0)
{
    for (auto s : _session->get_signals()) {
        if (s->signal_type() == SR_CHANNEL_DSO && index == s->get_index())
            _colour = s->get_colour();
    }
}

SpectrumTrace::~SpectrumTrace()
{
    DESTROY_OBJECT(_spectrum_stack);
}

void SpectrumTrace::set_view_mode(unsigned int mode)
{
    if (mode < countof(view_modes))
        _view_mode = (int)mode;
}

std::vector<QString> SpectrumTrace::get_view_modes_support()
{
    return std::vector<QString>(view_modes, view_modes + countof(view_modes));
}

std::vector<QString> SpectrumTrace::get_windows_support()
{
    return std::vector<QString>(windows_support, windows_support + countof(windows_support));
}

std::vector<uint64_t> SpectrumTrace::get_length_support()
{
    return std::vector<uint64_t>(length_support, length_support + countof(length_support));
}

std::vector<int> SpectrumTrace::get_dbv_ranges()
{
    return std::vector<int>(DbvRanges, DbvRanges + countof(DbvRanges));
}

void SpectrumTrace::init_zoom()
{
    _scale = 1;
    _offset = 0;
}

static double min_scale(data::SpectrumStack *stack)
{
    const uint64_t n = stack->get_sample_num();
    return n > 100 ? 100.0 / n : 1.0;
}

void SpectrumTrace::zoom(double steps, double anchor)
{
    const double pre_offset = _offset + _scale * anchor;
    _scale *= std::pow(3.0 / 2.0, -steps);
    _scale = max(min(_scale, 1.0), min_scale(_spectrum_stack));
    _offset = pre_offset - _scale * anchor;
    _offset = max(min(_offset, 1 - _scale), 0.0);
}

void SpectrumTrace::pan(double delta)
{
    _offset = _offset + delta * _scale;
    _offset = max(min(_offset, 1 - _scale), 0.0);
}

void SpectrumTrace::set_scale(double scale)
{
    _scale = max(min(scale, 1.0), min_scale(_spectrum_stack));
    _offset = max(min(_offset, 1 - _scale), 0.0);
}

QString SpectrumTrace::format_freq(double freq, unsigned precision)
{
    if (freq <= 0)
        return "0Hz";

    int order = (int)floor(log10f(freq));
    order = max(min(order, LastSIPrefixPower), FirstSIPrefixPower);
    const int prefix = (int)floor((order - FirstSIPrefixPower) / 3.0f);
    const double divider = pow(10.0, max(prefix * 3.0 + FirstSIPrefixPower, 0.0));

    char buffer[64] = { 0 };
    char format[16] = { 0 };
    snprintf(format, sizeof(format), "%%.%df", (int)precision);
    snprintf(buffer, sizeof(buffer), format, freq / divider);
    strncat(buffer, FreqPrefixes[prefix], sizeof(buffer) - strlen(buffer) - 1);
    strncat(buffer, "Hz", sizeof(buffer) - strlen(buffer) - 1);
    return QString(buffer);
}

} // namespace model
} // namespace pv
