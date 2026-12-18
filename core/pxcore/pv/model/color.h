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

#ifndef PXCORE_PV_MODEL_COLOR_H
#define PXCORE_PV_MODEL_COLOR_H

#include <stdint.h>

namespace pv {
namespace model {

/**
 * Colours in the core are 0xRRGGBBAA. Channel colours are user data; theme
 * colours never reach the core.
 */
typedef uint32_t Rgba;

constexpr Rgba rgba(uint8_t r, uint8_t g, uint8_t b, uint8_t a = 0xFF)
{
    return ((Rgba)r << 24) | ((Rgba)g << 16) | ((Rgba)b << 8) | (Rgba)a;
}

constexpr uint8_t rgba_red(Rgba c)   { return (uint8_t)(c >> 24); }
constexpr uint8_t rgba_green(Rgba c) { return (uint8_t)(c >> 16); }
constexpr uint8_t rgba_blue(Rgba c)  { return (uint8_t)(c >> 8); }
constexpr uint8_t rgba_alpha(Rgba c) { return (uint8_t)c; }

/** Parses "#RRGGBB" or "#RRGGBBAA". Returns false on malformed input. */
bool rgba_from_string(const char *s, Rgba &out);

/** Formats as "#RRGGBB" (opaque) or "#RRGGBBAA". buf must hold 10 bytes. */
void rgba_to_string(Rgba c, char *buf);

} // namespace model
} // namespace pv

#endif
