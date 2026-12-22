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

#ifndef PXCORE_UTIL_COLOR_H
#define PXCORE_UTIL_COLOR_H

#include <cstdint>
#include <string>

#include "strutil.h"

namespace pv {
namespace util {

/* An 8-bit RGBA colour (what the code needed of QColor). */
struct Rgba
{
    uint8_t r = 0, g = 0, b = 0, a = 255;

    bool operator==(const Rgba &o) const { return r == o.r && g == o.g && b == o.b && a == o.a; }

    // Packed 0xRRGGBBAA, the form the bridge passes around.
    uint32_t to_u32() const
    {
        return (uint32_t(r) << 24) | (uint32_t(g) << 16) | (uint32_t(b) << 8) | a;
    }
    static Rgba from_u32(uint32_t v)
    {
        Rgba c;
        c.r = uint8_t(v >> 24);
        c.g = uint8_t(v >> 16);
        c.b = uint8_t(v >> 8);
        c.a = uint8_t(v);
        return c;
    }

    // "#rrggbb" (lower case hex, what QColor::name() gave).
    std::string to_rgb_text() const
    {
        return "#" + uint_to_string(r, 16, 2, '0') + uint_to_string(g, 16, 2, '0')
            + uint_to_string(b, 16, 2, '0');
    }
    // "#rrggbbaa".
    std::string to_rgba_text() const { return to_rgb_text() + uint_to_string(a, 16, 2, '0'); }

    // "#rrggbb" (opaque) or "#rrggbbaa". Anything else is refused.
    static bool from_text(const std::string &text, Rgba &out)
    {
        if (text.empty() || text[0] != '#' || (text.size() != 7 && text.size() != 9))
            return false;
        uint64_t v = 0;
        for (size_t i = 1; i < text.size(); i++) {
            const char c = text[i];
            const bool hex = (c >= '0' && c <= '9') || (c >= 'a' && c <= 'f') || (c >= 'A' && c <= 'F');
            if (!hex)
                return false;
        }
        if (!to_uint64(text.substr(1), v, 16))
            return false;
        out = from_u32(text.size() == 7 ? uint32_t((v << 8) | 0xff) : uint32_t(v));
        return true;
    }
};

} // namespace util
} // namespace pv

#endif // PXCORE_UTIL_COLOR_H
