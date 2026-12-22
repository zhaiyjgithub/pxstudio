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
#include "mathtrace.h"

#include <algorithm>
#include <assert.h>
#include <math.h>

#include "../data/mathstack.h"
#include "../dsvdef.h"
#include "../sigsession.h"
#include "dsosignal.h"

using namespace std;

namespace pv {
namespace model {

MathTrace::MathTrace(SigSession *session, bool enable, data::MathStack *math_stack,
                     DsoSignal *dsoSig1, DsoSignal *dsoSig2)
    : Trace("M", dsoSig1->get_index(), SR_CHANNEL_MATH), _session(session),
      _math_stack(math_stack), _dsoSig1(dsoSig1), _dsoSig2(dsoSig2), _enable(enable),
      _show(true), _stop_scale(1), _zero_vrate(0.5), _hw_offset(0x80)
{
    _vDial = _math_stack->get_vDial();
    update_vDial();
    _colour = rgba(213, 15, 37);
    _ref_min = dsoSig1->get_ref_min();
    _ref_max = dsoSig1->get_ref_max();
}

MathTrace::~MathTrace()
{
    DESTROY_OBJECT(_vDial);
    DESTROY_OBJECT(_math_stack);
}

int MathTrace::src1()
{
    assert(_dsoSig1);
    return _dsoSig1->get_index();
}

int MathTrace::src2()
{
    assert(_dsoSig2);
    return _dsoSig2->get_index();
}

float MathTrace::get_scale()
{
    const uint64_t vdiv = get_vDialValue();
    if (vdiv == 0)
        return 0;
    return (float)(_math_stack->get_math_scale() * 1000.0 / vdiv * _stop_scale);
}

void MathTrace::update_vDial()
{
    _vDial->set_value(_math_stack->default_vDialValue());
    _vDial->set_factor(_math_stack->default_factor());
    _stop_scale = 1;
}

void MathTrace::go_vDialPre()
{
    if (enabled() && !_vDial->isMin()) {
        if (_session->is_running_status())
            _session->refresh(DsoSignal::RefreshShort);
        _vDial->set_sel(_vDial->get_sel() - 1);
        _session->update_view();
    }
}

void MathTrace::go_vDialNext()
{
    if (enabled() && !_vDial->isMax()) {
        if (_session->is_running_status())
            _session->refresh(DsoSignal::RefreshShort);
        _vDial->set_sel(_vDial->get_sel() + 1);
        _session->update_view();
    }
}

uint64_t MathTrace::get_vDialValue()
{
    return _vDial->get_value();
}

uint64_t MathTrace::get_vDialfactor()
{
    return _vDial->get_factor();
}

uint16_t MathTrace::get_vDialSel()
{
    return _vDial->get_sel();
}

void MathTrace::set_zero_vrate(double rate)
{
    _zero_vrate = rate;
    _hw_offset = _zero_vrate * (_ref_max - _ref_min) + _ref_min;
}

std::string MathTrace::get_voltage(double v, int p)
{
    if (abs(v) >= 1000)
        return pv::util::number(v / 1000, 'f', p) + _math_stack->get_unit(2);
    else if (abs(v) >= 1)
        return pv::util::number(v, 'f', p) + _math_stack->get_unit(1);
    else
        return pv::util::number(v * 1000, 'f', p) + _math_stack->get_unit(0);
}

std::string MathTrace::get_time(double t)
{
    return DsoSignal::get_time(t);
}

} // namespace model
} // namespace pv
