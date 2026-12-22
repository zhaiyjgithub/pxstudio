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

#include "timeutil.h"

#include <ctime>

#include "strutil.h"

namespace pv {
namespace util {

namespace {

bool break_down(int64_t secs, bool utc, struct tm &out)
{
    const time_t t = static_cast<time_t>(secs);
#ifdef _WIN32
    return (utc ? gmtime_s(&out, &t) : localtime_s(&out, &t)) == 0;
#else
    return (utc ? gmtime_r(&t, &out) : localtime_r(&t, &out)) != nullptr;
#endif
}

} // namespace

int64_t now_ms_since_epoch()
{
    return std::chrono::duration_cast<std::chrono::milliseconds>(
               std::chrono::system_clock::now().time_since_epoch()).count();
}

std::string format_time(int64_t ms, const std::string &pattern, bool utc)
{
    int64_t secs = ms / 1000;
    int64_t rem = ms % 1000;
    if (rem < 0) {
        rem += 1000;
        secs -= 1;
    }
    struct tm tmv = {};
    if (!break_down(secs, utc, tmv))
        return std::string();
    std::string out;
    size_t i = 0;
    auto run = [&](char c) {
        size_t n = 0;
        while (i + n < pattern.size() && pattern[i + n] == c)
            n++;
        return n;
    };
    while (i < pattern.size()) {
        const char c = pattern[i];
        const size_t n = run(c);
        if (c == '\'') {
            // 'quoted text'; '' is a single quote.
            size_t j = i + 1;
            std::string lit;
            while (j < pattern.size()) {
                if (pattern[j] == '\'') {
                    if (j + 1 < pattern.size() && pattern[j + 1] == '\'') {
                        lit += '\'';
                        j += 2;
                        continue;
                    }
                    break;
                }
                lit += pattern[j++];
            }
            out += lit;
            i = j < pattern.size() ? j + 1 : j;
            continue;
        }
        if (c == 'y' && n >= 4) {
            out += int_to_string(tmv.tm_year + 1900, 10, 4, '0');
            i += 4;
        } else if (c == 'y' && n >= 2) {
            out += int_to_string((tmv.tm_year + 1900) % 100, 10, 2, '0');
            i += 2;
        } else if (c == 'M' && n >= 2) {
            out += int_to_string(tmv.tm_mon + 1, 10, 2, '0');
            i += 2;
        } else if (c == 'd' && n >= 2) {
            out += int_to_string(tmv.tm_mday, 10, 2, '0');
            i += 2;
        } else if ((c == 'H' || c == 'h') && n >= 2) {
            out += int_to_string(tmv.tm_hour, 10, 2, '0');
            i += 2;
        } else if (c == 'm' && n >= 2) {
            out += int_to_string(tmv.tm_min, 10, 2, '0');
            i += 2;
        } else if (c == 's' && n >= 2) {
            out += int_to_string(tmv.tm_sec, 10, 2, '0');
            i += 2;
        } else if (c == 'z' && n >= 3) {
            out += int_to_string(rem, 10, 3, '0');
            i += 3;
        } else {
            out += c;
            i += 1;
        }
    }
    return out;
}

std::string format_log_time(int64_t ms)
{
    return format_time(ms, "hh:mm:ss.zzz", false);
}

std::string format_iso_utc_ms(int64_t ms)
{
    return format_time(ms, "yyyy-MM-dd'T'HH:mm:ss.zzz'Z'", true);
}

} // namespace util
} // namespace pv
