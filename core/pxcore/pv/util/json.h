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

#ifndef PXCORE_UTIL_JSON_H
#define PXCORE_UTIL_JSON_H

#include <string>

#include <nlohmann/json.hpp>

/*
 * JSON for session files, settings and the RPC layer, on nlohmann_json (MIT, header
 * only). Session files (.dsc, the decoders entry of .dsl) were written by Qt's
 * QJsonDocument::toJson, and files written by one build are read by the other, so
 * the text is produced by a serializer that reproduces Qt's format exactly instead
 * of json::dump:
 *
 *  - object keys sorted in UTF-16 code unit order, whatever the insertion order;
 *  - Indented: 4 spaces, `"key": value`, one element per line, an empty object or
 *    array as "{" newline indent "}", and one newline at the end of the document;
 *    Compact: no whitespace at all and no trailing newline;
 *  - numbers: integers as decimal text; a double with an integral value inside the
 *    int64 range as an integer; any other finite double as the shortest text that
 *    reads back (see util::number, 'g' with the shorter of plain and exponent form);
 *    unsigned values above INT64_MAX as doubles; NaN and infinities as null;
 *  - strings: \" \\ \b \f \n \r \t, other control characters below 0x20 as \u00xx
 *    (lower case hex), a lone UTF-16 surrogate (WTF-8 bytes) as \uxxxx, everything
 *    else (including '/', U+007F and U+2028) as raw UTF-8.
 *
 * Differences of parse() from QJsonDocument::fromJson, all on malformed input: it is
 * strict where Qt is lenient (".5", "5.", raw control characters in strings, unknown
 * escapes such as "\x" and lone \ud800 escapes are refused). Like Qt it refuses a
 * document that is not an object or an array and invalid UTF-8, and it skips a
 * leading UTF-8 byte order mark.
 */
namespace pv {
namespace util {

using Json = nlohmann::json;

std::string dump_compact(const Json &j);
// Indented, with the trailing newline of QJsonDocument::Indented.
std::string dump_indented(const Json &j);

// QJsonObject::operator[] / QJsonArray::at and QJsonValue::toX(): a missing member, an
// element of the wrong type or a value of another type read as "undefined", which
// converts to "", 0, false, an empty array or an empty object. Conversions do not cross
// types (a string "5" is not 5). Measured on the Qt build: toInt gives the number only
// when it is an integral value inside the int range, else the default; toBool gives only
// a boolean.
const Json &json_member(const Json &obj, const std::string &key);
bool json_contains(const Json &obj, const std::string &key);
std::string json_string(const Json &v);
int json_int(const Json &v, int def = 0);
double json_double(const Json &v, double def = 0.0);
bool json_bool(const Json &v, bool def = false);
// The array (object) itself, or an empty one when `v` is something else.
const Json &json_array(const Json &v);
const Json &json_object(const Json &v);

// Parses `text` (an object or an array). On failure returns false, leaves `out`
// untouched and puts a short reason in `error` when given.
bool parse(const std::string &text, Json &out, std::string *error = nullptr);

} // namespace util
} // namespace pv

#endif // PXCORE_UTIL_JSON_H
