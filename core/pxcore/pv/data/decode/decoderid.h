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


#ifndef PXCORE_PV_DATA_DECODE_DECODERID_H
#define PXCORE_PV_DATA_DECODE_DECODERID_H

#include <functional>
#include <string>

struct srd_decoder;

namespace pv {
namespace data {
namespace decode {

/**
 * Maps a decoder id stored in a session file to a decoder that exists now.
 *
 * PXTOOL saved the libsigrokdecode id verbatim and looked it up by exact
 * match (ProtocolDock::get_protocol_index_by_id). Its Python decoders used
 * ids such as "i2c", plus layered variants "0:i2c" and "1:i2c" that all
 * decode the same logic-level protocol. PXStudio ships only the C ports,
 * whose ids carry a "_c" suffix ("i2c_c").
 *
 * Resolution order:
 *   1. the id itself, if a decoder with that id exists ("i2c_c");
 *   2. the id without a leading "<digits>:" layer prefix, plus "_c"
 *      ("0:i2c" -> "i2c_c", "i2c" -> "i2c_c");
 *   3. the bare id without the prefix, if it exists.
 *
 * Returns the resolved id, or an empty string when nothing matches.
 * `exists` reports whether a decoder id is loaded.
 */
std::string resolve_decoder_id(const std::string &saved_id,
                               const std::function<bool(const std::string &)> &exists);

/** resolve_decoder_id() against the decoders loaded in libsigrokdecode. */
std::string resolve_decoder_id(const std::string &saved_id);

/** The loaded decoder for a saved id, or NULL. */
srd_decoder *find_decoder_by_saved_id(const std::string &saved_id);

} // namespace decode
} // namespace data
} // namespace pv

#endif
