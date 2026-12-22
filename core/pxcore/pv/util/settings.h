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
#ifndef PXCORE_UTIL_SETTINGS_H
#define PXCORE_UTIL_SETTINGS_H

#include <map>
#include <string>
#include <vector>

#include "value.h"

namespace pv {
namespace util {

// The application name that picks the default settings file (what QCoreApplication's
// applicationName was: the bridge sets it to its executable name, "pxstudio-core").
// Empty until set.
void set_application_name(const std::string &name);
std::string application_name();

// A small key/value store that replaces QSettings. Keys are "group/name" or "name";
// values are util::Value (reads from a file give strings, which convert as QVariant
// did). The base build wrote its settings to a plist (macOS), an ini (Linux) or the
// registry (Windows) named after the empty organisation and the application name;
// this store writes the same keys to a plain INI file at the same logical place:
//   macOS    ~/Library/Preferences/unknown-organization[.<app>].ini
//   Linux    $XDG_CONFIG_HOME or ~/.config /Unknown Organization/<app>.conf
//   Windows  %APPDATA%\Unknown Organization\<app>.ini
// (a missing <app> gives "unknown-organization" / "Unknown Organization" alone).
// Nothing is read from other applications' preferences. An empty path keeps the store
// in memory only. sync() runs on destruction, as QSettings did.
class Settings
{
public:
    // The default file for application_name().
    static std::string default_path();

    // In-memory store.
    Settings() = default;
    // File backed store; loads the file when it exists.
    explicit Settings(const std::string &path);
    ~Settings();
    Settings(const Settings &) = delete;
    Settings &operator=(const Settings &) = delete;

    // Opens default_path().
    static Settings open_default() { return Settings(default_path()); }

    const std::string &file_name() const { return _path; }

    // QSettings::beginGroup/endGroup: keys passed to the calls below get "group/" in
    // front while a group is open (groups nest).
    void begin_group(const std::string &group) { _groups.push_back(group); }
    void end_group()
    {
        if (!_groups.empty())
            _groups.pop_back();
    }

    bool contains(const std::string &key) const { return _values.count(full_key(key)) != 0; }
    Value value(const std::string &key, const Value &def = Value()) const;
    void set_value(const std::string &key, const Value &v);
    void remove(const std::string &key);
    // Every key, without any open group prefix.
    std::vector<std::string> all_keys() const;

    // Re-reads nothing; writes the file when anything changed. False on a write error.
    bool sync();

private:
    void load();
    std::string full_key(const std::string &key) const;

    std::string _path;
    std::map<std::string, Value> _values;
    std::vector<std::string> _groups;
    bool _dirty = false;
};

} // namespace util
} // namespace pv

#endif // PXCORE_UTIL_SETTINGS_H
