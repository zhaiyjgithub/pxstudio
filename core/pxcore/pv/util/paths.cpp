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

#include "paths.h"

#include <cstdlib>
#include <fstream>
#include <mutex>
#include <system_error>

namespace fs = std::filesystem;

namespace pv {
namespace util {

namespace {

std::mutex g_exe_mutex;
std::string g_exe_dir;

std::string env(const char *name)
{
    const char *v = std::getenv(name);
    return v ? std::string(v) : std::string();
}

} // namespace

fs::path path_from_utf8(const std::string &utf8)
{
    return fs::u8path(utf8);
}

std::string path_to_utf8(const fs::path &p)
{
    const auto u = p.u8string();
    return std::string(u.begin(), u.end());
}

std::string temp_dir()
{
    std::error_code ec;
    fs::path p = fs::temp_directory_path(ec);
    if (ec)
        return ".";
    std::string s = path_to_utf8(p);
    while (s.size() > 1 && (s.back() == '/' || s.back() == '\\'))
        s.pop_back();
    return s;
}

std::string home_dir()
{
#ifdef _WIN32
    std::string h = env("USERPROFILE");
#else
    std::string h = env("HOME");
#endif
    return h.empty() ? std::string(".") : h;
}

std::string app_data_dir(const std::string &app_name)
{
#if defined(_WIN32)
    std::string base = env("APPDATA");
    if (base.empty())
        base = home_dir() + "\\AppData\\Roaming";
    return base + "\\" + app_name;
#elif defined(__APPLE__)
    return home_dir() + "/Library/Application Support/" + app_name;
#else
    const std::string xdg = env("XDG_DATA_HOME");
    if (!xdg.empty() && xdg[0] == '/')
        return xdg + "/" + app_name;
    return home_dir() + "/.local/share/" + app_name;
#endif
}

void set_executable_dir(const std::string &dir)
{
    std::lock_guard<std::mutex> lock(g_exe_mutex);
    g_exe_dir = dir;
    while (g_exe_dir.size() > 1 && (g_exe_dir.back() == '/' || g_exe_dir.back() == '\\'))
        g_exe_dir.pop_back();
}

std::string executable_dir()
{
    {
        std::lock_guard<std::mutex> lock(g_exe_mutex);
        if (!g_exe_dir.empty())
            return g_exe_dir;
    }
    std::error_code ec;
    const fs::path cwd = fs::current_path(ec);
    return ec ? std::string(".") : path_to_utf8(cwd);
}

std::string file_name(const std::string &path)
{
    const size_t at = path.find_last_of("/\\");
    return at == std::string::npos ? path : path.substr(at + 1);
}

std::string suffix(const std::string &path)
{
    const std::string name = file_name(path);
    const size_t dot = name.rfind('.');
    return dot == std::string::npos ? std::string() : name.substr(dot + 1);
}

std::string complete_base_name(const std::string &path)
{
    const std::string name = file_name(path);
    const size_t dot = name.rfind('.');
    return dot == std::string::npos ? name : name.substr(0, dot);
}

bool read_file(const std::string &path, std::string &out)
{
    std::ifstream in(path_from_utf8(path), std::ios::binary);
    if (!in)
        return false;
    out.assign(std::istreambuf_iterator<char>(in), std::istreambuf_iterator<char>());
    return !in.bad();
}

bool write_file(const std::string &path, const std::string &data)
{
    std::ofstream out(path_from_utf8(path), std::ios::binary | std::ios::trunc);
    if (!out)
        return false;
    out.write(data.data(), static_cast<std::streamsize>(data.size()));
    out.flush();
    return static_cast<bool>(out);
}

std::string absolute_path(const std::string &path)
{
    std::error_code ec;
    fs::path p = fs::absolute(path_from_utf8(path), ec);
    if (ec)
        p = path_from_utf8(path);
    std::string s = path_to_utf8(p.lexically_normal());
    while (s.size() > 1 && (s.back() == '/' || s.back() == '\\'))
        s.pop_back();
    return s;
}

uint64_t file_size(const std::string &path)
{
    std::error_code ec;
    const auto size = fs::file_size(path_from_utf8(path), ec);
    return ec ? 0 : static_cast<uint64_t>(size);
}

bool file_exists(const std::string &path)
{
    std::error_code ec;
    return fs::exists(path_from_utf8(path), ec);
}

bool is_regular_file(const std::string &path)
{
    std::error_code ec;
    return fs::is_regular_file(path_from_utf8(path), ec);
}

bool is_directory(const std::string &path)
{
    std::error_code ec;
    return fs::is_directory(path_from_utf8(path), ec);
}

bool remove_file(const std::string &path)
{
    std::error_code ec;
    fs::remove(path_from_utf8(path), ec);
    return !fs::exists(path_from_utf8(path), ec);
}

bool make_dirs(const std::string &path)
{
    std::error_code ec;
    fs::create_directories(path_from_utf8(path), ec);
    return fs::is_directory(path_from_utf8(path), ec);
}

} // namespace util
} // namespace pv
