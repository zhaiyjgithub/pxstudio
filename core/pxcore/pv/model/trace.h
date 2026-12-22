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

#ifndef PXCORE_PV_MODEL_TRACE_H
#define PXCORE_PV_MODEL_TRACE_H

#include <string>
#include <stdint.h>
#include <list>

#include "color.h"

namespace pv {
namespace model {

/**
 * State shared by every trace (channel signals, decoders, math, spectrum,
 * Lissajous). Pure model: layout, painting and hit testing belong to the UI.
 */
class Trace
{
public:
    static const Rgba PROBE_COLORS[16];

protected:
    Trace(const std::string &name, uint16_t index, int type);
    Trace(const std::string &name, const std::list<int> &index_list, int type, int sec_index);
    Trace(const Trace &t);

public:
    virtual ~Trace();

    inline std::string get_name() const { return _name; }
    virtual void set_name(std::string name);

    inline Rgba get_colour() const { return _colour; }
    inline void set_colour(Rgba colour) { _colour = colour; }

    /** SR_CHANNEL_LOGIC / _DSO / _ANALOG / _DECODER / _MATH / ... */
    inline int get_type() const { return _type; }
    inline int signal_type() const { return _type; }

    int get_index() const;
    inline std::list<int> get_index_list() const { return _index_list; }
    void set_index_list(const std::list<int> &index_list);

    inline int get_sec_index() const { return _sec_index; }
    inline void set_sec_index(int sec_index) { _sec_index = sec_index; }

    /** Position of the trace in the display order; -1 when unassigned. */
    inline int get_view_index() const { return _view_index; }
    inline void set_view_index(int index) { _view_index = index; }

    /** True if the trace is enabled (and therefore shown). */
    virtual bool enabled() = 0;

    /** Number of display rows (decoders can have several). */
    virtual int rows_size() { return 1; }

protected:
    std::string _name;
    Rgba _colour;
    int _type;
    std::list<int> _index_list;
    int _sec_index;
    int _view_index;
};

} // namespace model
} // namespace pv

#endif
