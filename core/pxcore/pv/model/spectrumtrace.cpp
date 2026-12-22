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
    : Trace("FFT(" + pv::util::int_to_string(index) + ")", index, SR_CHANNEL_FFT), _session(session),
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

std::vector<std::string> SpectrumTrace::get_view_modes_support()
{
    return std::vector<std::string>(view_modes, view_modes + countof(view_modes));
}

std::vector<std::string> SpectrumTrace::get_windows_support()
{
    return std::vector<std::string>(windows_support, windows_support + countof(windows_support));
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

double spectrum_min_scale(uint64_t sample_num)
{
    return sample_num > 100 ? 100.0 / sample_num : 1.0;
}

void spectrum_zoom(double &scale, double &offset, double steps, double anchor, uint64_t sample_num)
{
    const double pre_offset = offset + scale * anchor;
    scale *= std::pow(3.0 / 2.0, -steps);
    scale = max(min(scale, 1.0), spectrum_min_scale(sample_num));
    offset = pre_offset - scale * anchor;
    offset = max(min(offset, 1 - scale), 0.0);
}

void spectrum_pan(double scale, double &offset, double delta)
{
    offset = offset + delta * scale;
    offset = max(min(offset, 1 - scale), 0.0);
}

void spectrum_set_scale(double &scale, double &offset, double value, uint64_t sample_num)
{
    scale = max(min(value, 1.0), spectrum_min_scale(sample_num));
    offset = max(min(offset, 1 - scale), 0.0);
}

void SpectrumTrace::zoom(double steps, double anchor)
{
    spectrum_zoom(_scale, _offset, steps, anchor, _spectrum_stack->get_sample_num());
}

void SpectrumTrace::pan(double delta)
{
    spectrum_pan(_scale, _offset, delta);
}

void SpectrumTrace::set_scale(double scale)
{
    spectrum_set_scale(_scale, _offset, scale, _spectrum_stack->get_sample_num());
}

std::string SpectrumTrace::format_freq(double freq, unsigned precision)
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
    return std::string(buffer);
}

} // namespace model
} // namespace pv
