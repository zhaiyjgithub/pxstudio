/*
 * This file is part of the PXTOOL project.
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

/*
 * The C++ side of the Rust bridge (ext/pxstudio-core/src/ffi.rs): a thin
 * adapter over pxcore's service layer. Only cxx types and the shared
 * structs cross this header; pxcore and Qt stay in bridge.cpp.
 */

#pragma once

#include <cstdint>
#include "rust/cxx.h"

namespace pxbridge {

struct CoreOptions;
struct DeviceEntry;

void init_core(const CoreOptions &options);
int32_t exec_core();
void wake_core();

rust::Vec<DeviceEntry> device_list();

} // namespace pxbridge
