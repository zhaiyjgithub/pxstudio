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
#include "measure.h"

#include <algorithm>
#include <math.h>
#include <stdio.h>
#include <string.h>

#include "../data/logicsnapshot.h"

using namespace std;

namespace pv {
namespace model {

const char *const UnknownStr = "########";

namespace {
const char *const SIPrefixes[9] = { "f", "p", "n", "\xCE\xBC", "m", "", "k", "M", "G" };
const char *const FreqPrefixes[9] = { "P", "T", "G", "M", "K", "", "", "", "" };
const int FirstSIPrefixPower = -15;
}

double LogicPulse::width_seconds() const
{
    return samplerate ? (double)width_samples() / samplerate : 0;
}

double LogicPulse::period_seconds() const
{
    return samplerate && period_valid ? (double)period_samples() / samplerate : 0;
}

double LogicPulse::frequency_hz() const
{
    const double p = period_seconds();
    return p > 0 ? 1.0 / p : 0;
}

double LogicPulse::duty_percent() const
{
    return period_valid && end > start ? (mid - start) * 100.0 / (end - start) : 0;
}

LogicPulse measure_logic_pulse(data::LogicSnapshot *data, int channel, uint64_t index)
{
    LogicPulse r;
    if (!data || data->empty() || !data->has_data(channel))
        return r;

    r.samplerate = data->samplerate();
    const uint64_t last = data->get_ring_sample_count() - 1;
    if (index > last)
        return r;

    bool sample = data->get_sample(index, channel);
    if (index == 0) {
        r.start = 0;
    } else {
        index--;
        r.start = data->get_pre_edge(index, sample, 1, channel) ? index : 0;
    }

    sample = data->get_sample(index, channel);
    index++;
    if (data->get_nxt_edge(index, sample, last, 1, channel)) {
        r.mid = index;
    } else {
        if (r.start == 0)
            return r;
        r.mid = last + 1;
        r.valid = true;
        return r;
    }

    sample = data->get_sample(index, channel);
    index++;
    if (data->get_nxt_edge(index, sample, last, 1, channel))
        r.end = index;
    else
        r.end = last + 1;
    r.period_valid = true;
    r.valid = true;
    return r;
}

EdgeCount count_edges(data::LogicSnapshot *data, int channel, uint64_t start, uint64_t end)
{
    EdgeCount r;
    if (!data || data->empty() || !data->has_data(channel))
        return r;

    uint64_t index = min(start, end);
    const uint64_t sample_count = data->get_ring_sample_count();
    end = max(start, end);
    start = index;
    if (end > (sample_count - 1))
        return r;

    bool sample = data->get_sample(start, channel);
    do {
        if (data->get_nxt_edge(index, sample, sample_count, 1, channel)) {
            if (index > end)
                break;
            r.rising += !sample;
            r.falling += sample;
            sample = !sample;
        } else {
            break;
        }
    } while (index <= end);

    r.valid = true;
    return r;
}

LogicRuns logic_runs(data::LogicSnapshot *data, int channel, uint64_t start, uint64_t end, uint64_t max_runs)
{
    LogicRuns r;
    if (!data || data->empty() || !data->has_data(channel) || max_runs == 0)
        return r;
    const uint64_t sample_count = data->get_ring_sample_count();
    if (start > end || end >= sample_count)
        return r;

    bool sample = data->get_sample(start, channel);
    r.runs.push_back({start, sample});
    uint64_t index = start;
    while (data->get_nxt_edge(index, sample, end, 1, channel)) {
        if (index > end)
            break;
        if (r.runs.size() >= max_runs) {
            r.more = true;
            r.next_sample = index;
            break;
        }
        sample = !sample;
        r.runs.push_back({index, sample});
    }
    r.valid = true;
    return r;
}

std::string format_time(double t, int prefix, unsigned int precision)
{
    prefix = max(0, min(prefix, 8));
    const double multiplier = pow(10.0, -prefix * 3 - FirstSIPrefixPower + 6.0);

    char buffer[64];
    char format[16];
    double v = (t * multiplier) / 1000000.0;
    buffer[0] = v >= 0 ? '+' : '-';
    snprintf(format, sizeof(format), "%%.%df", (int)precision);
    // The ruler printed v itself after the sign, so negatives came out as
    // "--2.5ms"; print the magnitude instead.
    snprintf(buffer + 1, sizeof(buffer) - 1, format, fabs(v));
    strncat(buffer + 1, SIPrefixes[prefix], sizeof(buffer) - strlen(buffer) - 1);
    strncat(buffer + 1, "s", sizeof(buffer) - strlen(buffer) - 1);
    return std::string(buffer);
}

std::string format_real_time(uint64_t delta_index, uint64_t sample_rate)
{
    if (sample_rate == 0)
        return UnknownStr;

    double v1 = (double)std::pow(10, 12) / (double)sample_rate;
    double delta_time_double = v1 * delta_index;
    if (delta_time_double > (double)UINT64_MAX)
        return "INF";

    uint64_t delta_time = v1 * delta_index;
    if (delta_time == 0)
        return "0";

    int zero = 0;
    int prefix = (int)floor(log10((double)delta_time));
    while (delta_time == (delta_time / 10 * 10)) {
        delta_time /= 10;
        zero++;
    }

    return format_time(delta_time / std::pow(10.0, 12 - zero), prefix / 3 + 1,
        prefix / 3 * 3 > zero ? prefix / 3 * 3 - zero : 0);
}

std::string format_freq(double period, unsigned int precision)
{
    if (period <= 0)
        return UnknownStr;

    const int order = (int)ceil(log10f(period));
    const int prefix = max(0, min(8, (int)ceil((order - FirstSIPrefixPower) / 3.0f)));
    const double multiplier = pow(10.0, max(-prefix * 3.0 - FirstSIPrefixPower, 0.0));

    char buffer[64] = { 0 };
    char format[16] = { 0 };
    snprintf(format, sizeof(format), "%%.%df", (int)precision);
    snprintf(buffer, sizeof(buffer), format, 1 / (period * multiplier));
    strncat(buffer, FreqPrefixes[prefix], sizeof(buffer) - strlen(buffer) - 1);
    strncat(buffer, "Hz", sizeof(buffer) - strlen(buffer) - 1);
    return std::string(buffer);
}

std::string format_real_freq(uint64_t delta_index, uint64_t sample_rate)
{
    if (sample_rate == 0)
        return UnknownStr;
    return format_freq(delta_index * 1.0 / sample_rate);
}

std::string pulse_measure_text(const LogicPulse &p, const std::string &option)
{
    if (!p.valid)
        return UnknownStr;

    if (option == "width")
        return format_real_time(p.mid - p.start, p.samplerate);
    if (option == "period")
        return p.period_valid ? format_real_time(p.end - p.start, p.samplerate) : std::string(UnknownStr);
    if (option == "frequency")
        return p.period_valid ? format_real_freq(p.end - p.start, p.samplerate) : std::string(UnknownStr);
    if (option == "duty")
        return p.period_valid
            ? pv::util::number((p.mid - p.start) * 100.0 / (p.end - p.start), 'f', 2) + "%"
            : std::string(UnknownStr);
    return UnknownStr;
}

} // namespace model
} // namespace pv
