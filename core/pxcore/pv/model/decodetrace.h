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

#ifndef PXCORE_PV_MODEL_DECODETRACE_H
#define PXCORE_PV_MODEL_DECODETRACE_H

#include <stdint.h>

#include "trace.h"

namespace pv {

class SigSession;

namespace data {
class DecoderStack;
}

namespace model {

/** A protocol decoder stack shown as a trace; owns its DecoderStack. */
class DecodeTrace : public Trace
{
public:
    DecodeTrace(SigSession *session, data::DecoderStack *decoder_stack, int index);
    ~DecodeTrace() override;

    bool enabled() override { return true; }
    int rows_size() override;

    inline data::DecoderStack* decoder() { return _decoder_stack; }
    inline SigSession* get_session() const { return _session; }

    /** Called when a capture frame ends: clamps the decode region to the data. */
    void frame_ended();
    int get_progress();
    void* get_key_handel();

    /**
     * Commits the options set on the stack's decoders (replaces the Qt
     * options dialog). Returns true if anything changed and every required
     * channel is mapped; `missing_channels` reports the latter.
     */
    bool apply_options(bool *missing_channels = nullptr);

    uint64_t decode_start() const { return _decode_start; }
    uint64_t decode_end() const { return _decode_end; }

    /** Keys of the cursors bounding the decode region; 0 = capture start/end. */
    void set_cursor_range(uint64_t cursor1, uint64_t cursor2);
    uint64_t cursor1() const { return _decode_cursor1; }
    uint64_t cursor2() const { return _decode_cursor2; }

private:
    SigSession *_session;
    data::DecoderStack *_decoder_stack;
    uint64_t _decode_start;
    uint64_t _decode_end;
    uint64_t _decode_cursor1;
    uint64_t _decode_cursor2;
};

} // namespace model
} // namespace pv

#endif
