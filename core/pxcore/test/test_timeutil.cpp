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
#include "../pv/util/timeutil.h"
#include "../pv/util/value.h"
#include "../pv/util/color.h"
#include "golden_io.h"

using namespace pv::util;

BOOST_AUTO_TEST_SUITE(TimeUtil)

// QDateTime::toString on fixed UTC instants, for the patterns pxcore used.
BOOST_AUTO_TEST_CASE(matches_qdatetime)
{
    const auto rows = golden::read_cases("timeutil_cases.txt");
    BOOST_REQUIRE(rows.size() > 50);
    for (const auto &row : rows) {
        BOOST_REQUIRE_EQUAL(row.size(), 3u);
        const int64_t ms = std::stoll(row[1]);
        const std::string got = row[0] == "ISODateWithMs" ? format_iso_utc_ms(ms) : format_time(ms, row[0], true);
        BOOST_CHECK_MESSAGE(got == row[2], row[0] << " @ " << ms << ": got " << got << ", Qt gave " << row[2]);
    }
}

BOOST_AUTO_TEST_CASE(now_and_stopwatch)
{
    const int64_t a = now_ms_since_epoch();
    BOOST_CHECK(a > 1700000000000LL);   // after November 2023
    Stopwatch sw;
    BOOST_CHECK_EQUAL(sw.elapsed_ms(), 0);
    sw.start();
    BOOST_CHECK(sw.is_running());
    BOOST_CHECK(sw.elapsed_ms() >= 0);
    // The local-time log prefix has the hh:mm:ss.zzz shape.
    const std::string t = format_log_time(a);
    BOOST_CHECK_EQUAL(t.size(), 12u);
    BOOST_CHECK(t[2] == ':' && t[5] == ':' && t[8] == '.');
}

BOOST_AUTO_TEST_SUITE_END()

BOOST_AUTO_TEST_SUITE(ValueAndColor)

BOOST_AUTO_TEST_CASE(value_conversions)
{
    BOOST_CHECK(!Value().is_valid());
    BOOST_CHECK(Value(true).is_bool());
    BOOST_CHECK(Value(uint8_t(7)).type() == Value::Type::UInt8);
    BOOST_CHECK(Value(int16_t(-7)).type() == Value::Type::Int16);
    BOOST_CHECK(Value(uint64_t(9)).type() == Value::Type::UInt64);
    BOOST_CHECK_EQUAL(Value(int32_t(-5)).to_int64(), -5);
    BOOST_CHECK_EQUAL(Value(2.5).to_string(), "2.5");
    BOOST_CHECK_EQUAL(Value(uint32_t(42)).to_string(), "42");
    bool ok = true;
    BOOST_CHECK_EQUAL(Value("12").to_int64(&ok), 12);
    BOOST_CHECK(ok);
    BOOST_CHECK_EQUAL(Value("x").to_int64(&ok), 0);
    BOOST_CHECK(!ok);
    BOOST_CHECK_EQUAL(Value().to_double(&ok), 0.0);
    BOOST_CHECK(!ok);
    BOOST_CHECK(Value("true").to_bool());
    BOOST_CHECK(!Value("false").to_bool());
    BOOST_CHECK(Value(int32_t(3)) == Value(int32_t(3)));
    BOOST_CHECK(Value(int32_t(3)) != Value(int64_t(3)));
}

BOOST_AUTO_TEST_CASE(rgba_text)
{
    Rgba c;
    BOOST_CHECK(Rgba::from_text("#20ff40", c));
    BOOST_CHECK_EQUAL(c.to_u32(), 0x20ff40ffu);
    BOOST_CHECK_EQUAL(c.to_rgb_text(), "#20ff40");
    BOOST_CHECK(Rgba::from_text("#11223344", c));
    BOOST_CHECK_EQUAL(c.to_rgba_text(), "#11223344");
    BOOST_CHECK(!Rgba::from_text("default", c));
    BOOST_CHECK(!Rgba::from_text("#12345", c));
    BOOST_CHECK(!Rgba::from_text("#12345g", c));
    BOOST_CHECK(!Rgba::from_text("#+12345", c));
}

BOOST_AUTO_TEST_SUITE_END()
