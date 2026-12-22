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

#ifndef PXCORE_UTIL_STRUTIL_H
#define PXCORE_UTIL_STRUTIL_H

#include <cstddef>
#include <cstdint>
#include <string>
#include <type_traits>
#include <vector>

#if defined(__GNUC__) || defined(__clang__)
#define PXCORE_PRINTF_FORMAT(a, b) __attribute__((format(printf, a, b)))
#else
#define PXCORE_PRINTF_FORMAT(a, b)
#endif

/*
 * UTF-8 string helpers that replace the QString calls pxcore used. A std::string
 * holds UTF-8 text. Case conversion and trimming handle ASCII only: pxcore
 * applies them to ids, file extensions and numbers, never to user text.
 */
namespace pv {
namespace util {

// printf-style formatting into a std::string.
std::string format(const char *fmt, ...) PXCORE_PRINTF_FORMAT(1, 2);

// QString::split(sep, KeepEmptyParts / SkipEmptyParts). An empty `s` gives one empty
// part when empty parts are kept (as Qt does), none when they are skipped.
std::vector<std::string> split(const std::string &s, const std::string &sep,
                               bool keep_empty = true);
std::vector<std::string> split(const std::string &s, char sep, bool keep_empty = true);
std::string join(const std::vector<std::string> &parts, const std::string &sep);

// Removes ASCII whitespace (space, \t \n \v \f \r) at both ends (QString::trimmed).
std::string trim(const std::string &s);
std::string to_lower(std::string s);
std::string to_upper(std::string s);
bool starts_with(const std::string &s, const std::string &prefix);
bool ends_with(const std::string &s, const std::string &suffix);
// QString::contains(sub) and contains(sub, Qt::CaseInsensitive) (ASCII case folding).
bool contains(const std::string &s, const std::string &sub);
bool icontains(const std::string &s, const std::string &sub);
// Replaces every non-overlapping `from` (QString::replace(from, to)). Empty `from`
// leaves `s` unchanged.
std::string replace_all(std::string s, const std::string &from, const std::string &to);

// Number parsing with QString::toInt(&ok, base) and toDouble(&ok) semantics in the C
// locale: surrounding whitespace is allowed, a sign is allowed, group separators and
// trailing garbage fail, overflow fails. to_uint* refuse any minus sign; base 0 reads
// 0x, 0b and 0 prefixes; to_double also reads "inf" and "nan" and refuses a non-zero
// text that underflows to 0. `out` is only written on success.
bool to_int(const std::string &s, int &out, int base = 10);
bool to_int64(const std::string &s, int64_t &out, int base = 10);
bool to_uint(const std::string &s, unsigned &out, int base = 10);
bool to_uint64(const std::string &s, uint64_t &out, int base = 10);
bool to_double(const std::string &s, double &out);

// QString::number(double, format, precision) in the C locale; `fmt` is 'g', 'f' or 'e'
// (or upper case). Non-finite values give "inf", "-inf", "nan". A negative `prec`
// asks for the shortest text that reads back as the same double (Qt's
// QLocale::FloatingPointShortest).
std::string number(double v, char fmt = 'g', int prec = 6);

// QString::number(integer, base) and the zero or space padded QString::arg(n, width,
// base, fill). `width` pads on the left up to that many characters; a minus sign
// counts toward the width and stays in front of zero padding. Digits above 9 are
// lower case.
std::string int_to_string(int64_t v, int base = 10, int width = 0, char fill = ' ');
std::string uint_to_string(uint64_t v, int base = 10, int width = 0, char fill = ' ');

// Number of Unicode code points (QString::size() counted UTF-16 units; the two agree
// for the BMP, characters above it count 1 here and 2 there). Stray continuation bytes
// are not counted.
size_t utf8_length(const std::string &s);

// QByteArray::fromHex: pairs of hex digits (either case) become bytes; characters that
// are not hex digits are skipped, and a trailing single digit is dropped.
std::string from_hex(const std::string &hex);

// QString::arg: replaces the %1..%99 markers of `tmpl`, the lowest marker number with
// args[0], the next with args[1] and so on (every occurrence of a marker gets the same
// text; the substituted text is not scanned again). Markers beyond the arguments stay.
std::string substitute(const std::string &tmpl, const std::vector<std::string> &args);

namespace detail {
inline std::string arg_text(const std::string &s) { return s; }
inline std::string arg_text(const char *s) { return s ? std::string(s) : std::string(); }
inline std::string arg_text(double v) { return number(v, 'g', 6); }
inline std::string arg_text(float v) { return number(static_cast<double>(v), 'g', 6); }
template <typename T,
          typename std::enable_if<std::is_integral<T>::value && std::is_signed<T>::value, int>::type = 0>
std::string arg_text(T v)
{
    return int_to_string(static_cast<int64_t>(v));
}
template <typename T,
          typename std::enable_if<std::is_integral<T>::value && !std::is_signed<T>::value, int>::type = 0>
std::string arg_text(T v)
{
    return uint_to_string(static_cast<uint64_t>(v));
}
} // namespace detail

// QString(tmpl).arg(a).arg(b)... in one call: arg("%1: %2", name, 5).
template <typename... A>
std::string arg(const std::string &tmpl, const A &...a)
{
    return substitute(tmpl, std::vector<std::string>{detail::arg_text(a)...});
}

} // namespace util
} // namespace pv

#endif // PXCORE_UTIL_STRUTIL_H
