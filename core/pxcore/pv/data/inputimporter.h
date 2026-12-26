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
 * along with this program.  If not, write to the Free Software
 * Foundation, Inc., 51 Franklin St, Fifth Floor, Boston, MA  02110-1301 USA
 */

#ifndef DSVIEW_PV_DATA_INPUTIMPORTER_H
#define DSVIEW_PV_DATA_INPUTIMPORTER_H

#include <string>
#include "../util/value.h"
#include <vector>
#include <cstdint>
#include <stdint.h>

#include <limits>
#include <stdexcept>
#include <fstream>
#include "iooptions.h"
#include "../util/paths.h"
#include "../util/strutil.h"

namespace pv {

class SigSession;

namespace data {

struct ImportResult {
    bool ok = false;
    std::string error;
    std::string reason;
    uint64_t sampleRate = 0;
    uint64_t sampleLimit = 0;
};

struct CsvImportPlan {
    uint64_t sampleRate = 1;
    uint64_t sampleLimit = 1;
    uint64_t logicChannelCount = 0;
};

inline bool estimateDsViewCsvImportPlan(const std::string &fileName,
                                        CsvImportPlan &plan)
{
    std::ifstream file(pv::util::path_from_utf8(fileName), std::ios::binary);
    if (!file)
        return false;

    auto parse_natural_value = [](const std::string &text, uint64_t &value) -> bool {
        const std::string trimmed = pv::util::trim(text);
        if (trimmed.empty())
            return false;

        size_t pos = 0;
        while (pos < trimmed.size()) {
            const char ch = trimmed[pos];
            if ((ch >= '0' && ch <= '9') || ch == '.') {
                ++pos;
                continue;
            }
            break;
        }
        if (pos == 0)
            return false;

        double number = 0.0;
        const bool ok = pv::util::to_double(trimmed.substr(0, pos), number);
        if (!ok || number < 0.0)
            return false;

        const std::string unit = pv::util::trim(trimmed.substr(pos));
        double scale = 1.0;
        if (!unit.empty()) {
            const char prefix = unit[0];
            if (prefix == 'G')
                scale = 1e9;
            else if (prefix == 'M')
                scale = 1e6;
            else if (prefix == 'K' || prefix == 'k')
                scale = 1e3;
        }

        const double converted = number * scale;
        if (converted < 1.0)
            return false;
        value = static_cast<uint64_t>(converted + 0.5);
        return value != 0;
    };

    bool saw_header = false;
    bool saw_samplerate = false;
        std::string raw_line;
    while (std::getline(file, raw_line)) {
        const std::string line = pv::util::trim(raw_line);
        if (line.empty())
            continue;
        if (line[0] == ';') {
            const std::string body = pv::util::trim(line.substr(1));
            const std::string lower_body = pv::util::to_lower(body);
            if (pv::util::starts_with(lower_body, "sample rate:")) {
                saw_samplerate = parse_natural_value(
                    body.substr(std::string("Sample rate:").size()), plan.sampleRate);
            } else if (pv::util::starts_with(lower_body, "sample count:")) {
                (void)parse_natural_value(
                    body.substr(std::string("Sample count:").size()), plan.sampleLimit);
            }
            continue;
        }
        if (pv::util::starts_with(pv::util::to_lower(line), "time(s)")) {
            const std::vector<std::string> columns = pv::util::split(line, ',');
            if (columns.size() > 1)
                plan.logicChannelCount = static_cast<uint64_t>(columns.size() - 1);
            saw_header = true;
        }
        break;
    }

    return saw_header && saw_samplerate;
}

inline void applyDsViewCsvImportPlan(IoOptions &options,
                                     const CsvImportPlan &plan)
{
    if (plan.sampleRate > 0)
        options.set(std::string("samplerate"),
                    pv::util::Value(static_cast<uint64_t>(plan.sampleRate)));

    if (plan.logicChannelCount > 0) {
        if (plan.logicChannelCount > (std::numeric_limits<uint32_t>::max)())
            throw std::invalid_argument("Invalid CSV logic channel count");

        options.set(std::string("first_column"),
                    pv::util::Value(static_cast<uint32_t>(2)));
        options.set(std::string("logic_channels"),
                    pv::util::Value(static_cast<uint32_t>(plan.logicChannelCount)));
        options.set(std::string("dsview_cross_data"), pv::util::Value(true));
    }
}

inline bool parseVcdTimestampLine(const std::string &line, uint64_t &timestamp)
{
        const std::string trimmed = pv::util::trim(line);
    if (trimmed.empty() || trimmed[0] != '#')
        return false;
    size_t pos = 1;
    while (pos < trimmed.size() && trimmed[pos] >= '0' && trimmed[pos] <= '9')
        ++pos;
    if (pos == 1)
        return false;
    uint64_t parsed = 0;
    if (!pv::util::to_uint64(trimmed.substr(1, pos - 1), parsed))
        return false;

    timestamp = parsed;
    return true;
}

class InputImporter final {
public:
    static ImportResult importFile(SigSession &session,
                                   const std::string &formatId,
                                   const std::string &fileName,
                                   const IoOptions &options);
};

} // namespace data
} // namespace pv

#endif // DSVIEW_PV_DATA_INPUTIMPORTER_H
