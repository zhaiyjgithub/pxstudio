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

#ifndef PXCORE_PV_MODEL_MEASURE_H
#define PXCORE_PV_MODEL_MEASURE_H

#include <string>
#include <cstdint>
#include <stdint.h>
#include <vector>

namespace pv {
namespace data {
class LogicSnapshot;
}

namespace model {

/**
 * Pulse measurement on a logic channel around a sample (the hover measure
 * of the former Viewport). Sample indexes: [start, mid) is the level that
 * contains the sample, [mid, end) the opposite level. period_valid is false
 * when the capture ends before the second edge.
 */
struct LogicPulse
{
    bool valid = false;
    bool period_valid = false;
    uint64_t start = 0;
    uint64_t mid = 0;
    uint64_t end = 0;
    uint64_t samplerate = 0;

    uint64_t width_samples() const { return mid - start; }
    uint64_t period_samples() const { return period_valid ? end - start : 0; }
    double width_seconds() const;
    double period_seconds() const;
    double frequency_hz() const;
    double duty_percent() const;
};

LogicPulse measure_logic_pulse(data::LogicSnapshot *snapshot, int channel, uint64_t sample);

/** Edge counts between two samples on a logic channel. */
struct EdgeCount
{
    bool valid = false;
    uint64_t rising = 0;
    uint64_t falling = 0;
};

EdgeCount count_edges(data::LogicSnapshot *snapshot, int channel, uint64_t start, uint64_t end);

/** One run of a logic channel: the level that starts at `sample`. */
struct LogicRun
{
    uint64_t sample = 0;
    bool level = false;
};

/** The runs of a channel in [start, end]: the level at `start`, then each edge in
 *  (start, end] with the level after it (the same traversal as count_edges). At most
 *  `max_runs` are returned; `more` says an edge follows, at `next_sample`. */
struct LogicRuns
{
    bool valid = false;   // false: no data, or the range is not inside the capture
    std::vector<LogicRun> runs;
    bool more = false;
    uint64_t next_sample = 0;
};

LogicRuns logic_runs(data::LogicSnapshot *snapshot, int channel, uint64_t start, uint64_t end, uint64_t max_runs);

/** Unknown / not measurable, as shown by the old UI. */
extern const char *const UnknownStr;

/**
 * Text formats of the old ruler, kept so measurements compare byte for
 * byte with PXTOOL golden output.
 */
std::string format_time(double t, int prefix, unsigned int precision = 2);
std::string format_real_time(uint64_t delta_index, uint64_t sample_rate);
std::string format_freq(double period, unsigned int precision = 2);
std::string format_real_freq(uint64_t delta_index, uint64_t sample_rate);

/** "width" / "period" / "frequency" / "duty" strings of a pulse (old get_measure()). */
std::string pulse_measure_text(const LogicPulse &p, const std::string &option);

} // namespace model
} // namespace pv

#endif
