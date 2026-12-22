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

#ifndef PXCORE_UTIL_PATHS_H
#define PXCORE_UTIL_PATHS_H

#include <cstdint>
#include <filesystem>
#include <string>

/*
 * Paths and whole-file I/O on std::filesystem. Strings that name paths are UTF-8; the
 * helpers convert at the boundary so Windows, whose narrow paths are not UTF-8, opens
 * the file the user named.
 */
namespace pv {
namespace util {

std::filesystem::path path_from_utf8(const std::string &utf8);
std::string path_to_utf8(const std::filesystem::path &p);

// QDir::tempPath: the system temporary directory (UTF-8, no trailing separator).
std::string temp_dir();
// QDir::homePath: $HOME (USERPROFILE on Windows), or "." when unset.
std::string home_dir();

/*
 * The writable per-user data folder of the application (QStandardPaths
 * AppDataLocation), from environment variables only:
 *   macOS    $HOME/Library/Application Support/<app>
 *   Linux    $XDG_DATA_HOME/<app>, else $HOME/.local/share/<app>
 *   Windows  %APPDATA%\<app>
 * The folder is not created.
 */
std::string app_data_dir(const std::string &app_name);

/*
 * The folder holding the executable (QCoreApplication::applicationDirPath). The host
 * sets it once at start-up; until then (and when set to an empty string) it is the
 * current directory.
 */
void set_executable_dir(const std::string &dir);
std::string executable_dir();

// QFileInfo pieces of a path string: the last component, the text after its last dot
// ("" when none), and the last component without that suffix.
std::string file_name(const std::string &path);
std::string suffix(const std::string &path);
std::string complete_base_name(const std::string &path);

// The whole file as bytes. Returns false when it cannot be opened or read.
bool read_file(const std::string &path, std::string &out);
// Writes (truncating) the whole file. Returns false on any failure.
bool write_file(const std::string &path, const std::string &data);
// QFileInfo::absoluteFilePath: relative paths are made absolute with the current
// directory, then "." and ".." components are removed. No trailing separator.
std::string absolute_path(const std::string &path);

// QFileInfo::size: the size in bytes, 0 when the file does not exist.
uint64_t file_size(const std::string &path);

bool file_exists(const std::string &path);
bool is_regular_file(const std::string &path);
bool is_directory(const std::string &path);
// Removes a file; true when it is gone afterwards (also when it never existed).
bool remove_file(const std::string &path);
// mkdir -p; true when the directory exists afterwards.
bool make_dirs(const std::string &path);

} // namespace util
} // namespace pv

#endif // PXCORE_UTIL_PATHS_H
