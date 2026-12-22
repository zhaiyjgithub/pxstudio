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

#ifndef PXCORE_PV_MODEL_ANALOGSIGNAL_H
#define PXCORE_PV_MODEL_ANALOGSIGNAL_H

#include <string>
#include <cstdint>
#include "signal.h"

namespace pv {
namespace data {
class AnalogSnapshot;
}

namespace model {

/** A data-acquisition (ANALOG mode) channel. */
class AnalogSignal : public Signal
{
public:
    static const int NumSpanY = 5;

private:
    static const uint8_t DefaultBits = 8;

public:
    AnalogSignal(SigSession *session, data::AnalogSnapshot *data, sr_channel *probe);
    AnalogSignal(AnalogSignal *s, data::AnalogSnapshot *data, sr_channel *probe);
    ~AnalogSignal() override;

    inline int get_bits() const { return _bits; }
    inline double get_ref_min() const { return _ref_min; }
    inline double get_ref_max() const { return _ref_max; }

    inline data::AnalogSnapshot* data() { return _data; }
    void set_data(data::AnalogSnapshot *data);

    bool auto_range() const { return _auto_range; }
    void set_auto_range(bool enabled) { _auto_range = enabled; }
    double volts_per_div() const { return _volts_per_div; }
    void set_volts_per_div(double value);

    /**
     * Value range to display for float data: the data range plus 5% when
     * auto ranging, else +-NumSpanY * volts/div. Returns false for
     * integer data.
     */
    bool display_range(double &min, double &max);

    int get_hw_offset();
    int commit_settings();

    uint64_t get_vdiv();
    uint8_t get_acCoupling();
    bool get_mapDefault();
    std::string get_mapUnit();
    double get_mapMin();
    double get_mapMax();
    uint64_t get_factor();

    void set_zero_ratio(double ratio);
    double get_zero_ratio();
    inline int get_zero_offset() const { return _zero_offset; }
    /** Sets the zero line as the device's offset value, also while capturing. */
    void set_zero_offset(int value);

    int ratio2value(double ratio);
    double value2ratio(int value);

    /** Formats `ratio` of the full height as a voltage in the mapped unit. */
    std::string get_voltage(double ratio, int p);

private:
    data::AnalogSnapshot *_data;
    int _zero_offset;
    int _bits;
    double _ref_min;
    double _ref_max;
    bool _auto_range;
    double _volts_per_div;
};

} // namespace model
} // namespace pv

#endif
