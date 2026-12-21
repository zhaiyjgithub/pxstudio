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

#ifndef PXCORE_PV_MODEL_LISSAJOUSTRACE_H
#define PXCORE_PV_MODEL_LISSAJOUSTRACE_H

#include "trace.h"

namespace pv {
namespace data {
class DsoSnapshot;
}

namespace model {

/** Samples above which the percent slider starts to apply (PXTOOL's WellLen, 16 Ki). */
static const uint64_t kLissajousWellLen = 16 * 1024;

/** The lowest percent of the capture the plot may use: 100 up to WellLen samples, else the share that
 * keeps WellLen samples (PXTOOL's slider minimum). */
inline int lissajous_percent_min(uint64_t sample_limit)
{
    if (sample_limit <= kLissajousWellLen)
        return 100;
    const uint64_t min = (kLissajousWellLen * 100 + sample_limit - 1) / sample_limit;
    return static_cast<int>(min < 1 ? 1 : (min > 100 ? 100 : min));
}

/** `percent` inside percent_min..100. */
inline int lissajous_clamp_percent(int percent, int percent_min)
{
    return percent < percent_min ? percent_min : (percent > 100 ? 100 : percent);
}

/** How many of `count` samples the plot reads at `percent`. */
inline uint64_t lissajous_sample_count(uint64_t count, int percent)
{
    return count * static_cast<uint64_t>(lissajous_clamp_percent(percent, 1)) / 100;
}

/** The stride that keeps at most `max_points` of `count` samples, evenly spaced: 1 up to the cap. */
inline uint64_t decimate_xy(uint64_t count, uint64_t max_points)
{
    if (max_points < 1)
        max_points = 1;
    return count <= max_points ? 1 : (count + max_points - 1) / max_points;
}

/** X-Y plot of two DSO channels over the last `percent` of the capture. */
class LissajousTrace : public Trace
{
public:
    LissajousTrace(bool enable, data::DsoSnapshot *data, int xIndex, int yIndex, int percent);
    ~LissajousTrace() override;

    bool enabled() override { return _enable; }
    void set_enable(bool enable) { _enable = enable; }
    int rows_size() override { return 0; }

    int xIndex() const { return _xIndex; }
    int yIndex() const { return _yIndex; }
    int percent() const { return _percent; }

    data::DsoSnapshot* get_data() { return _data; }
    void set_data(data::DsoSnapshot *data) { _data = data; }

private:
    data::DsoSnapshot *_data;
    bool _enable;
    int _xIndex;
    int _yIndex;
    int _percent;
};

} // namespace model
} // namespace pv

#endif
