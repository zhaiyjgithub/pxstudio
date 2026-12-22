/*
 * This file is part of the PXTOOL project.
 * PXTOOL is based on PulseView.
 * 
 * Copyright (C) 2021 DreamSourceLab <support@dreamsourcelab.com>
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

#include "dstimer.h"
#include <assert.h>

DsTimer::DsTimer()
    : _alive(std::make_shared<int>(0)), _timer_id(0)
{
    _binded = false;
    _isActived = false;
}

DsTimer::~DsTimer()
{
    Stop();
}

void DsTimer::on_timeout()
{
     _call(); //call back
}

void DsTimer::start_timer(int millsec)
{
    pv::util::EventLoop *loop = pv::util::EventLoop::instance();
    if (!loop)
        return;
    if (_timer_id)
        loop->cancel(_timer_id);
    _timer_id = loop->post_every(millsec, [this]() { on_timeout(); });
}

void DsTimer::TimeOut(int millsec, CALLBACL_FUNC f)
{
    _call = f;
    TimeOut(millsec);
}

void DsTimer::TimeOut(int millsec)
{
    if (_call == NULL){
        assert(false);
    }
    pv::util::EventLoop *loop = pv::util::EventLoop::instance();
    if (!loop)
        return;
    std::weak_ptr<void> alive = _alive;
    loop->post_after(millsec, [this, alive]() {
        if (!alive.expired())
            on_timeout();
    });
}

void DsTimer::Start(int millsec, CALLBACL_FUNC f)
 {
     if (_isActived)
        return;

     _call = f;
     _binded = true;
     start_timer(millsec);
     _isActived = true;
     _beginTime = high_resolution_clock::now();
}

void DsTimer::SetCallback(CALLBACL_FUNC f)
 {
    _call = f;
    _binded = true;
 }

 void DsTimer::Start(int millsec)
 {
     //check if connect
     assert(_binded);

     if (_isActived)
        return;

    start_timer(millsec);
    _isActived = true;
    _beginTime = high_resolution_clock::now();
 }

 void DsTimer::Stop()
 {
     if (_isActived && _timer_id) {
        if (pv::util::EventLoop *loop = pv::util::EventLoop::instance())
            loop->cancel(_timer_id);
        _timer_id = 0;
     }
     _isActived = false;
 }

 long long DsTimer::GetActiveTimeLong()
 {
    high_resolution_clock::time_point endTime = high_resolution_clock::now();
    milliseconds timeInterval = std::chrono::duration_cast<milliseconds>(endTime - _beginTime);
    return timeInterval.count();
 }

 void DsTimer::ResetActiveTime()
 {
     _beginTime = high_resolution_clock::now();
 }
