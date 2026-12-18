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

#include "color.h"

#include <stdio.h>
#include <string.h>

namespace pv {
namespace model {

static int hex_digit(char c)
{
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

bool rgba_from_string(const char *s, Rgba &out)
{
    if (!s || s[0] != '#')
        return false;
    size_t n = strlen(s + 1);
    if (n != 6 && n != 8)
        return false;
    Rgba v = 0;
    for (size_t i = 0; i < n; i++) {
        int d = hex_digit(s[1 + i]);
        if (d < 0)
            return false;
        v = (v << 4) | (Rgba)d;
    }
    out = n == 6 ? ((v << 8) | 0xFF) : v;
    return true;
}

void rgba_to_string(Rgba c, char *buf)
{
    if (rgba_alpha(c) == 0xFF)
        snprintf(buf, 10, "#%02X%02X%02X", rgba_red(c), rgba_green(c), rgba_blue(c));
    else
        snprintf(buf, 10, "#%02X%02X%02X%02X", rgba_red(c), rgba_green(c), rgba_blue(c),
            rgba_alpha(c));
}

} // namespace model
} // namespace pv
