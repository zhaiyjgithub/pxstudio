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

#ifndef PXCORE_PV_MODEL_DIAL_H
#define PXCORE_PV_MODEL_DIAL_H

#include <string>
#include <cstdint>
#include <stdint.h>
#include <vector>

namespace pv {
namespace model {

/**
 * A stepped value selector, e.g. the volts/div setting of a DSO channel.
 * This is the state of the former view::dslDial; drawing it is up to the UI.
 */
class Dial
{
public:
    Dial(uint64_t div, uint64_t step, const std::vector<uint64_t> &value,
         const std::vector<std::string> &unit, bool isMath);

    void set_sel(uint64_t sel);
    uint64_t get_sel() const { return _sel; }
    uint64_t get_count() const { return _div; }

    bool isMin() const { return _sel == 0; }
    bool isMax() const { return _sel == _div - 1; }
    uint64_t get_min() const;
    uint64_t get_max() const;

    uint64_t get_value() const;
    uint64_t get_value(uint64_t i) const;
    /** Selects `value`; returns false (and keeps the selection) if it is not a step. */
    bool set_value(uint64_t value);

    void set_factor(uint64_t factor);
    uint64_t get_factor() const { return _factor; }

    bool is_math() const { return _is_math; }

    /** Current value times factor, e.g. "500mV/div". */
    std::string display_text() const;

private:
    uint64_t _div;
    uint64_t _step;
    std::vector<uint64_t> _value;
    std::vector<std::string> _unit;
    uint64_t _sel;
    uint64_t _factor;
    bool _is_math;
};

} // namespace model
} // namespace pv

#endif
