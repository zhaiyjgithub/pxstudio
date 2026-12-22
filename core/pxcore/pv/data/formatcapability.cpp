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

#include <string>
#include <vector>
#include "formatcapability.h"

#include <algorithm>

#include "../util/strutil.h"

#include "libsigrok.h"

namespace pv {
namespace data {

namespace {

std::string inputDescription(const sr_input_module *module)
{
    return std::string(module->desc ? module->desc : module->id);
}

std::string outputDescription(const sr_output_module *module)
{
    return std::string(module->desc ? module->desc : module->id);
}

std::vector<std::string> extensionsFrom(const char *const *extensions)
{
    std::vector<std::string> result;
    for (int i = 0; extensions && extensions[i]; ++i) {
        if (*extensions[i])
            result.push_back(std::string(extensions[i]));
    }
    return result;
}

std::string dialogFilter(const std::string &description, const std::vector<std::string> &extensions)
{
    std::vector<std::string> patterns;
    for (const std::string &extension : extensions)
        patterns.push_back("*." + extension);

    if (patterns.empty())
        patterns.push_back("*");

    return description + " (" + pv::util::join(patterns, " ") + ")";
}

bool hasOutputOptions(const sr_output_module *module)
{
    const sr_option **options = sr_output_options_get(module);
    const bool has_options = options && options[0];
    sr_output_options_free(options);
    return has_options;
}

bool hasInputOptions(const sr_input_module *module)
{
    const sr_option **options = sr_input_options_get(module);
    const bool has_options = options && options[0];
    sr_input_options_free(options);
    return has_options;
}

void setOutputCompatibility(FormatCapability &capability)
{
    if (capability.id == "null") {
        capability.acceptsAnyData = true;
    } else if (capability.id == "csv") {
        capability.supportsLogic = true;
        capability.supportsAnalog = true;
    } else if (capability.id == "analog" || capability.id == "wav") {
        capability.supportsAnalog = true;
    } else {
        capability.supportsLogic = true;
    }
}

FormatCapability makeImportCapability(const sr_input_module *module)
{
    const std::string id = std::string(module->id);
    const std::string description = inputDescription(module);

    FormatCapability capability;
    capability.kind = FormatKind::Import;
    capability.id = id;
    capability.description = description;
    capability.extensions = extensionsFrom(module->exts);
    capability.hasOptions = hasInputOptions(module);
    capability.dialogFilter = dialogFilter(description, capability.extensions);
    capability.menuText = "Import " + description + "...";
    return capability;
}

FormatCapability makeExportCapability(const sr_output_module *module)
{
    const std::string id = std::string(module->id);
    const std::string description = outputDescription(module);

    FormatCapability capability;
    capability.kind = FormatKind::Export;
    capability.id = id;
    capability.description = description;
    capability.extensions = extensionsFrom(sr_output_extensions_get(module));
    capability.hasOptions = hasOutputOptions(module);
    setOutputCompatibility(capability);
    capability.dialogFilter = dialogFilter(description, capability.extensions);
    capability.menuText = "Export " + description + "...";
    return capability;
}

// A case-insensitive search in an extension list.
bool hasExtension(const std::vector<std::string> &extensions, const std::string &suffix)
{
    const std::string wanted = pv::util::to_lower(suffix);
    for (const std::string &extension : extensions) {
        if (pv::util::to_lower(extension) == wanted)
            return true;
    }
    return false;
}

int exportRank(const FormatCapability &capability)
{
    static const std::vector<std::string> kExportOrder = {
        "csv", "vcd", "gnuplot", "srzip", "analog", "ascii", "binary",
        "bits", "chronovu-la8", "hex", "null", "ols", "wav", "wavedrom"
    };

    const auto found = std::find(kExportOrder.begin(), kExportOrder.end(), capability.id);
    return static_cast<int>(found - kExportOrder.begin());
}

} // namespace

std::vector<FormatCapability> importFormats()
{
    std::vector<FormatCapability> formats;
    const sr_input_module **modules = sr_input_list();
    for (int i = 0; modules && modules[i]; i++) {
        if (!modules[i]->id)
            continue;
        formats.push_back(makeImportCapability(modules[i]));
    }
    return formats;
}

std::vector<FormatCapability> exportFormats()
{
    std::vector<FormatCapability> formats;
    const sr_output_module **modules = sr_output_list();
    for (int i = 0; modules && modules[i]; i++) {
        if (!modules[i]->id)
            continue;
        formats.push_back(makeExportCapability(modules[i]));
    }
    std::stable_sort(formats.begin(), formats.end(),
        [](const FormatCapability &left, const FormatCapability &right) {
            return exportRank(left) < exportRank(right);
        });
    return formats;
}

std::vector<std::string> exportMenuIds()
{
    std::vector<std::string> ids;
    const std::vector<FormatCapability> formats = exportFormats();
    for (const FormatCapability &format : formats)
        ids.push_back(format.id);
    return ids;
}

bool formatRequiresOptions(const std::string &id)
{
    static const std::vector<std::string> kUserOptionFormats = {
        "analog", "ascii", "bits", "hex", "wav"
    };

    if (std::find(kUserOptionFormats.begin(), kUserOptionFormats.end(), id) == kUserOptionFormats.end())
        return false;

    const std::vector<FormatCapability> formats = exportFormats();
    const FormatCapability *format = findFormatById(formats, id);
    return format && format->hasOptions;
}

std::string exportCompatibilityError(const FormatCapability &format,
                                 ExportDataType dataType)
{
    if (format.acceptsAnyData)
        return {};

    switch (dataType) {
    case ExportDataType::Logic:
        if (format.supportsLogic)
            return {};
        return pv::util::arg("%1 does not support logic data.", format.description);
    case ExportDataType::Analog:
        if (format.supportsAnalog)
            return {};
        return pv::util::arg("%1 does not support analog data.", format.description);
    case ExportDataType::Dso:
        return pv::util::arg("%1 cannot export DSO data because DSO-to-analog conversion is not available.", format.description);
    }

    return pv::util::arg("%1 does not support the active data type.", format.description);
}

const FormatCapability *resolveExportFormatSelection(
    const std::vector<FormatCapability> &formats, const std::string &formatId,
    const std::string &dialogFilter, const std::string &suffix)
{
    if (!formatId.empty()) {
        const FormatCapability *format = findFormatById(formats, formatId);
        if (format)
            return format;
    }

    if (!dialogFilter.empty()) {
        for (const FormatCapability &format : formats) {
            if (format.dialogFilter == dialogFilter)
                return &format;
        }
    }

    std::string normalized_suffix = suffix;
    if (!normalized_suffix.empty() && normalized_suffix[0] == '.')
        normalized_suffix.erase(0, 1);
    if (!normalized_suffix.empty()) {
        for (const FormatCapability &format : formats) {
            if (hasExtension(format.extensions, normalized_suffix))
                return &format;
        }
    }

    return nullptr;
}

const FormatCapability *resolveImportFormatSelection(
    const std::vector<FormatCapability> &formats, const std::string &formatId,
    const std::string &dialogFilter, const std::string &suffix)
{
    if (!formatId.empty()) {
        const FormatCapability *format = findFormatById(formats, formatId);
        if (format)
            return format;
    }

    std::string normalized_suffix = suffix;
    if (!normalized_suffix.empty() && normalized_suffix[0] == '.')
        normalized_suffix.erase(0, 1);
    if (!normalized_suffix.empty()) {
        for (const FormatCapability &format : formats) {
            if (hasExtension(format.extensions, normalized_suffix))
                return &format;
        }
    }

    if (!dialogFilter.empty()) {
        for (const FormatCapability &format : formats) {
            if (format.dialogFilter == dialogFilter)
                return &format;
        }
    }

    return nullptr;
}

std::string openDialogFilter()
{
    std::vector<std::string> filters;
    filters.push_back("DSView Data (*.dsl)");
    const std::vector<FormatCapability> imports = importFormats();
    for (const FormatCapability &format : imports)
        filters.push_back(format.dialogFilter);
    return pv::util::join(filters, ";;");
}

std::string saveDialogFilter(const std::vector<FormatCapability> &formats)
{
    std::vector<std::string> filters;
    for (const FormatCapability &format : formats)
        filters.push_back(format.dialogFilter);
    return pv::util::join(filters, ";;");
}

const FormatCapability *findFormatById(const std::vector<FormatCapability> &formats,
                                       const std::string &id)
{
    for (const FormatCapability &format : formats) {
        if (format.id == id)
            return &format;
    }
    return nullptr;
}

} // namespace data
} // namespace pv
