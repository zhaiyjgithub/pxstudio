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
#include "../pv/data/spectrumstack.h"
#include "../pv/model/lissajoustrace.h"
#include "../pv/model/spectrumtrace.h"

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

BOOST_AUTO_TEST_SUITE(FunctionsFftTest)

using pv::data::fft_window;
using pv::data::fft_vmax;
using pv::data::fft_to_db;
using pv::data::reduce_columns;

BOOST_AUTO_TEST_CASE(windows_have_their_known_shape)
{
    const uint64_t n = 1024;
    // Rectangle (and an unknown id) is 1 everywhere.
    for (uint64_t i : {0, 1, 500, 1023}) {
        BOOST_CHECK_EQUAL(fft_window(i, n, 0), 1.0);
        BOOST_CHECK_EQUAL(fft_window(i, n, 99), 1.0);
    }
    // Hann: 0 at both ends (PXTOOL's pi is 3.1415), 1 in the middle.
    BOOST_CHECK_SMALL(fft_window(0, n, 1), 1e-9);
    BOOST_CHECK_SMALL(fft_window(n - 1, n, 1), 1e-6);
    BOOST_CHECK_CLOSE(fft_window(512, n, 1), 1.0, 0.01);
    // Hamming ends at 0.08, Blackman at 0.0069, flat-top is 1 - 1.93 + ... at the ends.
    BOOST_CHECK_CLOSE(fft_window(0, n, 2), 0.08, 1e-6);
    BOOST_CHECK_CLOSE(fft_window(0, n, 3), 0.42659 - 0.49656 + 0.076849, 1e-6);
    BOOST_CHECK_CLOSE(fft_window(512, n, 3), 1.0, 0.1);
    BOOST_CHECK_CLOSE(fft_window(0, n, 4), 1 - 1.93 + 1.29 - 0.388 + 0.028, 1e-6);
    BOOST_CHECK(fft_window(512, n, 4) > 4.0);
    // A single sample has no shape.
    BOOST_CHECK_EQUAL(fft_window(0, 1, 1), 1.0);
}

BOOST_AUTO_TEST_CASE(reduce_columns_keeps_peaks_and_skips_dc)
{
    std::vector<double> bins(513, 0.001);
    bins[0] = 5.0;     // DC
    bins[200] = 2.0;   // the peak
    // 513 bins into 100 columns of 5.13 bins: the peak survives in one column.
    auto cols = reduce_columns(bins, 0, 513.0 / 100, 100, false);
    BOOST_REQUIRE_EQUAL(cols.size(), 100u);
    int peaks = 0;
    for (size_t c = 0; c < cols.size(); c++) {
        if (cols[c].max == 2.0) {
            peaks++;
            BOOST_CHECK_EQUAL(c, (size_t)(200 / 5.13));
        }
        BOOST_CHECK(cols[c].min <= cols[c].max);
    }
    BOOST_CHECK_EQUAL(peaks, 1);
    // DC is in column 0 unless it is ignored.
    BOOST_CHECK_EQUAL(cols[0].max, 5.0);
    cols = reduce_columns(bins, 0, 513.0 / 100, 100, true);
    BOOST_CHECK_EQUAL(cols[0].max, 0.001);
    // One bin per column from bin 0 with DC ignored: column 0 has no bin.
    cols = reduce_columns(bins, 0, 1, 4, true);
    BOOST_CHECK(std::isnan(cols[0].min) && std::isnan(cols[0].max));
    BOOST_CHECK_EQUAL(cols[1].max, 0.001);
}

BOOST_AUTO_TEST_CASE(reduce_columns_zoomed_in_and_out_of_range)
{
    std::vector<double> bins = {0, 1, 2, 3, 4, 5, 6, 7};
    // Zoomed in: a column is narrower than a bin, and shows the bin it is in.
    auto cols = reduce_columns(bins, 2.0, 0.25, 8, false);
    for (int c = 0; c < 4; c++)
        BOOST_CHECK_EQUAL(cols[c].max, 2.0);
    BOOST_CHECK_EQUAL(cols[4].max, 3.0);
    // A fractional start.
    cols = reduce_columns(bins, 2.5, 1.0, 2, false);
    BOOST_CHECK_EQUAL(cols[0].min, 3.0);
    BOOST_CHECK_EQUAL(cols[0].max, 3.0);
    BOOST_CHECK_EQUAL(cols[1].max, 4.0);
    // Columns of two bins share them out: [2.5, 4.5) is bins 3 and 4.
    cols = reduce_columns(bins, 2.5, 2.0, 2, false);
    BOOST_CHECK_EQUAL(cols[0].min, 3.0);
    BOOST_CHECK_EQUAL(cols[0].max, 4.0);
    BOOST_CHECK_EQUAL(cols[1].min, 5.0);
    // Columns past the last bin are empty; none or bad input gives empty columns.
    cols = reduce_columns(bins, 6.0, 1.0, 4, false);
    BOOST_CHECK_EQUAL(cols[0].max, 6.0);
    BOOST_CHECK_EQUAL(cols[1].max, 7.0);
    BOOST_CHECK(std::isnan(cols[2].max) && std::isnan(cols[3].max));
    cols = reduce_columns({}, 0, 1.0, 3, false);
    BOOST_CHECK(cols.size() == 3 && std::isnan(cols[0].max));
    cols = reduce_columns(bins, 0, 0.0, 3, false);
    BOOST_CHECK(std::isnan(cols[0].max));
    BOOST_CHECK(reduce_columns(bins, 0, 1.0, 0, false).empty());
}

BOOST_AUTO_TEST_CASE(vmax_and_dbv_follow_pxtool)
{
    // 500 mV per division over 10 divisions, probe x1: a 2.5 V amplitude.
    BOOST_CHECK_CLOSE(fft_vmax(500, 1, 10), 2.5, 1e-9);
    BOOST_CHECK_CLOSE(fft_vmax(500, 10, 10), 25.0, 1e-9);
    // dBV is 20 log10 of the magnitude.
    BOOST_CHECK_CLOSE(fft_to_db(1.0, -100), 0.0, 1e-9);
    BOOST_CHECK_CLOSE(fft_to_db(0.1, -100), -20.0, 1e-9);
    // Below the floor 10^(vmin/20) the value is the floor; so are zero and NaN.
    BOOST_CHECK_EQUAL(fft_to_db(1e-9, -100), -100.0);
    BOOST_CHECK_EQUAL(fft_to_db(0.0, -100), -100.0);
    BOOST_CHECK_EQUAL(fft_to_db(NAN, -100), -100.0);
    // At the floor exactly: the floor.
    BOOST_CHECK_CLOSE(fft_to_db(1e-5, -100), -100.0, 1e-6);
}

BOOST_AUTO_TEST_CASE(zoom_pan_and_scale_stay_inside_the_spectrum)
{
    using namespace pv::model;
    double scale = 1, offset = 0;
    // At full width a zoom out does nothing.
    spectrum_zoom(scale, offset, -1, 0.5, 1024);
    BOOST_CHECK_EQUAL(scale, 1.0);
    BOOST_CHECK_EQUAL(offset, 0.0);
    // Zooming in around the middle keeps the middle (3/2 per step).
    spectrum_zoom(scale, offset, 1, 0.5, 1024);
    BOOST_CHECK_CLOSE(scale, 2.0 / 3.0, 1e-9);
    BOOST_CHECK_CLOSE(offset, 1.0 / 6.0, 1e-9);
    // Zooming around the left edge keeps the left edge.
    scale = 1; offset = 0;
    spectrum_zoom(scale, offset, 2, 0.0, 1024);
    BOOST_CHECK_CLOSE(scale, 4.0 / 9.0, 1e-9);
    BOOST_CHECK_SMALL(offset, 1e-12);
    // The narrowest view is about 100 bins.
    for (int i = 0; i < 40; i++)
        spectrum_zoom(scale, offset, 1, 0.5, 1024);
    BOOST_CHECK_CLOSE(scale, 100.0 / 1024, 1e-9);
    BOOST_CHECK(offset >= 0 && offset <= 1 - scale);
    // Panning clamps on both sides.
    spectrum_pan(scale, offset, 1000);
    BOOST_CHECK_CLOSE(offset, 1 - scale, 1e-9);
    spectrum_pan(scale, offset, -1000);
    BOOST_CHECK_EQUAL(offset, 0.0);
    spectrum_pan(scale, offset, 2);
    BOOST_CHECK_CLOSE(offset, 2 * scale, 1e-9);
    // Setting the scale clamps it and pulls the offset back inside.
    offset = 1 - scale;
    spectrum_set_scale(scale, offset, 0.5, 1024);
    BOOST_CHECK_EQUAL(scale, 0.5);
    BOOST_CHECK_CLOSE(offset, 0.5, 1e-9);
    spectrum_set_scale(scale, offset, 7.0, 1024);
    BOOST_CHECK_EQUAL(scale, 1.0);
    BOOST_CHECK_EQUAL(offset, 0.0);
    spectrum_set_scale(scale, offset, 0.0, 1024);
    BOOST_CHECK_CLOSE(scale, 100.0 / 1024, 1e-9);
    // Short spectra cannot zoom.
    scale = 1; offset = 0;
    spectrum_zoom(scale, offset, 3, 0.5, 64);
    BOOST_CHECK_EQUAL(scale, 1.0);
}

BOOST_AUTO_TEST_CASE(a_new_stack_is_empty_and_resets_its_length)
{
    pv::data::SpectrumStack stack(nullptr, 0);
    BOOST_CHECK_EQUAL(stack.get_sample_num(), 0u);
    BOOST_CHECK_EQUAL(stack.get_windows_index(), 0);
    BOOST_CHECK(!stack.has_spectrum());
    std::vector<double> out;
    BOOST_CHECK(!stack.read_bins(0, 10, out));
    // Length and back to 0 (the old plan is released), twice over.
    stack.set_sample_num(1024);
    stack.set_sample_num(2048);
    BOOST_CHECK_EQUAL(stack.get_sample_num(), 2048u);
    stack.set_sample_num(0);
    BOOST_CHECK_EQUAL(stack.get_sample_num(), 0u);
    // Nothing to calculate for length 0 (no session needed).
    stack.calc_fft();
    BOOST_CHECK(!stack.has_spectrum());
}

BOOST_AUTO_TEST_SUITE_END()

BOOST_AUTO_TEST_SUITE(FunctionsXyTest)

BOOST_AUTO_TEST_CASE(decimation_keeps_everything_below_the_cap)
{
    using pv::model::decimate_xy;
    BOOST_CHECK_EQUAL(decimate_xy(0, 100), 1u);
    BOOST_CHECK_EQUAL(decimate_xy(100, 100), 1u);
    BOOST_CHECK_EQUAL(decimate_xy(99, 100), 1u);
    BOOST_CHECK_EQUAL(decimate_xy(100, 0), 100u);
}

BOOST_AUTO_TEST_CASE(decimation_spaces_evenly_above_the_cap)
{
    using pv::model::decimate_xy;
    BOOST_CHECK_EQUAL(decimate_xy(101, 100), 2u);
    BOOST_CHECK_EQUAL(decimate_xy(1000, 100), 10u);
    for (uint64_t count : {101u, 999u, 1000u, 4097u, 1000003u}) {
        const uint64_t step = decimate_xy(count, 100);
        BOOST_CHECK_LE((count + step - 1) / step, 100u);
        // The largest allowed step count: one step less would exceed the cap.
        if (step > 1)
            BOOST_CHECK_GT((count + step - 2) / (step - 1), 100u);
    }
}

BOOST_AUTO_TEST_CASE(percent_is_clamped_and_has_a_minimum)
{
    using namespace pv::model;
    BOOST_CHECK_EQUAL(lissajous_percent_min(0), 100);
    BOOST_CHECK_EQUAL(lissajous_percent_min(16 * 1024), 100);
    BOOST_CHECK_EQUAL(lissajous_percent_min(32 * 1024), 50);
    BOOST_CHECK_EQUAL(lissajous_percent_min(100 * 1024), 16);
    BOOST_CHECK_EQUAL(lissajous_percent_min(1ull << 40), 1);
    BOOST_CHECK_EQUAL(lissajous_clamp_percent(0, 16), 16);
    BOOST_CHECK_EQUAL(lissajous_clamp_percent(50, 16), 50);
    BOOST_CHECK_EQUAL(lissajous_clamp_percent(500, 16), 100);
    BOOST_CHECK_EQUAL(lissajous_sample_count(1000, 50), 500u);
    BOOST_CHECK_EQUAL(lissajous_sample_count(1000, 100), 1000u);
    BOOST_CHECK_EQUAL(lissajous_sample_count(1000, 0), 10u);
}

BOOST_AUTO_TEST_SUITE_END()
