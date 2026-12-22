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

#include "tempdir.h"

#include <atomic>
#include <chrono>
#include <filesystem>
#include <random>
#include <system_error>

#include "paths.h"
#include "strutil.h"

namespace fs = std::filesystem;

namespace pv {
namespace util {

namespace {
std::atomic<unsigned> g_counter{0};
}

TempDir::TempDir(const std::string &prefix)
{
    std::random_device rd;
    for (int attempt = 0; attempt < 32; attempt++) {
        const uint64_t salt = (uint64_t(rd()) << 32) ^ rd()
            ^ uint64_t(std::chrono::steady_clock::now().time_since_epoch().count())
            ^ g_counter.fetch_add(1);
        const std::string name = prefix + "-" + uint_to_string(salt & 0xffffffffffffULL, 36, 10, '0');
        const fs::path dir = path_from_utf8(temp_dir()) / path_from_utf8(name);
        std::error_code ec;
        // create_directory is false (no error) when it exists already: try another name.
        if (fs::create_directory(dir, ec) && !ec) {
            _path = path_to_utf8(dir);
            return;
        }
    }
}

TempDir::~TempDir()
{
    if (_path.empty())
        return;
    std::error_code ec;
    fs::remove_all(path_from_utf8(_path), ec);
}

std::string TempDir::file_path(const std::string &name) const
{
    return _path + "/" + name;
}

} // namespace util
} // namespace pv
