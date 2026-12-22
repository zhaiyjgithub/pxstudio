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
#include "dial.h"

#include <algorithm>
#include <cassert>

namespace pv {
namespace model {

Dial::Dial(uint64_t div, uint64_t step, const std::vector<uint64_t> &value,
           const std::vector<std::string> &unit, bool isMath)
    : _div(div), _step(step), _value(value), _unit(unit), _sel(0), _factor(1),
      _is_math(isMath)
{
    assert(step > 0);
    assert(value.size() == div);
    assert(!unit.empty());
}

void Dial::set_sel(uint64_t sel)
{
    assert(sel < _div);
    if (sel < _div)
        _sel = sel;
}

uint64_t Dial::get_min() const
{
    return _value.empty() ? 0 : _value.front();
}

uint64_t Dial::get_max() const
{
    return _value.empty() ? 0 : _value.back();
}

uint64_t Dial::get_value() const
{
    return _sel < _value.size() ? _value[_sel] : 0;
}

uint64_t Dial::get_value(uint64_t i) const
{
    return i < _value.size() ? _value[i] : 0;
}

bool Dial::set_value(uint64_t value)
{
    auto it = std::find(_value.begin(), _value.end(), value);
    if (it == _value.end())
        return false;
    _sel = (uint64_t)(it - _value.begin());
    return true;
}

void Dial::set_factor(uint64_t factor)
{
    assert(factor > 0);
    if (factor > 0)
        _factor = factor;
}

std::string Dial::display_text() const
{
    uint64_t displayValue = get_value() * _factor;
    size_t displayIndex = 0;
    while (displayValue / _step >= 1 && displayIndex + 1 < _unit.size()) {
        displayValue = displayValue / _step;
        displayIndex++;
    }
    return pv::util::uint_to_string(displayValue) + _unit[displayIndex] + "/div";
}

} // namespace model
} // namespace pv
