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


#include "decoderid.h"

#include <algorithm>
#include <ctype.h>
#include <libsigrokdecode.h>

namespace pv {
namespace data {
namespace decode {

static std::string strip_layer_prefix(const std::string &id)
{
    size_t i = 0;
    while (i < id.size() && isdigit((unsigned char)id[i]))
        i++;
    if (i > 0 && i < id.size() && id[i] == ':')
        return id.substr(i + 1);
    return id;
}

static bool has_c_suffix(const std::string &id)
{
    return id.size() > 2 && id.compare(id.size() - 2, 2, "_c") == 0;
}

std::string resolve_decoder_id(const std::string &saved_id,
                               const std::function<bool(const std::string &)> &exists)
{
    if (saved_id.empty())
        return std::string();

    if (exists(saved_id))
        return saved_id;

    const std::string base = strip_layer_prefix(saved_id);
    if (base.empty())
        return std::string();

    if (!has_c_suffix(base)) {
        const std::string c_id = base + "_c";
        if (exists(c_id))
            return c_id;
    }

    // PXTOOL's Python ids used '-' where the C ports use '_' ("can-fd" -> "can_fd_c").
    std::string underscored = base;
    std::replace(underscored.begin(), underscored.end(), '-', '_');
    if (underscored != base) {
        if (!has_c_suffix(underscored)) {
            const std::string c_id = underscored + "_c";
            if (exists(c_id))
                return c_id;
        }
        if (exists(underscored))
            return underscored;
    }

    if (base != saved_id && exists(base))
        return base;

    return std::string();
}

std::string key_with_saved_id(const std::string &title_id,
                              const std::string &resolved_id,
                              const std::string &saved_id)
{
    if (saved_id.empty() || saved_id == resolved_id)
        return title_id;
    if (title_id.compare(0, resolved_id.size(), resolved_id) != 0)
        return title_id;
    return saved_id + title_id.substr(resolved_id.size());
}

const char *legacy_channel_id(const std::string &resolved_id, const char *channel_id)
{
    if (channel_id == NULL)
        return NULL;
    if (resolved_id == "uart_c" && std::string(channel_id) == "rx")
        return "rxtx";
    return NULL;
}

std::string resolve_decoder_id(const std::string &saved_id)
{
    return resolve_decoder_id(saved_id, [](const std::string &id) {
        return srd_decoder_get_by_id(id.c_str()) != NULL;
    });
}

srd_decoder *find_decoder_by_saved_id(const std::string &saved_id)
{
    const std::string id = resolve_decoder_id(saved_id);
    if (id.empty())
        return NULL;
    return srd_decoder_get_by_id(id.c_str());
}

} // namespace decode
} // namespace data
} // namespace pv
