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
#include <boost/test/unit_test.hpp>
#include <cstdlib>
#include <string>
#include "../pv/util/paths.h"
#include "../pv/util/tempdir.h"

using namespace pv::util;

BOOST_AUTO_TEST_SUITE(Paths)

BOOST_AUTO_TEST_CASE(tempdir_created_and_removed)
{
    std::string kept;
    {
        TempDir dir("pxcore-test");
        BOOST_REQUIRE(dir.is_valid());
        kept = dir.path();
        BOOST_CHECK(is_directory(kept));
        BOOST_CHECK(file_name(kept).compare(0, 12, "pxcore-test-") == 0);
        BOOST_CHECK(write_file(dir.file_path("a.bin"), std::string("x\0y", 3)));
        BOOST_CHECK(make_dirs(dir.file_path("sub/deeper")));
        BOOST_CHECK(write_file(dir.file_path("sub/deeper/b.txt"), "b"));
        std::string back;
        BOOST_CHECK(read_file(dir.file_path("a.bin"), back));
        BOOST_CHECK_EQUAL(back, std::string("x\0y", 3));
        TempDir other("pxcore-test");
        BOOST_CHECK(other.path() != dir.path());
    }
    BOOST_CHECK(!file_exists(kept));
}

BOOST_AUTO_TEST_CASE(utf8_names_round_trip)
{
    TempDir dir;
    BOOST_REQUIRE(dir.is_valid());
    const std::string name = dir.file_path("\xE4\xB8\xAD\xE6\x96\x87-caf\xC3\xA9.txt");
    BOOST_CHECK(write_file(name, "hi"));
    BOOST_CHECK(is_regular_file(name));
    std::string back;
    BOOST_CHECK(read_file(name, back));
    BOOST_CHECK_EQUAL(back, "hi");
    BOOST_CHECK(remove_file(name));
    BOOST_CHECK(!file_exists(name));
    BOOST_CHECK(remove_file(name));   // already gone is fine
    BOOST_CHECK(!read_file(name, back));
}

BOOST_AUTO_TEST_CASE(file_name_pieces)
{
    BOOST_CHECK_EQUAL(file_name("/a/b/c.tar.gz"), "c.tar.gz");
    BOOST_CHECK_EQUAL(suffix("/a/b/c.tar.gz"), "gz");
    BOOST_CHECK_EQUAL(complete_base_name("/a/b/c.tar.gz"), "c.tar");
    BOOST_CHECK_EQUAL(suffix("/a.d/b"), "");
    BOOST_CHECK_EQUAL(complete_base_name("noext"), "noext");
}

BOOST_AUTO_TEST_CASE(app_data_dir_rule)
{
    const std::string home = home_dir();
    const std::string dir = app_data_dir("PXStudio");
#if defined(__APPLE__)
    BOOST_CHECK_EQUAL(dir, home + "/Library/Application Support/PXStudio");
#elif defined(_WIN32)
    BOOST_CHECK(dir.size() > 9 && dir.substr(dir.size() - 9) == "\\PXStudio");
#else
    const char *xdg = std::getenv("XDG_DATA_HOME");
    if (xdg && xdg[0] == '/')
        BOOST_CHECK_EQUAL(dir, std::string(xdg) + "/PXStudio");
    else
        BOOST_CHECK_EQUAL(dir, home + "/.local/share/PXStudio");
#endif
}

BOOST_AUTO_TEST_CASE(executable_dir_default_and_set)
{
    // Before it is set, the current directory.
    set_executable_dir("");
    BOOST_CHECK(!executable_dir().empty());
    set_executable_dir("/opt/pxstudio/bin/");
    BOOST_CHECK_EQUAL(executable_dir(), "/opt/pxstudio/bin");
    set_executable_dir("");
    BOOST_CHECK(executable_dir() != "/opt/pxstudio/bin");
    BOOST_CHECK(!temp_dir().empty());
    BOOST_CHECK(is_directory(temp_dir()));
}

BOOST_AUTO_TEST_SUITE_END()
