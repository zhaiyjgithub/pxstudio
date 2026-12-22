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

#ifndef PXCORE_PV_MODEL_MATHTRACE_H
#define PXCORE_PV_MODEL_MATHTRACE_H

#include <string>
#include <cstdint>
#include "trace.h"
#include "dial.h"

namespace pv {

class SigSession;

namespace data {
class MathStack;
}

namespace model {

class DsoSignal;

/** Math (add/sub/mul/div) of two DSO channels. */
class MathTrace : public Trace
{
public:
    MathTrace(SigSession *session, bool enable, data::MathStack *math_stack,
              DsoSignal *dsoSig1, DsoSignal *dsoSig2);
    ~MathTrace() override;

    bool enabled() override { return _enable; }
    void set_enable(bool enable) { _enable = enable; }
    void set_show(bool show) { _show = show; }
    bool show() const { return _show; }

    /** Data scale per unit of screen height (see DsoSignal::get_scale()). */
    float get_scale();

    void update_vDial();
    void go_vDialPre();
    void go_vDialNext();
    uint64_t get_vDialValue();
    uint16_t get_vDialSel();
    uint64_t get_vDialfactor();
    Dial* get_vDial() { return _vDial; }

    int src1();
    int src2();

    double get_zero_ratio() const { return _zero_vrate; }
    void set_zero_vrate(double rate);
    float get_hw_offset() const { return _hw_offset; }

    std::string get_voltage(double v, int p);
    static std::string get_time(double t);

    data::MathStack* get_math_stack() { return _math_stack; }

private:
    SigSession *_session;
    data::MathStack *_math_stack;
    DsoSignal *_dsoSig1;
    DsoSignal *_dsoSig2;
    bool _enable;
    bool _show;
    Dial *_vDial;
    double _ref_min;
    double _ref_max;
    float _stop_scale;
    double _zero_vrate;
    float _hw_offset;
};

} // namespace model
} // namespace pv

#endif
