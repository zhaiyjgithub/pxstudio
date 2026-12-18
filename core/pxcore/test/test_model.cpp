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

#include <set>
#include <string>

#include "../pv/model/color.h"
#include "../pv/model/dial.h"
#include "../pv/model/measure.h"

using namespace pv::model;

BOOST_AUTO_TEST_SUITE(ModelColorTest)

BOOST_AUTO_TEST_CASE(rgba_packs_channels_and_round_trips_hex)
{
    const Rgba c = rgba(0x12, 0x34, 0x56);
    BOOST_CHECK_EQUAL(c, 0x123456FFu);
    BOOST_CHECK_EQUAL(rgba_red(c), 0x12);
    BOOST_CHECK_EQUAL(rgba_green(c), 0x34);
    BOOST_CHECK_EQUAL(rgba_blue(c), 0x56);
    BOOST_CHECK_EQUAL(rgba_alpha(c), 0xFF);

    char buf[10];
    rgba_to_string(c, buf);
    BOOST_CHECK_EQUAL(std::string(buf), "#123456");
    rgba_to_string(rgba(1, 2, 3, 4), buf);
    BOOST_CHECK_EQUAL(std::string(buf), "#01020304");

    Rgba out = 0;
    BOOST_CHECK(rgba_from_string("#abcdef", out));
    BOOST_CHECK_EQUAL(out, 0xABCDEFFFu);
    BOOST_CHECK(rgba_from_string("#ABCDEF80", out));
    BOOST_CHECK_EQUAL(out, 0xABCDEF80u);
    BOOST_CHECK(!rgba_from_string("abcdef", out));
    BOOST_CHECK(!rgba_from_string("#abcde", out));
    BOOST_CHECK(!rgba_from_string("#abcdeg", out));
}

BOOST_AUTO_TEST_SUITE_END()

BOOST_AUTO_TEST_SUITE(ModelDialTest)

BOOST_AUTO_TEST_CASE(dial_steps_and_formats_volts_per_div)
{
    const std::vector<uint64_t> values = {10, 20, 50, 100, 200, 500, 1000, 2000};
    Dial dial(values.size(), 1000, values, {"mV", "V", "kV"}, false);

    BOOST_CHECK(dial.isMin());
    BOOST_CHECK_EQUAL(dial.get_min(), 10u);
    BOOST_CHECK_EQUAL(dial.get_max(), 2000u);

    BOOST_CHECK(dial.set_value(500));
    BOOST_CHECK_EQUAL(dial.get_sel(), 5u);
    BOOST_CHECK_EQUAL(dial.display_text().toStdString(), "500mV/div");

    BOOST_CHECK(!dial.set_value(300));
    BOOST_CHECK_EQUAL(dial.get_value(), 500u);

    dial.set_sel(7);
    BOOST_CHECK(dial.isMax());
    BOOST_CHECK_EQUAL(dial.display_text().toStdString(), "2V/div");

    dial.set_factor(1000);
    BOOST_CHECK_EQUAL(dial.display_text().toStdString(), "2kV/div");
}

BOOST_AUTO_TEST_SUITE_END()

BOOST_AUTO_TEST_SUITE(ModelMeasureFormatTest)

// Expected strings are those of the PXTOOL ruler (view::Ruler), which the
// model functions replace.
BOOST_AUTO_TEST_CASE(real_time_matches_ruler_format)
{
    BOOST_CHECK_EQUAL(format_real_time(1, 1000000).toStdString(), "+1\xCE\xBCs");
    BOOST_CHECK_EQUAL(format_real_time(1500, 1000000).toStdString(), "+1.5ms");
    BOOST_CHECK_EQUAL(format_real_time(250, 1000000).toStdString(), "+250\xCE\xBCs");
    BOOST_CHECK_EQUAL(format_real_time(3, 1000000000).toStdString(), "+3ns");
    BOOST_CHECK_EQUAL(format_real_time(0, 1000000).toStdString(), "0");
    BOOST_CHECK_EQUAL(format_real_time(5, 0).toStdString(), UnknownStr);
}

BOOST_AUTO_TEST_CASE(time_uses_si_prefix_and_precision)
{
    BOOST_CHECK_EQUAL(format_time(0.0025, 4, 2).toStdString(), "+2.50ms");
    BOOST_CHECK_EQUAL(format_time(-0.0025, 4, 1).toStdString(), "-2.5ms");
    BOOST_CHECK_EQUAL(format_time(2.0, 5, 0).toStdString(), "+2s");
}

BOOST_AUTO_TEST_CASE(freq_matches_ruler_format)
{
    BOOST_CHECK_EQUAL(format_freq(0.001).toStdString(), "1.00KHz");
    BOOST_CHECK_EQUAL(format_freq(0.5).toStdString(), "2.00Hz");
    BOOST_CHECK_EQUAL(format_real_freq(4, 1000000).toStdString(), "250.00KHz");
    BOOST_CHECK_EQUAL(format_freq(0).toStdString(), UnknownStr);
    BOOST_CHECK_EQUAL(format_freq(-1).toStdString(), UnknownStr);
}

BOOST_AUTO_TEST_CASE(pulse_values_and_text)
{
    LogicPulse p;
    p.valid = true;
    p.period_valid = true;
    p.start = 100;
    p.mid = 130;
    p.end = 200;
    p.samplerate = 1000000;

    BOOST_CHECK_EQUAL(p.width_samples(), 30u);
    BOOST_CHECK_EQUAL(p.period_samples(), 100u);
    BOOST_CHECK_CLOSE(p.width_seconds(), 30e-6, 1e-9);
    BOOST_CHECK_CLOSE(p.period_seconds(), 100e-6, 1e-9);
    BOOST_CHECK_CLOSE(p.frequency_hz(), 10000.0, 1e-9);
    BOOST_CHECK_CLOSE(p.duty_percent(), 30.0, 1e-9);

    BOOST_CHECK_EQUAL(pulse_measure_text(p, "width").toStdString(), "+30\xCE\xBCs");
    BOOST_CHECK_EQUAL(pulse_measure_text(p, "period").toStdString(), "+100\xCE\xBCs");
    BOOST_CHECK_EQUAL(pulse_measure_text(p, "frequency").toStdString(), "10.00KHz");
    BOOST_CHECK_EQUAL(pulse_measure_text(p, "duty").toStdString(), "30.00%");

    p.period_valid = false;
    BOOST_CHECK_EQUAL(p.frequency_hz(), 0.0);
    BOOST_CHECK_EQUAL(pulse_measure_text(p, "period").toStdString(), UnknownStr);
    BOOST_CHECK_EQUAL(pulse_measure_text(p, "width").toStdString(), "+30\xCE\xBCs");

    p.valid = false;
    BOOST_CHECK_EQUAL(pulse_measure_text(p, "width").toStdString(), UnknownStr);
}

BOOST_AUTO_TEST_SUITE_END()
