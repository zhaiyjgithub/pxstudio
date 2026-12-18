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

#include "../pv/data/decode/decoderid.h"

using pv::data::decode::resolve_decoder_id;

namespace {

// The ids PXStudio loads: C ports only, plus one stacked decoder.
const std::set<std::string> kLoaded = {
    "i2c_c", "uart_c", "spi_c", "spiflash_c", "onewire_link_c", "can_c",
};

std::string resolve(const std::string &id)
{
    return resolve_decoder_id(id, [](const std::string &v) { return kLoaded.count(v) > 0; });
}

} // namespace

BOOST_AUTO_TEST_SUITE(LegacyDecoderIdTest)

// PXTOOL's Python set had "i2c", "0:i2c" and "1:i2c" (all logic-level I2C,
// differing in layering); a session file stores whichever one was used.
BOOST_AUTO_TEST_CASE(python_ids_and_layer_prefixes_map_to_c_ports)
{
    BOOST_CHECK_EQUAL(resolve("i2c"), "i2c_c");
    BOOST_CHECK_EQUAL(resolve("0:i2c"), "i2c_c");
    BOOST_CHECK_EQUAL(resolve("1:i2c"), "i2c_c");
    BOOST_CHECK_EQUAL(resolve("0:uart"), "uart_c");
    BOOST_CHECK_EQUAL(resolve("1:spi"), "spi_c");
    BOOST_CHECK_EQUAL(resolve("spiflash"), "spiflash_c");
    BOOST_CHECK_EQUAL(resolve("onewire_link"), "onewire_link_c");
}

BOOST_AUTO_TEST_CASE(current_ids_resolve_to_themselves)
{
    BOOST_CHECK_EQUAL(resolve("i2c_c"), "i2c_c");
    BOOST_CHECK_EQUAL(resolve("can_c"), "can_c");
}

BOOST_AUTO_TEST_CASE(unknown_and_malformed_ids_do_not_resolve)
{
    BOOST_CHECK_EQUAL(resolve(""), "");
    BOOST_CHECK_EQUAL(resolve("nosuch"), "");
    BOOST_CHECK_EQUAL(resolve("0:nosuch"), "");
    BOOST_CHECK_EQUAL(resolve("0:"), "");
    BOOST_CHECK_EQUAL(resolve(":i2c"), "");
    BOOST_CHECK_EQUAL(resolve("x:i2c"), "");
    // A "_c" id that is not loaded must not grow a second suffix.
    BOOST_CHECK_EQUAL(resolve("lin_c"), "");
}

BOOST_AUTO_TEST_SUITE_END()
