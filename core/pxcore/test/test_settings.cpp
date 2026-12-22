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

#include <string>

#include "../pv/util/paths.h"
#include "../pv/util/settings.h"
#include "../pv/util/tempdir.h"

using namespace pv::util;

BOOST_AUTO_TEST_SUITE(SettingsStore)

BOOST_AUTO_TEST_CASE(memory_store_has_no_file)
{
    Settings s;
    BOOST_CHECK(s.file_name().empty());
    BOOST_CHECK(!s.contains("a/b"));
    BOOST_CHECK_EQUAL(s.value("a/b", Value(7)).to_int64(), 7);
    s.set_value("a/b", Value(true));
    BOOST_CHECK(s.value("a/b").to_bool());
    BOOST_CHECK(s.sync());
    s.remove("a/b");
    BOOST_CHECK(!s.contains("a/b"));
}

BOOST_AUTO_TEST_CASE(file_round_trip_keeps_keys_and_values)
{
    TempDir dir("pxcore-settings");
    BOOST_REQUIRE(dir.is_valid());
    const std::string path = dir.file_path("sub/cfg.ini");
    {
        Settings s(path);
        s.set_value("diskcache/enabled", Value(true));
        s.set_value("diskcache/ram_limit_gb", Value(uint64_t(4)));
        s.set_value("diskcache/spill_dir", Value("/tmp/a b\\c"));
        s.set_value("Application/protocalFormats", Value("uart=hex"));
        s.set_value("Application/note", Value("line1\nline2"));
        s.set_value("loose", Value(2.5));
        BOOST_CHECK(s.sync());
    }
    std::string text;
    BOOST_REQUIRE(read_file(path, text));
    BOOST_CHECK_EQUAL(text,
        "[General]\nloose=2.5\n\n"
        "[Application]\nnote=line1\\nline2\nprotocalFormats=uart=hex\n\n"
        "[diskcache]\nenabled=true\nram_limit_gb=4\nspill_dir=/tmp/a b\\\\c\n");
    Settings t(path);
    BOOST_CHECK(t.value("diskcache/enabled", Value(false)).to_bool());
    BOOST_CHECK_EQUAL(t.value("diskcache/ram_limit_gb").to_uint64(), 4u);
    BOOST_CHECK_EQUAL(t.value("diskcache/spill_dir").to_string(), "/tmp/a b\\c");
    BOOST_CHECK_EQUAL(t.value("Application/protocalFormats").to_string(), "uart=hex");
    BOOST_CHECK_EQUAL(t.value("Application/note").to_string(), "line1\nline2");
    BOOST_CHECK_EQUAL(t.value("loose").to_double(), 2.5);
    BOOST_CHECK_EQUAL(t.all_keys().size(), 6u);
}

BOOST_AUTO_TEST_CASE(untouched_store_writes_nothing)
{
    TempDir dir("pxcore-settings");
    BOOST_REQUIRE(dir.is_valid());
    const std::string path = dir.file_path("none.ini");
    {
        Settings s(path);
        BOOST_CHECK(s.value("x").to_string().empty());
    }
    BOOST_CHECK(!file_exists(path));
}

BOOST_AUTO_TEST_CASE(default_path_names_application)
{
    set_application_name("pxstudio-core");
    const std::string with_app = Settings::default_path();
    BOOST_CHECK(with_app.find("pxstudio-core") != std::string::npos);
    set_application_name("");
    BOOST_CHECK(Settings::default_path().find("pxstudio-core") == std::string::npos);
    BOOST_CHECK(Settings::default_path().find("nknown") != std::string::npos);
}

BOOST_AUTO_TEST_SUITE_END()
