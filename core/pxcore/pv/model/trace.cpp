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
#include "trace.h"

#include <assert.h>

namespace pv {
namespace model {

const Rgba Trace::PROBE_COLORS[16] = {
    rgba(0x34, 0x65, 0xA4),  //  0: Blue
    rgba(0xF5, 0x79, 0x00),  //  1: Orange
    rgba(0xCC, 0x00, 0x00),  //  2: Red
    rgba(0x73, 0xD2, 0x16),  //  3: Green
    rgba(0xED, 0xD4, 0x00),  //  4: Yellow
    rgba(0x75, 0x50, 0x7B),  //  5: Violet
    rgba(0x06, 0x98, 0x9A),  //  6: Cyan
    rgba(0xD3, 0x36, 0x82),  //  7: Pink
    rgba(0x8F, 0x52, 0x02),  //  8: Brown
    rgba(0x72, 0x9F, 0xCF),  //  9: Light Blue
    rgba(0xFC, 0xAF, 0x3E),  // 10: Light Orange
    rgba(0x4E, 0x9A, 0x06),  // 11: Dark Green
    rgba(0xEF, 0x29, 0x29),  // 12: Bright Red
    rgba(0xAD, 0x7F, 0xA8),  // 13: Lavender
    rgba(0xC1, 0x7D, 0x11),  // 14: Dark Gold
    rgba(0x55, 0x57, 0x53),  // 15: Dark Gray
};

Trace::Trace(const std::string &name, uint16_t index, int type)
    : _name(name), _colour(rgba(0, 0, 0)), _type(type), _sec_index(0), _view_index(-1)
{
    _index_list.push_back(index);
}

Trace::Trace(const std::string &name, const std::list<int> &index_list, int type, int sec_index)
    : _name(name), _colour(rgba(0, 0, 0)), _type(type), _index_list(index_list),
      _sec_index(sec_index), _view_index(-1)
{
}

Trace::Trace(const Trace &t)
    : _name(t._name), _colour(t._colour), _type(t._type), _index_list(t._index_list),
      _sec_index(t._sec_index), _view_index(-1)
{
}

Trace::~Trace()
{
}

void Trace::set_name(std::string name)
{
    _name = name;
}

int Trace::get_index() const
{
    assert(!_index_list.empty());
    return _index_list.empty() ? -1 : _index_list.front();
}

void Trace::set_index_list(const std::list<int> &index_list)
{
    assert(!index_list.empty());
    if (!index_list.empty())
        _index_list = index_list;
}

} // namespace model
} // namespace pv
