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
#include <string>
#include "../pv/util/paths.h"
#include "../pv/util/strutil.h"
#include "golden_io.h"

using namespace pv::util;

BOOST_AUTO_TEST_SUITE(StrUtil)

namespace {

bool ascii(const std::string &s)
{
    for (unsigned char c : s)
        if (c >= 0x80)
            return false;
    return true;
}

std::string join_count(const std::vector<std::string> &parts)
{
    return join(parts, "|") + "#" + std::to_string(parts.size());
}

template <typename T, typename F>
std::string parsed(const std::string &input, F fn)
{
    T v{};
    return fn(input, v) ? std::to_string(v) : "FAIL";
}

} // namespace

// Each line of strutil_cases.txt is what the QString function gave; the replacement must agree.
BOOST_AUTO_TEST_CASE(matches_qstring)
{
    const auto rows = golden::read_cases("strutil_cases.txt");
    BOOST_REQUIRE(rows.size() > 500);
    size_t checked = 0;
    for (const auto &row : rows) {
        BOOST_REQUIRE_EQUAL(row.size(), 3u);
        const std::string &op = row[0], &in = row[1], &want = row[2];
        std::string got;
        bool known = true;
        if (op == "toInt") got = parsed<int>(in, [](const std::string &s, int &v) { return to_int(s, v); });
        else if (op == "toLongLong") got = parsed<int64_t>(in, [](const std::string &s, int64_t &v) { return to_int64(s, v); });
        else if (op == "toULongLong") got = parsed<uint64_t>(in, [](const std::string &s, uint64_t &v) { return to_uint64(s, v); });
        else if (op == "toUInt") got = parsed<unsigned>(in, [](const std::string &s, unsigned &v) { return to_uint(s, v); });
        else if (op == "toInt16") got = parsed<int>(in, [](const std::string &s, int &v) { return to_int(s, v, 16); });
        else if (op == "toULongLong16") got = parsed<uint64_t>(in, [](const std::string &s, uint64_t &v) { return to_uint64(s, v, 16); });
        else if (op == "toInt0") got = parsed<int>(in, [](const std::string &s, int &v) { return to_int(s, v, 0); });
        else if (op == "toDouble") {
            double d = 0;
            got = to_double(in, d) ? number(d, 'g', -1) : "FAIL";
        } else if (op.compare(0, 7, "number_") == 0 && op != "number_nan" && op != "number_inf" && op != "number_ninf") {
            double v = 0;
            BOOST_REQUIRE_MESSAGE(to_double(in, v), "case input " << in);
            if (op == "number_g") got = number(v);
            else if (op == "number_g_shortest") got = number(v, 'g', -1);
            else if (op == "number_f_shortest") got = number(v, 'f', -1);
            else if (op == "number_e_shortest") got = number(v, 'e', -1);
            else if (op == "number_f2") got = number(v, 'f', 2);
            else if (op == "number_f0") got = number(v, 'f', 0);
            else if (op == "number_e3") got = number(v, 'e', 3);
            else if (op == "number_g3") got = number(v, 'g', 3);
            else if (op == "number_g10") got = number(v, 'g', 10);
            else if (op == "number_G") got = number(v, 'G', 4);
            else known = false;
        } else if (op == "number_nan") got = number(std::nan(""));
        else if (op == "number_inf") got = number(INFINITY);
        else if (op == "number_ninf") got = number(-INFINITY);
        else if (op.compare(0, 4, "int_") == 0 || op.compare(0, 4, "arg_") == 0) {
            int64_t v = 0;
            BOOST_REQUIRE(to_int64(in, v));
            if (op == "int_dec") got = int_to_string(v);
            else if (op == "int_hex") got = int_to_string(v, 16);
            else if (op == "int_bin") got = int_to_string(v, 2);
            else if (op == "arg_w6_hex0") got = int_to_string(v, 16, 6, '0');
            else if (op == "arg_w6_dec_sp") got = int_to_string(v, 10, 6, ' ');
            else if (op == "arg_w6_dec0") got = int_to_string(v, 10, 6, '0');
            else if (op == "arg_w2_hex0") got = int_to_string(v, 16, 2, '0');
            else known = false;
        } else if (op.compare(0, 5, "uint_") == 0 || op.compare(0, 5, "uarg_") == 0) {
            uint64_t v = 0;
            BOOST_REQUIRE(to_uint64(in, v));
            if (op == "uint_dec") got = uint_to_string(v);
            else if (op == "uint_hex") got = uint_to_string(v, 16);
            else if (op == "uarg_w8_hex0") got = uint_to_string(v, 16, 8, '0');
            else known = false;
        } else if (op == "trimmed") got = trim(in);
        else if (op == "lower" || op == "upper") {
            // ASCII only by design (strutil.h); Qt also folds non-ASCII letters.
            if (!ascii(in))
                continue;
            got = op == "lower" ? to_lower(in) : to_upper(in);
        } else if (op == "split_comma_keep") got = join_count(split(in, ',', true));
        else if (op == "split_comma_skip") got = join_count(split(in, ',', false));
        else if (op == "split_dd_keep") got = join_count(split(in, "--", true));
        else if (op == "replace_a") got = replace_all(in, "a", "XY");
        else if (op == "replace_dot") got = replace_all(in, ".", "");
        else if (op == "starts_a") got = starts_with(in, "a") ? "1" : "0";
        else if (op == "ends_dsl") got = ends_with(in, ".dsl") ? "1" : "0";
        else if (op == "size") {
            // Qt counts UTF-16 units, utf8_length counts code points: same for the BMP.
            if (in.find("\xF0") != std::string::npos)
                continue;
            got = std::to_string(utf8_length(in));
        } else if (op == "suffix") got = suffix(in);
        else if (op == "completeBaseName") got = complete_base_name(in);
        else if (op == "fileName") got = file_name(in);
        else known = false;
        BOOST_REQUIRE_MESSAGE(known, "unknown case op " << op);
        BOOST_CHECK_MESSAGE(got == want, op << "(\"" << in << "\"): got \"" << got << "\", Qt gave \"" << want << "\"");
        checked++;
    }
    BOOST_CHECK(checked > 500);
}

BOOST_AUTO_TEST_CASE(format_printf)
{
    BOOST_CHECK_EQUAL(format("%d-%s-%.2f", 7, "x", 1.5), "7-x-1.50");
    BOOST_CHECK_EQUAL(format("%s", ""), "");
    BOOST_CHECK_EQUAL(format("%0200d", 1).size(), 200u);
}

BOOST_AUTO_TEST_CASE(split_edge_cases)
{
    BOOST_CHECK_EQUAL(split("", ',', true).size(), 1u);
    BOOST_CHECK_EQUAL(split("", ',', false).size(), 0u);
    BOOST_CHECK_EQUAL(join({"a", "b", "c"}, ", "), "a, b, c");
    BOOST_CHECK_EQUAL(join({}, ","), "");
}

BOOST_AUTO_TEST_CASE(utf8_length_counts_code_points)
{
    BOOST_CHECK_EQUAL(utf8_length(""), 0u);
    BOOST_CHECK_EQUAL(utf8_length("abc"), 3u);
    BOOST_CHECK_EQUAL(utf8_length("caf\xC3\xA9"), 4u);
    BOOST_CHECK_EQUAL(utf8_length("\xE4\xB8\xAD\xE6\x96\x87"), 2u);
}

BOOST_AUTO_TEST_CASE(from_hex_like_qbytearray)
{
    BOOST_CHECK_EQUAL(from_hex("34127856bc9af0de"), std::string("\x34\x12\x78\x56\xbc\x9a\xf0\xde"));
    BOOST_CHECK_EQUAL(from_hex("0080FF"), std::string("\x00\x80\xff", 3));
    BOOST_CHECK_EQUAL(from_hex("0 0-8x0"), std::string("\x00\x80", 2));
    BOOST_CHECK_EQUAL(from_hex("abc"), std::string("\xab"));
    BOOST_CHECK(from_hex("").empty());
}

BOOST_AUTO_TEST_CASE(arg_substitutes_like_qstring_arg)
{
    BOOST_CHECK_EQUAL(arg("%1 %2 %1", 5, "x"), "5 x 5");
    BOOST_CHECK_EQUAL(arg("%2 %1", "a", "b"), "b a");
    BOOST_CHECK_EQUAL(arg("%1 and %3", "a", "b"), "a and b");
    BOOST_CHECK_EQUAL(arg("%1 %2", "a"), "a %2");
    BOOST_CHECK_EQUAL(arg("%1", 0.1 + 0.2), "0.3");
    BOOST_CHECK_EQUAL(arg("%1", 1234567.891), "1.23457e+06");
    BOOST_CHECK_EQUAL(arg("%1/%2", uint64_t(18446744073709551615ull), int64_t(-3)),
                      "18446744073709551615/-3");
    BOOST_CHECK_EQUAL(arg("%1", "%2"), "%2");
    BOOST_CHECK_EQUAL(arg("100% done %1", "x"), "100% done x");
}

BOOST_AUTO_TEST_SUITE_END()
