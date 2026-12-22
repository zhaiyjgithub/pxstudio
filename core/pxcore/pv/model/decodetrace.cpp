/*
 * This file is part of the PXTOOL project.
 * PXTOOL is based on PulseView.
 *
 * Copyright (C) 2012 Joel Holdsworth <joel@airwebreathe.org.uk>
 * Copyright (C) 2013 DreamSourceLab <support@dreamsourcelab.com>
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

#include <string>
#include <cstdint>
#include "decodetrace.h"

#include <assert.h>
#include <libsigrokdecode.h>

#include "../data/decode/decoder.h"
#include "../data/decode/row.h"
#include "../data/decoderstack.h"
#include "../dsvdef.h"
#include "../sigsession.h"

namespace pv {
namespace model {

namespace {
const Rgba DecodeColours[4] = {
    rgba(0xEF, 0x29, 0x29),  // Red
    rgba(0xFC, 0xE9, 0x4F),  // Yellow
    rgba(0x8A, 0xE2, 0x34),  // Green
    rgba(0x72, 0x9F, 0xCF),  // Blue
};
}

DecodeTrace::DecodeTrace(SigSession *session, data::DecoderStack *decoder_stack, int index)
    : Trace(std::string(decoder_stack->stack().front()->decoder()->name), index,
            SR_CHANNEL_DECODER),
      _session(session), _decoder_stack(decoder_stack), _decode_start(0),
      _decode_end(INT64_MAX), _decode_cursor1(0), _decode_cursor2(0)
{
    assert(decoder_stack);
    _colour = DecodeColours[index % countof(DecodeColours)];
}

DecodeTrace::~DecodeTrace()
{
    DESTROY_OBJECT(_decoder_stack);
}

int DecodeTrace::rows_size()
{
    int size = 0;

    for (auto dec : _decoder_stack->stack()) {
        if (dec->shown()) {
            auto rows = _decoder_stack->get_rows_gshow();
            for (auto i = rows.begin(); i != rows.end(); i++) {
                pv::data::decode::Row _row = (*i).first;
                if (_row.decoder() == dec->decoder() &&
                    _decoder_stack->has_annotations((*i).first) && (*i).second)
                    size++;
            }
        } else {
            size++;
        }
    }
    return size == 0 ? 1 : size;
}

void DecodeTrace::frame_ended()
{
    const uint64_t last_samples = _session->cur_samplelimits() - 1;

    if (_decode_start > last_samples) {
        _decode_start = 0;
        _decode_cursor1 = 0;
    }

    if (_decode_cursor2 == 0 || _decode_end > last_samples) {
        _decode_end = last_samples;
        _decode_cursor2 = 0;
    }

    decoder()->frame_ended();

    for (auto dec : _decoder_stack->stack()) {
        dec->set_decode_region(_decode_start, _decode_end);
        dec->commit();
    }
}

int DecodeTrace::get_progress()
{
    return _decoder_stack->get_progress();
}

void* DecodeTrace::get_key_handel()
{
    return _decoder_stack->get_key_handel();
}

bool DecodeTrace::apply_options(bool *missing_channels)
{
    bool ret = false;

    for (auto dec : _decoder_stack->stack()) {
        if (dec->commit() || _decoder_stack->options_changed()) {
            _decoder_stack->set_options_changed(true);
            _decode_start = dec->decode_start();
            _decode_end = dec->decode_end();
            ret = true;
        }
    }

    const bool missing = !_decoder_stack->check_required_probes();
    if (missing_channels)
        *missing_channels = missing;
    return ret && !missing;
}

void DecodeTrace::set_cursor_range(uint64_t cursor1, uint64_t cursor2)
{
    _decode_cursor1 = cursor1;
    _decode_cursor2 = cursor2;
}

} // namespace model
} // namespace pv
