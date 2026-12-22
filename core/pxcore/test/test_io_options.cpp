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
#include <initializer_list>
#include <map>
#include <stdexcept>
#include <string>
#include <vector>
#include <boost/test/unit_test.hpp>
#include <glib.h>
extern "C" {
#include "libsigrok-internal.h"
}
#include "../pv/data/iooptions.h"
#include "../pv/util/value.h"
using pv::util::Value;
namespace {
// sr_option definitions built by hand (what a module's options() returns).
class OptionDefinitions final {
public:
    ~OptionDefinitions()
    {
        for (sr_option &option : options_) {
            if (option.def)
                g_variant_unref(option.def);
            g_slist_free_full(option.values, reinterpret_cast<GDestroyNotify>(g_variant_unref));
        }
    }
    void addInt(const char *id, gint32 value) { add(id, g_variant_new_int32(value)); }
    void addUint64(const char *id, guint64 value) { add(id, g_variant_new_uint64(value)); }
    void addByte(const char *id, guchar value) { add(id, g_variant_new_byte(value)); }
    void addInt16(const char *id, gint16 value) { add(id, g_variant_new_int16(value)); }
    void addUint16(const char *id, guint16 value) { add(id, g_variant_new_uint16(value)); }
    void addUint32(const char *id, guint32 value) { add(id, g_variant_new_uint32(value)); }
    void addInt64(const char *id, gint64 value) { add(id, g_variant_new_int64(value)); }
    void addDouble(const char *id, double value) { add(id, g_variant_new_double(value)); }
    void addBool(const char *id, bool value) { add(id, g_variant_new_boolean(value)); }
    void addString(const char *id, const char *value) { add(id, g_variant_new_string(value)); }
    void addStringEnum(const char *id, const char *value,
                       std::initializer_list<const char *> allowed)
    {
        add(id, g_variant_new_string(value));
        sr_option &option = options_.back();
        for (const char *entry : allowed) {
            option.values = g_slist_append(option.values,
                g_variant_ref_sink(g_variant_new_string(entry)));
        }
    }
    const sr_option *const *data()
    {
        pointers_.clear();
        for (const sr_option &option : options_)
            pointers_.push_back(&option);
        pointers_.push_back(nullptr);
        return pointers_.data();
    }
private:
    void add(const char *id, GVariant *value)
    {
        sr_option option{};
        option.id = id;
        option.name = id;
        option.def = g_variant_ref_sink(value);
        options_.push_back(option);
    }
    std::vector<sr_option> options_;
    std::vector<const sr_option *> pointers_;
};
} // namespace
BOOST_AUTO_TEST_SUITE(io_migration_options)
BOOST_AUTO_TEST_CASE(selected_output_options_survive_descriptor_cleanup)
{
    const sr_output_module *module = sr_output_find(const_cast<char *>("ascii"));
    BOOST_REQUIRE(module != nullptr);
    const sr_option **definitions = sr_output_options_get(module);
    BOOST_REQUIRE(definitions != nullptr);
    pv::data::IoOptions selected(definitions);
    selected.set("width", Value(static_cast<uint32_t>(123)));
    sr_output_options_free(definitions);
    pv::data::IoOptions routed = selected;
    GHashTable *values = nullptr;
    BOOST_CHECK_NO_THROW(values = routed.toGHashTable());
    BOOST_REQUIRE(values != nullptr);
    GVariant *width = static_cast<GVariant *>(g_hash_table_lookup(values, "width"));
    BOOST_REQUIRE(width != nullptr);
    BOOST_CHECK_EQUAL(g_variant_get_uint32(width), 123U);
    g_hash_table_destroy(values);
}
BOOST_AUTO_TEST_CASE(option_values_use_module_defaults)
{
    OptionDefinitions definitions;
    definitions.addInt("channels", 8);
    definitions.addUint64("samplerate", 0);
    pv::data::IoOptions values(definitions.data());
    BOOST_CHECK_EQUAL(values.value("channels").to_int64(), 8);
    BOOST_CHECK_EQUAL(values.value("samplerate").to_uint64(), 0ULL);
    BOOST_CHECK(values.value("channels").type() == Value::Type::Int32);
    BOOST_CHECK(values.value("samplerate").type() == Value::Type::UInt64);
}
BOOST_AUTO_TEST_CASE(option_values_keep_each_variant_type)
{
    OptionDefinitions definitions;
    definitions.addByte("byte", 200);
    definitions.addInt16("int16", -5);
    definitions.addUint16("uint16", 65535);
    definitions.addUint32("uint32", 4000000000U);
    definitions.addInt64("int64", -9000000000LL);
    definitions.addDouble("double", 2.5);
    definitions.addBool("bool", true);
    definitions.addString("string", "text");
    pv::data::IoOptions values(definitions.data());
    BOOST_CHECK(values.value("byte").type() == Value::Type::UInt8);
    BOOST_CHECK(values.value("int16").type() == Value::Type::Int16);
    BOOST_CHECK(values.value("uint16").type() == Value::Type::UInt16);
    BOOST_CHECK(values.value("uint32").type() == Value::Type::UInt32);
    BOOST_CHECK(values.value("int64").type() == Value::Type::Int64);
    BOOST_CHECK(values.value("double").type() == Value::Type::Double);
    BOOST_CHECK(values.value("bool").type() == Value::Type::Bool);
    BOOST_CHECK(values.value("string").type() == Value::Type::String);
    BOOST_CHECK_EQUAL(values.value("uint32").to_uint64(), 4000000000ULL);
    BOOST_CHECK_EQUAL(values.value("int64").to_int64(), -9000000000LL);
    // Every one goes back to the GVariant type it came from.
    GHashTable *table = values.toGHashTable();
    BOOST_REQUIRE(table != nullptr);
    auto type_of = [&](const char *id) {
        GVariant *v = static_cast<GVariant *>(g_hash_table_lookup(table, id));
        return v ? std::string(g_variant_get_type_string(v)) : std::string();
    };
    BOOST_CHECK_EQUAL(type_of("byte"), "y");
    BOOST_CHECK_EQUAL(type_of("int16"), "n");
    BOOST_CHECK_EQUAL(type_of("uint16"), "q");
    BOOST_CHECK_EQUAL(type_of("uint32"), "u");
    BOOST_CHECK_EQUAL(type_of("int64"), "x");
    BOOST_CHECK_EQUAL(type_of("double"), "d");
    BOOST_CHECK_EQUAL(type_of("bool"), "b");
    BOOST_CHECK_EQUAL(type_of("string"), "s");
    g_hash_table_destroy(table);
}
BOOST_AUTO_TEST_CASE(option_values_reject_wrong_variant_type)
{
    OptionDefinitions definitions;
    definitions.addInt("channels", 8);
    pv::data::IoOptions values(definitions.data());
    BOOST_CHECK_THROW(values.set("channels", Value("eight")), std::invalid_argument);
    BOOST_CHECK_THROW(values.set("channels", Value(static_cast<uint32_t>(8))), std::invalid_argument);
    BOOST_CHECK_THROW(values.set("missing", Value(static_cast<int32_t>(8))), std::invalid_argument);
    BOOST_CHECK_NO_THROW(values.set("channels", Value(static_cast<int32_t>(16))));
    BOOST_CHECK_EQUAL(values.value("channels").to_int64(), 16);
}
BOOST_AUTO_TEST_CASE(option_values_require_enum_membership)
{
    OptionDefinitions definitions;
    definitions.addStringEnum("label", "units", { "units", "channel", "off" });
    pv::data::IoOptions values(definitions.data());
    values.set("label", Value("channel"));
    BOOST_CHECK_EQUAL(values.value("label").to_string(), "channel");
    BOOST_CHECK_THROW(values.set("label", Value("invalid")), std::invalid_argument);
}
BOOST_AUTO_TEST_CASE(options_from_values_know_their_types)
{
    std::map<std::string, Value> given;
    given["samplerate"] = Value(static_cast<uint64_t>(1000000));
    given["numchannels"] = Value(static_cast<int32_t>(8));
    const pv::data::IoOptions options = pv::data::IoOptions::fromValues(given);
    BOOST_CHECK(!options.empty());
    BOOST_CHECK_EQUAL(options.value("samplerate").to_uint64(), 1000000ULL);
    BOOST_CHECK_THROW(options.value("nothing"), std::invalid_argument);
    std::map<std::string, Value> invalid;
    invalid["bad"] = Value();
    BOOST_CHECK_THROW(pv::data::IoOptions::fromValues(invalid), std::invalid_argument);
}
BOOST_AUTO_TEST_SUITE_END()
