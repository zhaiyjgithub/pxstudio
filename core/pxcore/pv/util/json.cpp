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

#include "json.h"

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <vector>

#include "strutil.h"

namespace pv {
namespace util {

namespace {

// UTF-16 code units of a UTF-8 (or WTF-8) string; invalid bytes become U+FFFD.
std::vector<char16_t> to_utf16(const std::string &s)
{
    std::vector<char16_t> out;
    const size_t n = s.size();
    size_t i = 0;
    while (i < n) {
        const unsigned char c = static_cast<unsigned char>(s[i]);
        uint32_t cp = 0xFFFD;
        size_t len = 1;
        if (c < 0x80) {
            cp = c;
        } else if (c >= 0xC2 && c <= 0xDF && i + 1 < n) {
            cp = ((c & 0x1Fu) << 6) | (static_cast<unsigned char>(s[i + 1]) & 0x3Fu);
            len = 2;
        } else if (c >= 0xE0 && c <= 0xEF && i + 2 < n) {
            cp = ((c & 0x0Fu) << 12) | ((static_cast<unsigned char>(s[i + 1]) & 0x3Fu) << 6)
                | (static_cast<unsigned char>(s[i + 2]) & 0x3Fu);
            len = 3;
        } else if (c >= 0xF0 && c <= 0xF4 && i + 3 < n) {
            cp = ((c & 0x07u) << 18) | ((static_cast<unsigned char>(s[i + 1]) & 0x3Fu) << 12)
                | ((static_cast<unsigned char>(s[i + 2]) & 0x3Fu) << 6)
                | (static_cast<unsigned char>(s[i + 3]) & 0x3Fu);
            len = 4;
        }
        i += len;
        if (cp >= 0x10000) {
            cp -= 0x10000;
            out.push_back(static_cast<char16_t>(0xD800 + (cp >> 10)));
            out.push_back(static_cast<char16_t>(0xDC00 + (cp & 0x3FF)));
        } else {
            out.push_back(static_cast<char16_t>(cp));
        }
    }
    return out;
}

bool key_less(const std::string *a, const std::string *b)
{
    // Pure ASCII keys (nearly all of them) compare as bytes.
    bool ascii = true;
    for (unsigned char c : *a)
        if (c >= 0x80) { ascii = false; break; }
    if (ascii)
        for (unsigned char c : *b)
            if (c >= 0x80) { ascii = false; break; }
    if (ascii)
        return *a < *b;
    const auto x = to_utf16(*a), y = to_utf16(*b);
    return std::lexicographical_compare(x.begin(), x.end(), y.begin(), y.end());
}

void write_string(const std::string &s, std::string &out)
{
    static const char hex[] = "0123456789abcdef";
    auto u_escape = [&](unsigned v) {
        out += "\\u";
        out += hex[(v >> 12) & 0xF];
        out += hex[(v >> 8) & 0xF];
        out += hex[(v >> 4) & 0xF];
        out += hex[v & 0xF];
    };
    out += '"';
    const size_t n = s.size();
    for (size_t i = 0; i < n; i++) {
        const unsigned char c = static_cast<unsigned char>(s[i]);
        switch (c) {
        case '"': out += "\\\""; break;
        case '\\': out += "\\\\"; break;
        case '\b': out += "\\b"; break;
        case '\f': out += "\\f"; break;
        case '\n': out += "\\n"; break;
        case '\r': out += "\\r"; break;
        case '\t': out += "\\t"; break;
        default:
            if (c < 0x20) {
                u_escape(c);
            } else if (c == 0xED && i + 2 < n && (static_cast<unsigned char>(s[i + 1]) & 0xE0) == 0xA0) {
                // WTF-8 encoded lone surrogate U+D800..U+DFFF.
                const unsigned v = 0xD000u | ((static_cast<unsigned char>(s[i + 1]) & 0x3Fu) << 6)
                    | (static_cast<unsigned char>(s[i + 2]) & 0x3Fu);
                u_escape(v);
                i += 2;
            } else {
                out += static_cast<char>(c);
            }
        }
    }
    out += '"';
}

std::string double_text(double d)
{
    // Integral values inside the int64 range print as integers (-0.0 as 0).
    if (d == std::floor(d) && d >= -9223372036854775808.0 && d < 9223372036854775808.0)
        return int_to_string(static_cast<int64_t>(d));
    return number(d, 'g', -1);
}

void write_value(const Json &j, bool indented, int level, std::string &out)
{
    auto indent = [&](int n) {
        if (indented)
            out.append(static_cast<size_t>(n) * 4, ' ');
    };
    switch (j.type()) {
    case Json::value_t::null:
    case Json::value_t::discarded:
        out += "null";
        break;
    case Json::value_t::boolean:
        out += j.get<bool>() ? "true" : "false";
        break;
    case Json::value_t::number_integer:
        out += int_to_string(j.get<int64_t>());
        break;
    case Json::value_t::number_unsigned: {
        const uint64_t u = j.get<uint64_t>();
        if (u <= static_cast<uint64_t>(INT64_MAX))
            out += uint_to_string(u);
        else
            out += double_text(static_cast<double>(u));
        break;
    }
    case Json::value_t::number_float: {
        const double d = j.get<double>();
        out += std::isfinite(d) ? double_text(d) : "null";
        break;
    }
    case Json::value_t::string:
        write_string(j.get_ref<const std::string &>(), out);
        break;
    case Json::value_t::binary:
        out += "null";
        break;
    case Json::value_t::array: {
        out += indented ? "[\n" : "[";
        const size_t n = j.size();
        for (size_t i = 0; i < n; i++) {
            indent(level + 1);
            write_value(j[i], indented, level + 1, out);
            if (i + 1 < n)
                out += indented ? ",\n" : ",";
            else if (indented)
                out += '\n';
        }
        indent(level);
        out += ']';
        break;
    }
    case Json::value_t::object: {
        out += indented ? "{\n" : "{";
        std::vector<const std::string *> keys;
        keys.reserve(j.size());
        for (auto it = j.begin(); it != j.end(); ++it)
            keys.push_back(&it.key());
        std::stable_sort(keys.begin(), keys.end(), key_less);
        for (size_t i = 0; i < keys.size(); i++) {
            indent(level + 1);
            write_string(*keys[i], out);
            out += indented ? ": " : ":";
            write_value(j.at(*keys[i]), indented, level + 1, out);
            if (i + 1 < keys.size())
                out += indented ? ",\n" : ",";
            else if (indented)
                out += '\n';
        }
        indent(level);
        out += '}';
        break;
    }
    }
}

} // namespace

std::string dump_compact(const Json &j)
{
    std::string out;
    write_value(j, false, 0, out);
    return out;
}

std::string dump_indented(const Json &j)
{
    std::string out;
    write_value(j, true, 0, out);
    out += '\n';
    return out;
}

namespace {
const Json &null_json()
{
    static const Json v;
    return v;
}
} // namespace

const Json &json_member(const Json &obj, const std::string &key)
{
    if (!obj.is_object())
        return null_json();
    const auto it = obj.find(key);
    return it == obj.end() ? null_json() : *it;
}

bool json_contains(const Json &obj, const std::string &key)
{
    return obj.is_object() && obj.find(key) != obj.end();
}

std::string json_string(const Json &v)
{
    return v.is_string() ? v.get<std::string>() : std::string();
}

int json_int(const Json &v, int def)
{
    if (!v.is_number())
        return def;
    const double d = v.get<double>();
    if (d >= -2147483648.0 && d <= 2147483647.0 && static_cast<double>(static_cast<int>(d)) == d)
        return static_cast<int>(d);
    return def;
}

double json_double(const Json &v, double def)
{
    return v.is_number() ? v.get<double>() : def;
}

bool json_bool(const Json &v, bool def)
{
    return v.is_boolean() ? v.get<bool>() : def;
}

const Json &json_array(const Json &v)
{
    static const Json empty = Json::array();
    return v.is_array() ? v : empty;
}

const Json &json_object(const Json &v)
{
    static const Json empty = Json::object();
    return v.is_object() ? v : empty;
}

bool parse(const std::string &text, Json &out, std::string *error)
{
    auto fail = [&](const char *why) {
        if (error)
            *error = why;
        return false;
    };
    // A leading UTF-8 byte order mark is skipped (by the parser, as Qt does).
    Json parsed = Json::parse(text, nullptr, false);
    if (parsed.is_discarded())
        return fail("not valid JSON");
    if (!parsed.is_object() && !parsed.is_array())
        return fail("the document is not an object or an array");
    out = std::move(parsed);
    return true;
}

} // namespace util
} // namespace pv
