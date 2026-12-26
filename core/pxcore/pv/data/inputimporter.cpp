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

#include <string>
#include <vector>
#include <unordered_map>
#include <cstdint>
#include "inputimporter.h"


#include <glib.h>

#include "../log.h"
#include "../sigsession.h"
#include "../util/paths.h"
#include "../util/strutil.h"
#include "../util/value.h"
#include <algorithm>
#include <fstream>
#include <iterator>
extern "C" {
#include "libsigrok-internal.h"
}

namespace pv {
namespace data {

namespace {

constexpr int64_t kChunkSize = 512 * 1024;

struct ImportPlan {
    int workMode = LOGIC;
    uint64_t sampleRate = 1;
    uint64_t sampleLimit = 1;
    bool preserveHeaderSampleLimit = false;
};

sr_dev_inst *cloneImportedDevice(const sr_dev_inst *source)
{
    if (!source)
        return nullptr;

    sr_dev_inst *clone = static_cast<sr_dev_inst *>(g_malloc0(sizeof(sr_dev_inst)));
    clone->mode = source->mode;
    clone->status = source->status;
    clone->dev_type = source->dev_type;
    clone->source_kind = source->source_kind;
    clone->index = source->index;
    clone->handle = reinterpret_cast<ds_device_handle>(clone);

    if (source->name)
        clone->name = g_strdup(source->name);
    if (source->path)
        clone->path = g_strdup(source->path);
    if (source->vendor)
        clone->vendor = g_strdup(source->vendor);
    if (source->version)
        clone->version = g_strdup(source->version);

    std::unordered_map<const sr_channel *, sr_channel *> channelMap;
    for (const GSList *l = source->channels; l; l = l->next) {
        const sr_channel *srcChannel = static_cast<const sr_channel *>(l->data);
        sr_channel *dstChannel = sr_channel_new(clone, srcChannel->index,
            srcChannel->type, srcChannel->enabled, srcChannel->name);
        if (!dstChannel)
            continue;

        dstChannel->bits = srcChannel->bits;
        dstChannel->vdiv = srcChannel->vdiv;
        dstChannel->vfactor = srcChannel->vfactor;
        dstChannel->offset = srcChannel->offset;
        dstChannel->zero_offset = srcChannel->zero_offset;
        dstChannel->hw_offset = srcChannel->hw_offset;
        dstChannel->vpos_trans = srcChannel->vpos_trans;
        dstChannel->coupling = srcChannel->coupling;
        dstChannel->trig_value = srcChannel->trig_value;
        dstChannel->comb_diff_top = srcChannel->comb_diff_top;
        dstChannel->comb_diff_bom = srcChannel->comb_diff_bom;
        dstChannel->comb_comp = srcChannel->comb_comp;
        dstChannel->digi_fgain = srcChannel->digi_fgain;
        dstChannel->cali_fgain0 = srcChannel->cali_fgain0;
        dstChannel->cali_fgain1 = srcChannel->cali_fgain1;
        dstChannel->cali_fgain2 = srcChannel->cali_fgain2;
        dstChannel->cali_fgain3 = srcChannel->cali_fgain3;
        dstChannel->cali_comb_fgain0 = srcChannel->cali_comb_fgain0;
        dstChannel->cali_comb_fgain1 = srcChannel->cali_comb_fgain1;
        dstChannel->cali_comb_fgain2 = srcChannel->cali_comb_fgain2;
        dstChannel->cali_comb_fgain3 = srcChannel->cali_comb_fgain3;
        dstChannel->map_default = srcChannel->map_default;
        dstChannel->map_unit = srcChannel->map_unit ? g_strdup(srcChannel->map_unit) : nullptr;
        dstChannel->map_min = srcChannel->map_min;
        dstChannel->map_max = srcChannel->map_max;
        if (srcChannel->trigger)
            dstChannel->trigger = g_strdup(srcChannel->trigger);

        channelMap[srcChannel] = dstChannel;
    }

    for (const GSList *l = source->channel_groups; l; l = l->next) {
        const sr_channel_group *srcGroup = static_cast<const sr_channel_group *>(l->data);
        sr_channel_group *dstGroup = sr_channel_group_new(clone, srcGroup->name, nullptr);
        if (!dstGroup)
            continue;

        for (const GSList *groupChannel = srcGroup->channels; groupChannel; groupChannel = groupChannel->next) {
            const sr_channel *srcChannel = static_cast<const sr_channel *>(groupChannel->data);
            sr_channel *dstChannel = nullptr;
            const auto mapped = channelMap.find(srcChannel);
            if (mapped != channelMap.end())
                dstChannel = mapped->second;
            if (dstChannel)
                dstGroup->channels = g_slist_append(dstGroup->channels, dstChannel);
        }
    }

    return clone;
}

void discard_datafeed_callback(const struct sr_dev_inst *, const struct sr_datafeed_packet *)
{
}

unsigned int channelCount(const sr_dev_inst *sdi)
{
    return sdi ? static_cast<unsigned int>(g_slist_length(sdi->channels)) : 0U;
}

unsigned int enabledChannelCount(const sr_dev_inst *sdi)
{
    unsigned int count = 0;
    if (!sdi)
        return count;

    for (const GSList *l = sdi->channels; l; l = l->next) {
        const sr_channel *channel = static_cast<const sr_channel *>(l->data);
        if (channel && channel->enabled)
            count++;
    }
    return count;
}

pv::util::Value explicitOptionValue(const IoOptions &options, const std::string &id)
{
    try {
        return options.value(id);
    } catch (...) {
        return pv::util::Value();
    }
}

pv::util::Value defaultOptionValue(const sr_input_module *module, const std::string &id)
{
    if (!module || !module->options)
        return pv::util::Value();

    const sr_option *defs = module->options();
    if (!defs)
        return pv::util::Value();

    for (int i = 0; defs[i].id; ++i) {
        if (id != std::string(defs[i].id) || !defs[i].def)
            continue;
        if (g_variant_is_of_type(defs[i].def, G_VARIANT_TYPE_INT32))
            return pv::util::Value(static_cast<int32_t>(g_variant_get_int32(defs[i].def)));
        if (g_variant_is_of_type(defs[i].def, G_VARIANT_TYPE_UINT32))
            return pv::util::Value(static_cast<uint32_t>(g_variant_get_uint32(defs[i].def)));
        if (g_variant_is_of_type(defs[i].def, G_VARIANT_TYPE_UINT64))
            return pv::util::Value(static_cast<uint64_t>(g_variant_get_uint64(defs[i].def)));
        if (g_variant_is_of_type(defs[i].def, G_VARIANT_TYPE_BOOLEAN))
            return pv::util::Value(g_variant_get_boolean(defs[i].def) != FALSE);
    }

    return pv::util::Value();
}

pv::util::Value optionValue(const IoOptions &options,
                     const sr_input_module *module,
                     const std::string &primaryId,
                     const std::string &aliasId = std::string())
{
    pv::util::Value value = explicitOptionValue(options, primaryId);
    if (value.is_valid())
        return value;

    if (!aliasId.empty()) {
        value = explicitOptionValue(options, aliasId);
        if (value.is_valid())
            return value;
    }

    value = defaultOptionValue(module, primaryId);
    if (value.is_valid())
        return value;

    if (!aliasId.empty())
        return defaultOptionValue(module, aliasId);

    return pv::util::Value();
}

uint64_t clampSampleLimit(uint64_t sampleLimit)
{
    return sampleLimit == 0 ? 1 : sampleLimit;
}

int inferWorkMode(const sr_dev_inst *sdi, int fallback)
{
    bool hasLogic = false;
    bool hasAnalog = false;

    if (sdi) {
        for (const GSList *l = sdi->channels; l; l = l->next) {
            const sr_channel *channel = static_cast<const sr_channel *>(l->data);
            if (channel->type == SR_CHANNEL_LOGIC)
                hasLogic = true;
            else if (channel->type == SR_CHANNEL_ANALOG)
                hasAnalog = true;
        }
    }

    if (hasLogic)
        return LOGIC;
    if (hasAnalog)
        return ANALOG;
    return fallback;
}

bool parseTimescaleSamplerate(const std::string &text, uint64_t &sampleRate)
{
    std::string bytes = pv::util::trim(text);
    uint64_t p = 0;
    uint64_t q = 0;
    if (sr_parse_period(bytes.c_str(), &p, &q) != SR_OK || p == 0)
        return false;
    sampleRate = q / p;
    return sampleRate != 0;
}

ImportPlan estimateBinaryImport(const std::string &fileName,
                                const sr_input_module *module,
                                const IoOptions &options)
{
    ImportPlan plan;
    plan.workMode = LOGIC;

    const pv::util::Value numChannelsOpt = optionValue(options, module,
        std::string("numchannels"), std::string("numprobes"));
    const uint64_t numChannels = numChannelsOpt.is_valid()
        ? static_cast<uint64_t>(static_cast<uint32_t>(numChannelsOpt.to_uint64()))
        : 8ULL;
    const uint64_t unitSize = std::max<uint64_t>(1, (numChannels + 7) / 8);
    const uint64_t fileSize = pv::util::file_size(fileName);

    const pv::util::Value sampleRateOpt = optionValue(options, module, std::string("samplerate"));
    if (sampleRateOpt.is_valid() && sampleRateOpt.to_uint64() != 0)
        plan.sampleRate = sampleRateOpt.to_uint64();

    plan.sampleLimit = clampSampleLimit(fileSize / unitSize);
    return plan;
}

ImportPlan estimateChronovuImport(const std::string &fileName,
                                  const sr_input_module *module,
                                  const IoOptions &options)
{
    constexpr uint64_t kChronovuDataSize = 8ULL * 1024 * 1024;
    ImportPlan plan;
    plan.workMode = LOGIC;

    const pv::util::Value numChannelsOpt = optionValue(options, module,
        std::string("numchannels"), std::string("numprobes"));
    const uint64_t numChannels = numChannelsOpt.is_valid()
        ? static_cast<uint64_t>(static_cast<uint32_t>(numChannelsOpt.to_uint64()))
        : 8ULL;
    const uint64_t unitSize = std::max<uint64_t>(1, (numChannels + 7) / 8);
    const uint64_t fileSize = pv::util::file_size(fileName);
    const uint64_t dataSize = std::min(fileSize, kChronovuDataSize);
    const pv::util::Value samplerateOpt = optionValue(options, module,
        std::string("samplerate"));

    plan.sampleRate = samplerateOpt.is_valid()
        ? samplerateOpt.to_uint64()
        : 1ULL;
    plan.sampleLimit = clampSampleLimit(dataSize / unitSize);
    return plan;
}

ImportPlan estimateStreamingImport(const std::string &fileName, int workMode,
                                  const sr_input_module *module,
                                  const IoOptions &options)
{
    ImportPlan plan;
    plan.workMode = workMode;
    plan.sampleLimit = std::max<uint64_t>(1024,
        pv::util::file_size(fileName));
    const pv::util::Value samplerateOpt = optionValue(options, module,
        std::string("samplerate"));
    if (samplerateOpt.is_valid() && samplerateOpt.to_uint64() != 0)
        plan.sampleRate = samplerateOpt.to_uint64();
    return plan;
}

ImportPlan estimateWavImport(const std::string &fileName)
{
    ImportPlan plan;
    plan.workMode = ANALOG;

        std::ifstream file(pv::util::path_from_utf8(fileName), std::ios::binary);
    if (!file)
        return plan;
    std::string header(1024, '\0');
    file.read(&header[0], static_cast<std::streamsize>(header.size()));
    header.resize(static_cast<size_t>(file.gcount()));
    if (header.size() < 44)
        return plan;

    auto rl16 = [&](int offset) -> uint16_t {
        return static_cast<uint16_t>(
            static_cast<unsigned char>(header[offset]) |
            (static_cast<unsigned char>(header[offset + 1]) << 8));
    };
    auto rl32 = [&](int offset) -> uint32_t {
        return static_cast<uint32_t>(
            static_cast<unsigned char>(header[offset]) |
            (static_cast<unsigned char>(header[offset + 1]) << 8) |
            (static_cast<unsigned char>(header[offset + 2]) << 16) |
            (static_cast<unsigned char>(header[offset + 3]) << 24));
    };

    if (header.substr(0, 4) != "RIFF" || header.substr(8, 4) != "WAVE")
        return plan;

    plan.sampleRate = std::max<uint64_t>(1, rl32(24));
    const uint32_t blockAlign = rl16(32);

    int offset = 12;
    while (offset + 8 <= static_cast<int>(header.size())) {
        const std::string chunkId = header.substr(static_cast<size_t>(offset), 4);
        const uint32_t chunkSize = rl32(offset + 4);
        if (chunkId == "data") {
            if (blockAlign != 0)
                plan.sampleLimit = clampSampleLimit(chunkSize / blockAlign);
            return plan;
        }
        offset += 8 + static_cast<int>(chunkSize);
    }

    return plan;
}

ImportPlan estimateVcdImport(const std::string &fileName,
                             const sr_input_module *module,
                             const IoOptions &options)
{
    ImportPlan plan;
    plan.workMode = LOGIC;

    const pv::util::Value sampleRateOverride = optionValue(options, module,
        std::string("samplerate_overwrite"));
    const pv::util::Value downsampleOpt = optionValue(options, module, std::string("downsample"));
    const pv::util::Value compressOpt = optionValue(options, module, std::string("compress"));
    const pv::util::Value skipOpt = optionValue(options, module, std::string("skip"));

    const uint64_t downsample = std::max<uint64_t>(1, downsampleOpt.to_uint64());
    uint64_t compress = compressOpt.to_uint64();
    compress /= downsample;

        std::ifstream file(pv::util::path_from_utf8(fileName), std::ios::binary);
    if (!file)
        return plan;
    uint64_t firstTimestamp = 0;
    uint64_t prevTimestamp = 0;
    bool sawTimestamp = false;
    bool dataAfterTimestamp = false;
    bool hasLogic = false;
    bool hasAnalog = false;

        std::string lineBuffer;
    while (std::getline(file, lineBuffer)) {
        const std::string rawLine = pv::util::trim(lineBuffer);
        if (rawLine.empty())
            continue;
        if (pv::util::starts_with(rawLine, "$timescale")) {
            std::string contents = rawLine;
            contents = pv::util::replace_all(contents, "$timescale", "");
            contents = pv::util::replace_all(contents, "$end", "");
            uint64_t parsedRate = 0;
            if (parseTimescaleSamplerate(contents, parsedRate))
                plan.sampleRate = parsedRate;
            continue;
        }

        if (pv::util::starts_with(rawLine, "$var")) {
            const std::vector<std::string> parts = pv::util::split(rawLine, ' ', false);
            if (parts.size() >= 5) {
                const std::string type = parts[1];
                int width = 0;
                if (!pv::util::to_int(parts[2], width))
                    width = 0;
                if ((type == std::string("wire") ||
                     type == std::string("reg") ||
                     type == std::string("logic")) && width == 1) {
                    hasLogic = true;
                } else if (type == std::string("integer") ||
                           type == std::string("real")) {
                    hasAnalog = true;
                }
            }
            continue;
        }

        if (rawLine[0] == '#') {
            uint64_t timestamp = 0;
            if (!parseVcdTimestampLine(rawLine, timestamp))
                continue;
            timestamp /= downsample;
            if (!sawTimestamp) {
                firstTimestamp = timestamp;
                prevTimestamp = timestamp;
                sawTimestamp = true;
            } else {
                prevTimestamp = std::max(prevTimestamp, timestamp);
            }
            dataAfterTimestamp = false;
            continue;
        }

        if (sawTimestamp)
            dataAfterTimestamp = true;
    }

    if (sampleRateOverride.is_valid() && sampleRateOverride.to_uint64() != 0)
        plan.sampleRate = sampleRateOverride.to_uint64();

    if (hasAnalog && !hasLogic)
        plan.workMode = ANALOG;

    if (!sawTimestamp) {
        plan.sampleLimit = 1;
        return plan;
    }

    uint64_t startTimestamp = firstTimestamp;
    const uint64_t skipRaw = skipOpt.to_uint64();
    if (skipOpt.is_valid() && skipRaw != ~UINT64_C(0))
        startTimestamp = skipRaw / downsample;

    file.clear();
    file.seekg(0);
    uint64_t totalSamples = 0;
    uint64_t effectivePrev = startTimestamp;
    bool firstSeen = false;
    dataAfterTimestamp = false;

    while (std::getline(file, lineBuffer)) {
        const std::string rawLine = pv::util::trim(lineBuffer);
        if (rawLine.empty())
            continue;
        if (rawLine[0] == '#') {
            uint64_t timestamp = 0;
            if (!parseVcdTimestampLine(rawLine, timestamp))
                continue;
            timestamp /= downsample;
            if (!firstSeen) {
                firstSeen = true;
                if (skipOpt.is_valid() && skipRaw == ~UINT64_C(0)) {
                    effectivePrev = timestamp;
                    dataAfterTimestamp = false;
                    continue;
                }
            }
            if (timestamp < effectivePrev) {
                dataAfterTimestamp = false;
                continue;
            }
            uint64_t delta = timestamp - effectivePrev;
            if (compress > 0 && delta > compress)
                delta = compress;
            totalSamples += delta;
            effectivePrev = timestamp;
            dataAfterTimestamp = false;
            continue;
        }
        if (firstSeen)
            dataAfterTimestamp = true;
    }

    if (dataAfterTimestamp)
        totalSamples += 1;

    plan.sampleLimit = clampSampleLimit(totalSamples);
    return plan;
}

ImportPlan makeImportPlan(const std::string &formatId,
                          const std::string &fileName,
                          const sr_input_module *module,
                          const IoOptions &options)
{
    if (formatId == std::string("csv")) {
        CsvImportPlan csv_plan;
        if (estimateDsViewCsvImportPlan(fileName, csv_plan)) {
            ImportPlan plan;
            plan.workMode = LOGIC;
            plan.sampleRate = csv_plan.sampleRate;
            plan.sampleLimit = csv_plan.sampleLimit;
            plan.preserveHeaderSampleLimit = true;
            return plan;
        }
    }
    if (formatId == std::string("binary"))
        return estimateBinaryImport(fileName, module, options);
    if (formatId == std::string("chronovu-la8"))
        return estimateChronovuImport(fileName, module, options);
    if (formatId == std::string("raw_analog") ||
        formatId == std::string("isf"))
        return estimateStreamingImport(fileName, ANALOG, module, options);
    if (formatId == std::string("logicport") ||
        formatId == std::string("saleae") ||
        formatId == std::string("protocoldata") ||
        formatId == std::string("trace32_ad") ||
        formatId == std::string("stf"))
        return estimateStreamingImport(fileName, LOGIC, module, options);
    if (formatId == std::string("wav"))
        return estimateWavImport(fileName);
    if (formatId == std::string("vcd"))
        return estimateVcdImport(fileName, module, options);

    ImportPlan plan;
    return plan;
}

} // namespace

ImportResult InputImporter::importFile(SigSession &session,
                                       const std::string &formatId,
                                       const std::string &fileName,
                                       const IoOptions &options)
{
    ImportResult result;

    if (formatId.empty()) {
        result.error = std::string("Import format is empty.");
        result.reason = "emptyFormat";
        return result;
    }
    if (fileName.empty()) {
        result.error = std::string("Import file name is empty.");
        result.reason = "emptyFile";
        return result;
    }

    const sr_input_module *module = sr_input_find(formatId.c_str());
    if (!module) {
        result.error = pv::util::arg("Unsupported import format: %1", formatId);
        result.reason = "unsupportedFormat";
        return result;
    }

    std::ifstream file(pv::util::path_from_utf8(fileName), std::ios::binary);
    if (!file) {
        result.error = pv::util::arg("Failed to open %1 for import.", fileName);
        result.reason = "openFailed";
        return result;
    }

    const ImportPlan plan = makeImportPlan(formatId, fileName, module, options);
    dsv_info("InputImporter: plan format=%s file=%s work_mode=%d samplerate=%llu samplelimit=%llu",
             formatId.c_str(),
             fileName.c_str(),
             plan.workMode,
             (unsigned long long)plan.sampleRate,
             (unsigned long long)plan.sampleLimit);
    if (formatId == std::string("csv")) {
        result.sampleRate = plan.sampleRate;
        result.sampleLimit = plan.sampleLimit;
    }
    const std::string displayName = pv::util::complete_base_name(fileName);
    auto make_input = [&]() -> sr_input * {
        GHashTable *option_table = nullptr;
        if (!options.empty())
            option_table = options.toGHashTable();

        sr_input *input = sr_input_new(module, option_table);
        if (option_table)
            g_hash_table_destroy(option_table);
        return input;
    };
    auto send_file = [&](sr_input *input) -> bool {
        file.clear();
        file.seekg(0);
        std::string chunk(static_cast<size_t>(kChunkSize), '\0');
        while (file) {
            file.read(&chunk[0], static_cast<std::streamsize>(chunk.size()));
            const std::streamsize got = file.gcount();
            if (got <= 0) {
                if (file.bad()) {
                    result.error = pv::util::arg("Failed to read %1 during import.", fileName);
                    result.reason = "readFailed";
                                    return false;
                }
                break;
            }
            GString *buffer = g_string_new_len(chunk.data(), static_cast<gssize>(got));
            const int rc = sr_input_send(input, buffer);
            g_string_free(buffer, TRUE);
            if (rc != SR_OK) {
                result.error = pv::util::arg("Failed while parsing %1.", fileName);
                result.reason = "parseFailed";
                return false;
            }
        }

        // Some streaming inputs use the first receive call only to publish
        // their device description. Give them one empty receive to process
        // data supplied in that same call when the file fits one chunk.
        if (input->sdi_ready) {
            GString *flush = g_string_new("");
            const int rc = sr_input_send(input, flush);
            g_string_free(flush, TRUE);
            if (rc != SR_OK) {
                result.error = pv::util::arg("Failed while flushing %1.", fileName);
                result.reason = "flushFailed";
                return false;
            }
        }

        if (sr_input_end(input) != SR_OK) {
            result.error = pv::util::arg("Failed to finish importing %1.", fileName);
            result.reason = "finishFailed";
            return false;
        }

        return true;
    };

    sr_input *probe_input = make_input();
    if (!probe_input) {
        result.error = pv::util::arg("Failed to initialize import format %1.", formatId);
        result.reason = "initFailed";
        return result;
    }

    ds_set_datafeed_callback(discard_datafeed_callback);
    if (!send_file(probe_input)) {
        dsv_info("InputImporter: probe pass failed error=%s",
                 result.error.c_str());
        sr_input_free(probe_input);
        ds_set_datafeed_callback(SigSession::data_feed_callback);
        return result;
    }
    dsv_info("InputImporter: probe pass done sdi_ready=%d channels=%u enabled=%u",
             probe_input->sdi_ready ? 1 : 0,
             channelCount(sr_input_dev_inst_get(probe_input)),
             enabledChannelCount(sr_input_dev_inst_get(probe_input)));

    if (!probe_input->sdi_ready) {
        sr_input_free(probe_input);
        ds_set_datafeed_callback(SigSession::data_feed_callback);
        result.error = pv::util::arg("Import format %1 did not produce a usable device.", formatId);
        result.reason = "noDevice";
        return result;
    }

    sr_dev_inst *ownedDevice = cloneImportedDevice(sr_input_dev_inst_get(probe_input));
    sr_input_free(probe_input);
    ds_set_datafeed_callback(SigSession::data_feed_callback);

    if (!ownedDevice) {
        result.error = pv::util::arg("Failed to preserve imported device state for %1.", fileName);
        result.reason = "cloneFailed";
        return result;
    }

    session.set_as_current();
    session.bind_imported_device(ownedDevice,
                                 inferWorkMode(ownedDevice, plan.workMode),
                                 clampSampleLimit(plan.sampleRate),
                                 clampSampleLimit(plan.sampleLimit),
                                 displayName.empty() ? fileName : displayName,
                                 fileName);
    // Binding may initialize application-owned helpers that replace the
    // global libsigrok datafeed route.
    ds_set_datafeed_callback(SigSession::data_feed_callback);
    session.set_as_current();
    dsv_info("InputImporter: bound imported device session=%p channels=%u enabled=%u samplerate=%llu samplelimit=%llu",
             (void *)&session,
             channelCount(ownedDevice),
             enabledChannelCount(ownedDevice),
             (unsigned long long)plan.sampleRate,
             (unsigned long long)plan.sampleLimit);

    sr_input *real_input = make_input();
    if (!real_input) {
        result.error = pv::util::arg("Failed to initialize import format %1.", formatId);
        result.reason = "initFailed";
        return result;
    }

    if (!send_file(real_input)) {
        dsv_info("InputImporter: real pass failed error=%s",
                 result.error.c_str());
        sr_input_free(real_input);
        return result;
    }
    dsv_info("InputImporter: real pass done sdi_ready=%d channels=%u enabled=%u",
             real_input->sdi_ready ? 1 : 0,
             channelCount(sr_input_dev_inst_get(real_input)),
             enabledChannelCount(sr_input_dev_inst_get(real_input)));

    sr_input_free(real_input);
    const uint64_t sample_limit_override =
        plan.preserveHeaderSampleLimit ? plan.sampleLimit : 0;
    if (sample_limit_override != 0) {
        dsv_info("InputImporter: finish imported capture samplelimit_override=%llu current=%llu",
                 (unsigned long long)sample_limit_override,
                 (unsigned long long)session.cur_samplelimits());
    }
    session.finish_imported_capture(sample_limit_override);
    result.ok = true;
    return result;
}

} // namespace data
} // namespace pv
