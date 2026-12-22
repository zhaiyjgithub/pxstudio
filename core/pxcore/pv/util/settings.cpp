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
#include "settings.h"

#include <cstdlib>
#include <mutex>

#include "paths.h"

namespace pv {
namespace util {

namespace {

std::mutex g_name_mutex;
std::string g_app_name;

std::string env(const char *name)
{
    const char *v = std::getenv(name);
    return v ? std::string(v) : std::string();
}

// Backslash, CR and LF are escaped so a value stays on one line.
std::string escape(const std::string &s)
{
    std::string out;
    for (char c : s) {
        if (c == '\\')
            out += "\\\\";
        else if (c == '\n')
            out += "\\n";
        else if (c == '\r')
            out += "\\r";
        else
            out += c;
    }
    return out;
}

std::string unescape(const std::string &s)
{
    std::string out;
    for (size_t i = 0; i < s.size(); i++) {
        if (s[i] == '\\' && i + 1 < s.size()) {
            const char n = s[++i];
            out += n == 'n' ? '\n' : n == 'r' ? '\r' : n;
        } else {
            out += s[i];
        }
    }
    return out;
}

} // namespace

void set_application_name(const std::string &name)
{
    std::lock_guard<std::mutex> lock(g_name_mutex);
    g_app_name = name;
}

std::string application_name()
{
    std::lock_guard<std::mutex> lock(g_name_mutex);
    return g_app_name;
}

std::string Settings::default_path()
{
    const std::string app = application_name();
#if defined(_WIN32)
    std::string base = env("APPDATA");
    if (base.empty())
        base = home_dir() + "\\AppData\\Roaming";
    return base + "\\Unknown Organization\\" + (app.empty() ? "Unknown Organization" : app) + ".ini";
#elif defined(__APPLE__)
    return home_dir() + "/Library/Preferences/unknown-organization"
        + (app.empty() ? std::string() : "." + app) + ".ini";
#else
    std::string base = env("XDG_CONFIG_HOME");
    if (base.empty() || base[0] != '/')
        base = home_dir() + "/.config";
    return base + "/Unknown Organization/" + (app.empty() ? "Unknown Organization" : app) + ".conf";
#endif
}

Settings::Settings(const std::string &path) : _path(path)
{
    load();
}

Settings::~Settings()
{
    sync();
}

std::string Settings::full_key(const std::string &key) const
{
    std::string out;
    for (const std::string &g : _groups)
        out += g + "/";
    return out + key;
}

Value Settings::value(const std::string &key, const Value &def) const
{
    const auto it = _values.find(full_key(key));
    return it == _values.end() ? def : it->second;
}

void Settings::set_value(const std::string &k, const Value &v)
{
    const std::string key = full_key(k);
    auto it = _values.find(key);
    if (it != _values.end() && it->second == v)
        return;
    _values[key] = v;
    _dirty = true;
}

void Settings::remove(const std::string &key)
{
    if (_values.erase(full_key(key)))
        _dirty = true;
}

std::vector<std::string> Settings::all_keys() const
{
    std::vector<std::string> keys;
    for (const auto &kv : _values)
        keys.push_back(kv.first);
    return keys;
}

void Settings::load()
{
    std::string text;
    if (_path.empty() || !read_file(_path, text))
        return;
    std::string section;
    size_t pos = 0;
    while (pos <= text.size()) {
        size_t end = text.find('\n', pos);
        if (end == std::string::npos)
            end = text.size();
        std::string line = text.substr(pos, end - pos);
        pos = end + 1;
        if (!line.empty() && line.back() == '\r')
            line.pop_back();
        if (line.empty() || line[0] == ';' || line[0] == '#')
            continue;
        if (line[0] == '[' && line.back() == ']') {
            section = line.substr(1, line.size() - 2);
            if (section == "General")
                section.clear();
            continue;
        }
        const size_t eq = line.find('=');
        if (eq == std::string::npos)
            continue;
        const std::string name = line.substr(0, eq);
        const std::string key = section.empty() ? name : section + "/" + name;
        _values[key] = Value(unescape(line.substr(eq + 1)));
    }
}

bool Settings::sync()
{
    if (_path.empty() || !_dirty)
        return true;
    // Keys without a group go first, under [General]; "a/b/c" is group "a", name "b/c".
    std::map<std::string, std::string> groups;
    for (const auto &kv : _values) {
        const size_t slash = kv.first.find('/');
        const std::string group = slash == std::string::npos ? "General" : kv.first.substr(0, slash);
        const std::string name = slash == std::string::npos ? kv.first : kv.first.substr(slash + 1);
        groups[group] += name + "=" + escape(kv.second.to_string()) + "\n";
    }
    std::string text;
    auto general = groups.find("General");
    if (general != groups.end()) {
        text += "[General]\n" + general->second;
        groups.erase(general);
    }
    for (const auto &g : groups) {
        if (!text.empty())
            text += "\n";
        text += "[" + g.first + "]\n" + g.second;
    }
    const size_t cut = _path.find_last_of("/\\");
    if (cut != std::string::npos && cut > 0)
        make_dirs(_path.substr(0, cut));
    if (!write_file(_path, text))
        return false;
    _dirty = false;
    return true;
}

} // namespace util
} // namespace pv
