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
#include <cmath>
#include <set>
#include <string>
#include "../pv/util/json.h"
#include "golden_io.h"

using pv::util::Json;
using pv::util::json_array;
using pv::util::json_bool;
using pv::util::json_contains;
using pv::util::json_double;
using pv::util::json_int;
using pv::util::json_member;
using pv::util::json_object;
using pv::util::json_string;

BOOST_AUTO_TEST_SUITE(JsonGolden)

namespace {

// Qt accepts these although they are not JSON; parse() refuses them (see json.h).
const std::set<std::string> kQtLenient = {
    "err_dot_only", "err_trailing_dot", "err_control_in_string", "err_bad_escape",
    "strings_lone_surrogate",
};

} // namespace

// Every text of the corpus: the dumps equal what QJsonDocument::toJson wrote, byte for byte.
BOOST_AUTO_TEST_CASE(corpus_matches_qt)
{
    const auto rows = golden::read_cases("json_cases.txt");
    BOOST_REQUIRE(rows.size() > 50);
    int compared = 0, refused = 0;
    for (const auto &row : rows) {
        BOOST_REQUIRE_EQUAL(row.size(), 4u);
        const std::string &name = row[0], &input = row[1], &compact = row[2], &indented = row[3];
        if (input == "<built>")
            continue;
        Json j;
        std::string error;
        const bool parsed = pv::util::parse(input, j, &error);
        if (kQtLenient.count(name)) {
            BOOST_CHECK_MESSAGE(!parsed, name << ": strict parser accepted it");
            continue;
        }
        if (compact == "ERR") {
            BOOST_CHECK_MESSAGE(!parsed, name << ": Qt refused it, parse() accepted it");
            refused++;
            continue;
        }
        BOOST_REQUIRE_MESSAGE(parsed, name << ": " << error);
        BOOST_CHECK_MESSAGE(pv::util::dump_compact(j) == compact, name << ": compact differs\n  got  "
                            << pv::util::dump_compact(j) << "\n  want " << compact);
        BOOST_CHECK_MESSAGE(pv::util::dump_indented(j) == indented, name << ": indented differs\n  got  "
                            << pv::util::dump_indented(j) << "\n  want " << indented);
        // Reading Qt's own output and writing it again changes nothing.
        Json again;
        BOOST_REQUIRE_MESSAGE(pv::util::parse(indented, again, &error), name << ": " << error);
        BOOST_CHECK_MESSAGE(pv::util::dump_indented(again) == indented, name << ": round trip differs");
        BOOST_CHECK_MESSAGE(pv::util::dump_compact(again) == compact, name << ": compact round trip differs");
        compared++;
    }
    BOOST_CHECK(compared > 30);
    BOOST_CHECK(refused > 10);
}

// Values a JSON text cannot hold are built through the API, as the generator built them.
BOOST_AUTO_TEST_CASE(built_values_match_qt)
{
    const auto rows = golden::read_cases("json_cases.txt");
    std::string non_finite, int_types, big_unsigned;
    std::string non_finite_i, int_types_i, big_unsigned_i;
    for (const auto &row : rows) {
        if (row[0] == "built_nonfinite") { non_finite = row[2]; non_finite_i = row[3]; }
        if (row[0] == "built_int_types") { int_types = row[2]; int_types_i = row[3]; }
        if (row[0] == "built_quint64_max") { big_unsigned = row[2]; big_unsigned_i = row[3]; }
    }
    BOOST_REQUIRE(!non_finite.empty() && !int_types.empty() && !big_unsigned.empty());

    Json a = Json::array({std::nan(""), INFINITY, -INFINITY});
    BOOST_CHECK_EQUAL(pv::util::dump_compact(a), non_finite);
    BOOST_CHECK_EQUAL(pv::util::dump_indented(a), non_finite_i);

    Json b = Json::array({5, int64_t(-5), int64_t(9007199254740993LL), 5.0, 1.5});
    BOOST_CHECK_EQUAL(pv::util::dump_compact(b), int_types);
    BOOST_CHECK_EQUAL(pv::util::dump_indented(b), int_types_i);

    // QJsonValue(double(UINT64_MAX)) and a uint64 above INT64_MAX both print as the double.
    Json c = Json::array({static_cast<double>(UINT64_MAX), static_cast<double>(INT64_MAX)});
    BOOST_CHECK_EQUAL(pv::util::dump_compact(c), big_unsigned);
    BOOST_CHECK_EQUAL(pv::util::dump_indented(c), big_unsigned_i);
    Json d = Json::array({UINT64_MAX, static_cast<uint64_t>(INT64_MAX) + 1});
    BOOST_CHECK_EQUAL(pv::util::dump_compact(d), big_unsigned);
}

// Keys come out sorted whatever order they were inserted in.
BOOST_AUTO_TEST_CASE(keys_sorted_utf16)
{
    Json j = Json::object();
    j["z"] = 1;
    j["a"] = 2;
    j["\xEF\xBF\xBF"] = 3;          // U+FFFF
    j["\xF0\x9F\x98\x80"] = 4;      // U+1F600, UTF-16 D83D DE00: before U+FFFF there
    BOOST_CHECK_EQUAL(pv::util::dump_compact(j),
                      "{\"a\":2,\"z\":1,\"\xF0\x9F\x98\x80\":4,\"\xEF\xBF\xBF\":3}");
}

BOOST_AUTO_TEST_CASE(lone_surrogate_is_escaped)
{
    // WTF-8 bytes of U+D800, as a UTF-16 string holding one lone surrogate writes it.
    Json j = Json::array({std::string("\xED\xA0\x80"), std::string("a\x01" "b")});
    BOOST_CHECK_EQUAL(pv::util::dump_compact(j), "[\"\\ud800\",\"a\\u0001b\"]");
}

BOOST_AUTO_TEST_CASE(parse_failure_leaves_output)
{
    Json keep = Json::array({1});
    std::string error;
    BOOST_CHECK(!pv::util::parse("{", keep, &error));
    BOOST_CHECK(!error.empty());
    BOOST_CHECK_EQUAL(pv::util::dump_compact(keep), "[1]");
}

BOOST_AUTO_TEST_CASE(accessors_match_qjsonvalue)
{
    // Values measured on the Qt build (QJsonValue::toInt/toDouble/toBool/toString).
    BOOST_CHECK_EQUAL(json_int(Json(1.5), 99), 99);
    BOOST_CHECK_EQUAL(json_int(Json(3e10), 99), 99);
    BOOST_CHECK_EQUAL(json_int(Json(-2.0), 99), -2);
    BOOST_CHECK_EQUAL(json_int(Json(7), 99), 7);
    BOOST_CHECK_EQUAL(json_int(Json(2147483648.0), 99), 99);
    BOOST_CHECK_EQUAL(json_int(Json(-0.9), 99), 99);
    BOOST_CHECK_EQUAL(json_int(Json("5"), 99), 99);
    BOOST_CHECK_EQUAL(json_int(Json(true), 99), 99);
    BOOST_CHECK_EQUAL(json_int(Json(), 99), 99);
    BOOST_CHECK_EQUAL(json_double(Json(1.5)), 1.5);
    BOOST_CHECK_EQUAL(json_double(Json("5")), 0.0);
    BOOST_CHECK_EQUAL(json_double(Json(true)), 0.0);
    BOOST_CHECK(json_bool(Json(true)));
    BOOST_CHECK(!json_bool(Json(1)));
    BOOST_CHECK_EQUAL(json_string(Json("5")), "5");
    BOOST_CHECK_EQUAL(json_string(Json(5)), "");
    Json obj = Json::object();
    obj["a"] = 1;
    BOOST_CHECK(json_contains(obj, "a"));
    BOOST_CHECK(!json_contains(obj, "zz"));
    BOOST_CHECK_EQUAL(json_int(json_member(obj, "zz")), 0);
    BOOST_CHECK_EQUAL(json_int(json_member(obj, "a")), 1);
    BOOST_CHECK(json_array(Json(1)).empty());
    BOOST_CHECK(json_object(Json(1)).empty());
    BOOST_CHECK(json_member(Json::array(), "a").is_null());
}

BOOST_AUTO_TEST_SUITE_END()
