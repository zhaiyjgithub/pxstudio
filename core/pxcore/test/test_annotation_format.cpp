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
#include <cstring>
#include <libsigrokdecode.h>
#include "../pv/data/decode/annotation.h"
#include "../pv/data/decode/decoderstatus.h"
#include "../pv/dsvdef.h"

namespace {

struct AnnotationFixture {
    DecoderStatus status;
    char text_number[16] = "Data = {$}";
    char text_plain[16] = "Plain 41";
    char *with_number[2] = {text_number, nullptr};
    char *plain[2] = {text_plain, nullptr};

    pv::data::decode::Annotation make(char **lines, const char *number)
    {
        srd_proto_data_annotation pda;
        std::memset(&pda, 0, sizeof(pda));
        pda.ann_class = 0;
        pda.ann_type = 0;
        pda.ann_text = lines;
        std::strncpy(pda.str_number_hex, number, sizeof(pda.str_number_hex) - 1);
        srd_proto_data pd;
        std::memset(&pd, 0, sizeof(pd));
        pd.start_sample = 10;
        pd.end_sample = 20;
        pd.data = &pda;
        return pv::data::decode::Annotation(&pd, &status);
    }
};

} // namespace

BOOST_AUTO_TEST_SUITE(AnnotationFormatTest)

// The format the protocol list uses (DecoderStatus::m_format) reaches the
// text of a numeric annotation through its `{$}`; text without one is left
// as the decoder wrote it.
BOOST_FIXTURE_TEST_CASE(format_changes_the_number_in_the_text, AnnotationFixture)
{
    pv::data::decode::Annotation ann = make(with_number, "41");
    BOOST_REQUIRE(status.m_bNumeric);
    status.m_format = DecoderDataFormat::hex;
    BOOST_CHECK_EQUAL(ann.annotations().at(0).toStdString(), "Data = 41");
    status.m_format = DecoderDataFormat::dec;
    BOOST_CHECK_EQUAL(ann.annotations().at(0).toStdString(), "Data = 65");
    status.m_format = DecoderDataFormat::bin;
    BOOST_CHECK_EQUAL(ann.annotations().at(0).toStdString(), "Data = 01000001");
    status.m_format = DecoderDataFormat::oct;
    BOOST_CHECK_EQUAL(ann.annotations().at(0).toStdString(), "Data = 101");
    status.m_format = DecoderDataFormat::ascii;
    BOOST_CHECK_EQUAL(ann.annotations().at(0).toStdString(), "Data = A");
    status.m_format = DecoderDataFormat::hex;
    BOOST_CHECK_EQUAL(ann.annotations().at(0).toStdString(), "Data = 41");
}

BOOST_FIXTURE_TEST_CASE(text_without_a_number_slot_keeps_its_text, AnnotationFixture)
{
    pv::data::decode::Annotation ann = make(plain, "41");
    status.m_format = DecoderDataFormat::dec;
    BOOST_CHECK_EQUAL(ann.annotations().at(0).toStdString(), "Plain 41");
    status.m_format = DecoderDataFormat::bin;
    BOOST_CHECK_EQUAL(ann.annotations().at(0).toStdString(), "Plain 41");
}

BOOST_AUTO_TEST_SUITE_END()
