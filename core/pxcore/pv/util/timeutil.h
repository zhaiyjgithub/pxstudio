/*
 * This file is part of the PXTOOL project.
 * PXTOOL is based on PulseView.
 *
 * Copyright (C) 2026 DreamSourceLab <support@dreamsourcelab.com>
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

#ifndef PXCORE_UTIL_TIMEUTIL_H
#define PXCORE_UTIL_TIMEUTIL_H

#include <chrono>
#include <cstdint>
#include <string>

namespace pv {
namespace util {

// Milliseconds since the Unix epoch (QDateTime::currentMSecsSinceEpoch).
int64_t now_ms_since_epoch();

/*
 * Formats a time with the pattern letters QDateTime::toString used in pxcore:
 * yyyy, yy, MM, dd, HH, hh (24 hour), mm, ss, zzz (milliseconds), and quoted 'text'.
 * Every other character is copied. `utc` selects UTC, else the local time zone.
 */
std::string format_time(int64_t ms_since_epoch, const std::string &pattern, bool utc = false);

// "hh:mm:ss.zzz" in local time (the UI log line prefix).
std::string format_log_time(int64_t ms_since_epoch);

// "yyyy-MM-ddTHH:mm:ss.zzzZ" in UTC (Qt::ISODateWithMs of a UTC date time).
std::string format_iso_utc_ms(int64_t ms_since_epoch);

// QElapsedTimer: a steady clock stopwatch. elapsed_ms() before start() is 0.
class Stopwatch
{
public:
    void start()
    {
        _start = std::chrono::steady_clock::now();
        _running = true;
    }
    bool is_running() const { return _running; }
    int64_t elapsed_ms() const
    {
        if (!_running)
            return 0;
        return std::chrono::duration_cast<std::chrono::milliseconds>(
                   std::chrono::steady_clock::now() - _start).count();
    }

private:
    std::chrono::steady_clock::time_point _start{};
    bool _running = false;
};

} // namespace util
} // namespace pv

#endif // PXCORE_UTIL_TIMEUTIL_H
