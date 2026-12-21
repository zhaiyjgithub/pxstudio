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
#include <vector>
#include "../pv/data/mathstack.h"

using pv::data::MathStack;

BOOST_AUTO_TEST_SUITE(FunctionsMathTest)

BOOST_AUTO_TEST_CASE(apply_covers_the_four_operations)
{
    BOOST_CHECK_EQUAL(MathStack::apply(MathStack::MATH_ADD, 1.5, 2.0), 3.5);
    BOOST_CHECK_EQUAL(MathStack::apply(MathStack::MATH_SUB, 1.5, 2.0), -0.5);
    BOOST_CHECK_EQUAL(MathStack::apply(MathStack::MATH_MUL, 1.5, 2.0), 3.0);
    BOOST_CHECK_EQUAL(MathStack::apply(MathStack::MATH_DIV, 3.0, 2.0), 1.5);
}

BOOST_AUTO_TEST_CASE(apply_divides_by_zero_as_a_double_does)
{
    BOOST_CHECK(std::isinf(MathStack::apply(MathStack::MATH_DIV, 1.0, 0.0)));
    BOOST_CHECK(std::isnan(MathStack::apply(MathStack::MATH_DIV, 0.0, 0.0)));
}

BOOST_AUTO_TEST_CASE(select_range_clamps_to_the_data)
{
    const std::vector<double> src = {0, 1, 2, 3, 4, 5, 6, 7, 8, 9};
    std::vector<double> out;

    MathStack::select_range(src, 10, 2, 3, 1, out);
    BOOST_CHECK((out == std::vector<double>{2, 3, 4}));

    // Past the end of the data: cut short.
    MathStack::select_range(src, 10, 8, 100, 1, out);
    BOOST_CHECK((out == std::vector<double>{8, 9}));

    // Only `avail` samples are valid, whatever the buffer holds.
    MathStack::select_range(src, 4, 2, 100, 1, out);
    BOOST_CHECK((out == std::vector<double>{2, 3}));

    // `avail` larger than the buffer is cut to the buffer.
    MathStack::select_range(src, 1000, 9, 100, 1, out);
    BOOST_CHECK((out == std::vector<double>{9}));

    // Nothing at or past the end, nothing for a zero stride.
    MathStack::select_range(src, 10, 10, 5, 1, out);
    BOOST_CHECK(out.empty());
    MathStack::select_range(src, 10, 0, 5, 0, out);
    BOOST_CHECK(out.empty());
    MathStack::select_range(src, 0, 0, 5, 1, out);
    BOOST_CHECK(out.empty());
    MathStack::select_range(src, 10, 0, 0, 1, out);
    BOOST_CHECK(out.empty());
}

BOOST_AUTO_TEST_CASE(select_range_strides)
{
    const std::vector<double> src = {0, 1, 2, 3, 4, 5, 6, 7, 8, 9};
    std::vector<double> out;
    MathStack::select_range(src, 10, 1, 8, 3, out);
    BOOST_CHECK((out == std::vector<double>{1, 4, 7}));
    // A stride wider than the range reads its first value.
    MathStack::select_range(src, 10, 5, 2, 100, out);
    BOOST_CHECK((out == std::vector<double>{5}));
    // A huge count does not overflow.
    MathStack::select_range(src, 10, 3, UINT64_MAX, 2, out);
    BOOST_CHECK((out == std::vector<double>{3, 5, 7, 9}));
}

BOOST_AUTO_TEST_SUITE_END()
