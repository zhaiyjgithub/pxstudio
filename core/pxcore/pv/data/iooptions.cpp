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
 */

#include <string>
#include <vector>
#include <map>
#include "iooptions.h"

#include <algorithm>
#include <stdexcept>

#include "../util/value.h"

namespace pv {
namespace data {

namespace {

using pv::util::Value;

Value variantToValue(GVariant *value)
{
    if (g_variant_is_of_type(value, G_VARIANT_TYPE_BOOLEAN))
        return Value(g_variant_get_boolean(value) != FALSE);
    if (g_variant_is_of_type(value, G_VARIANT_TYPE_BYTE))
        return Value(static_cast<uint8_t>(g_variant_get_byte(value)));
    if (g_variant_is_of_type(value, G_VARIANT_TYPE_INT16))
        return Value(static_cast<int16_t>(g_variant_get_int16(value)));
    if (g_variant_is_of_type(value, G_VARIANT_TYPE_UINT16))
        return Value(static_cast<uint16_t>(g_variant_get_uint16(value)));
    if (g_variant_is_of_type(value, G_VARIANT_TYPE_INT32))
        return Value(static_cast<int32_t>(g_variant_get_int32(value)));
    if (g_variant_is_of_type(value, G_VARIANT_TYPE_UINT32))
        return Value(static_cast<uint32_t>(g_variant_get_uint32(value)));
    if (g_variant_is_of_type(value, G_VARIANT_TYPE_INT64))
        return Value(static_cast<int64_t>(g_variant_get_int64(value)));
    if (g_variant_is_of_type(value, G_VARIANT_TYPE_UINT64))
        return Value(static_cast<uint64_t>(g_variant_get_uint64(value)));
    if (g_variant_is_of_type(value, G_VARIANT_TYPE_DOUBLE))
        return Value(g_variant_get_double(value));
    if (g_variant_is_of_type(value, G_VARIANT_TYPE_STRING))
        return Value(std::string(g_variant_get_string(value, nullptr)));
    throw std::invalid_argument("Unsupported libsigrok option type");
}

bool matchesType(const std::string &typeSignature, const Value &value)
{
    const Value::Type type = value.type();
    if (typeSignature == "b")
        return type == Value::Type::Bool;
    if (typeSignature == "y")
        return type == Value::Type::UInt8;
    if (typeSignature == "n")
        return type == Value::Type::Int16;
    if (typeSignature == "q")
        return type == Value::Type::UInt16;
    if (typeSignature == "i")
        return type == Value::Type::Int32;
    if (typeSignature == "u")
        return type == Value::Type::UInt32;
    if (typeSignature == "x")
        return type == Value::Type::Int64;
    if (typeSignature == "t")
        return type == Value::Type::UInt64;
    if (typeSignature == "d")
        return type == Value::Type::Double;
    if (typeSignature == "s")
        return type == Value::Type::String;
    throw std::invalid_argument("Unsupported libsigrok option type");
}

GVariant *valueToVariant(const std::string &typeSignature, const Value &value)
{
    if (typeSignature == "b")
        return g_variant_new_boolean(value.to_bool());
    if (typeSignature == "y")
        return g_variant_new_byte(static_cast<guchar>(value.to_uint64()));
    if (typeSignature == "n")
        return g_variant_new_int16(static_cast<gint16>(value.to_int64()));
    if (typeSignature == "q")
        return g_variant_new_uint16(static_cast<guint16>(value.to_uint64()));
    if (typeSignature == "i")
        return g_variant_new_int32(static_cast<int>(value.to_int64()));
    if (typeSignature == "u")
        return g_variant_new_uint32(static_cast<uint32_t>(value.to_uint64()));
    if (typeSignature == "x")
        return g_variant_new_int64(value.to_int64());
    if (typeSignature == "t")
        return g_variant_new_uint64(value.to_uint64());
    if (typeSignature == "d")
        return g_variant_new_double(value.to_double());
    if (typeSignature == "s")
        return g_variant_new_string(value.to_string().c_str());
    throw std::invalid_argument("Unsupported libsigrok option type");
}

bool isEnumeratedValue(const std::vector<Value> &allowedValues,
                       const Value &value)
{
    if (allowedValues.empty())
        return true;
    return std::find(allowedValues.begin(), allowedValues.end(), value) != allowedValues.end();
}

std::string typeSignatureForValue(const Value &value)
{
    switch (value.type()) {
    case Value::Type::Bool: return "b";
    case Value::Type::UInt8: return "y";
    case Value::Type::Int16: return "n";
    case Value::Type::UInt16: return "q";
    case Value::Type::Int32: return "i";
    case Value::Type::UInt32: return "u";
    case Value::Type::Int64: return "x";
    case Value::Type::UInt64: return "t";
    case Value::Type::Double: return "d";
    case Value::Type::String: return "s";
    case Value::Type::Invalid: break;
    }
    throw std::invalid_argument("Unsupported libsigrok option type");
}

} // namespace

IoOptions::IoOptions(const sr_option *const *options)
{
    if (!options)
        return;

    for (int index = 0; options[index]; index++) {
        const sr_option *option = options[index];
        if (!option->id || !option->def)
            throw std::invalid_argument("Invalid libsigrok option definition");

        const std::string id = std::string(option->id);
        if (id.empty() || entries_.count(id) != 0)
            throw std::invalid_argument("Duplicate libsigrok option ID");

        Entry entry;
        entry.typeSignature = std::string(g_variant_get_type_string(option->def));
        entry.value = variantToValue(option->def);
        for (const GSList *allowed = option->values; allowed; allowed = allowed->next)
            entry.allowedValues.push_back(
                variantToValue(static_cast<GVariant *>(allowed->data)));
        entries_[id] = entry;
    }
}

IoOptions IoOptions::fromValues(const std::map<std::string, pv::util::Value> &values)
{
    IoOptions options(nullptr);
    for (auto it = values.cbegin(); it != values.cend(); ++it) {
        Entry entry;
        entry.typeSignature = typeSignatureForValue(it->second);
        entry.value = it->second;
        options.entries_[it->first] = entry;
    }
    return options;
}

pv::util::Value IoOptions::value(const std::string &id) const
{
    const auto entry = entries_.find(id);
    if (entry == entries_.cend())
        throw std::invalid_argument("Unknown libsigrok option ID");
    return entry->second.value;
}

void IoOptions::set(const std::string &id, const pv::util::Value &value)
{
    auto entry = entries_.find(id);
    if (entry == entries_.end())
        throw std::invalid_argument("Unknown libsigrok option ID");
    if (!matchesType(entry->second.typeSignature, value))
        throw std::invalid_argument("Invalid libsigrok option value type");
    if (!isEnumeratedValue(entry->second.allowedValues, value))
        throw std::invalid_argument("Invalid libsigrok option value");
    entry->second.value = value;
}

bool IoOptions::empty() const
{
    return entries_.empty();
}

GHashTable *IoOptions::toGHashTable() const
{
    GHashTable *options = g_hash_table_new_full(g_str_hash, g_str_equal,
        g_free, reinterpret_cast<GDestroyNotify>(g_variant_unref));
    try {
        for (auto entry = entries_.cbegin(); entry != entries_.cend(); ++entry) {
            GVariant *value = valueToVariant(entry->second.typeSignature, entry->second.value);
            g_hash_table_insert(options, g_strdup(entry->first.c_str()),
                g_variant_ref_sink(value));
        }
    } catch (...) {
        g_hash_table_destroy(options);
        throw;
    }
    return options;
}

} // namespace data
} // namespace pv
