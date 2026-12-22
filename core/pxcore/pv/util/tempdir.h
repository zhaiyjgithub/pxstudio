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

#ifndef PXCORE_UTIL_TEMPDIR_H
#define PXCORE_UTIL_TEMPDIR_H

#include <string>

namespace pv {
namespace util {

/*
 * A uniquely named directory under the system temporary directory, removed with its
 * contents when the object is destroyed (QTemporaryDir). `prefix` starts the name.
 * Not copyable.
 */
class TempDir
{
public:
    explicit TempDir(const std::string &prefix = "pxcore");
    ~TempDir();
    TempDir(const TempDir &) = delete;
    TempDir &operator=(const TempDir &) = delete;

    bool is_valid() const { return !_path.empty(); }
    // The directory (UTF-8, no trailing separator); empty when creating it failed.
    const std::string &path() const { return _path; }
    // path() + "/" + name.
    std::string file_path(const std::string &name) const;

private:
    std::string _path;
};

} // namespace util
} // namespace pv

#endif // PXCORE_UTIL_TEMPDIR_H
