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

#include "strutil.h"

#include <algorithm>
#include <cerrno>
#include <climits>
#include <clocale>
#include <cmath>
#include <cstdarg>
#include <cstdio>
#include <cstdlib>
#include <cstring>

namespace pv {
namespace util {

namespace {

bool is_space(char c)
{
    return c == ' ' || (c >= '\t' && c <= '\r');
}

// Applies the locale's decimal point to a text with '.', so strtod reads it back.
std::string localize_point(const std::string &s)
{
    const struct lconv *lc = std::localeconv();
    if (!lc || !lc->decimal_point || std::strcmp(lc->decimal_point, ".") == 0)
        return s;
    std::string out;
    for (char c : s) {
        if (c == '.')
            out += lc->decimal_point;
        else
            out += c;
    }
    return out;
}

// The decimal point of a snprintf result back to '.'.
std::string unlocalize_point(std::string s)
{
    const struct lconv *lc = std::localeconv();
    if (!lc || !lc->decimal_point || std::strcmp(lc->decimal_point, ".") == 0)
        return s;
    const std::string point = lc->decimal_point;
    const size_t at = s.find(point);
    if (at != std::string::npos)
        s.replace(at, point.size(), ".");
    return s;
}

int digit_value(char c)
{
    if (c >= '0' && c <= '9')
        return c - '0';
    if (c >= 'a' && c <= 'z')
        return c - 'a' + 10;
    if (c >= 'A' && c <= 'Z')
        return c - 'A' + 10;
    return 99;
}

// Parses an integer: optional whitespace, optional sign, digits (and 0x for base 16
// or base 0 detection like QString), optional whitespace. Magnitude is returned in
// `mag`; `neg` tells the sign.
bool parse_integer(const std::string &in, int base, bool &neg, uint64_t &mag)
{
    size_t b = 0, e = in.size();
    while (b < e && is_space(in[b]))
        b++;
    while (e > b && is_space(in[e - 1]))
        e--;
    if (b == e)
        return false;
    neg = false;
    if (in[b] == '+' || in[b] == '-') {
        neg = in[b] == '-';
        b++;
    }
    if (b == e)
        return false;
    if (base == 0) {
        if (e - b > 2 && in[b] == '0' && (in[b + 1] == 'x' || in[b + 1] == 'X')) {
            base = 16;
            b += 2;
        } else if (e - b > 2 && in[b] == '0' && (in[b + 1] == 'b' || in[b + 1] == 'B')) {
            base = 2;
            b += 2;
        } else if (e - b > 1 && in[b] == '0') {
            base = 8;
            b += 1;
        } else {
            base = 10;
        }
    } else if (base == 16 && e - b > 2 && in[b] == '0' && (in[b + 1] == 'x' || in[b + 1] == 'X')) {
        b += 2;
    }
    if (base < 2 || base > 36 || b == e)
        return false;
    mag = 0;
    for (size_t i = b; i < e; i++) {
        const int d = digit_value(in[i]);
        if (d >= base)
            return false;
        if (mag > (UINT64_MAX - static_cast<uint64_t>(d)) / static_cast<uint64_t>(base))
            return false;
        mag = mag * static_cast<uint64_t>(base) + static_cast<uint64_t>(d);
    }
    return true;
}

// The shortest 1..17 significant digits that read back as `v`: digits and the decimal
// exponent such that v = 0.d1d2d3... * 10^decpt (the layout of Qt's own conversion).
void shortest_digits(double v, std::string &digits, int &decpt)
{
    char buf[64];
    for (int p = 1; p <= 17; p++) {
        std::snprintf(buf, sizeof buf, "%.*e", p - 1, v);
        if (std::strtod(buf, nullptr) == v || p == 17)
            break;
    }
    // buf is d.ddde[+-]xx
    std::string s = unlocalize_point(buf);
    const size_t epos = s.find('e');
    const int exp10 = std::atoi(s.c_str() + epos + 1);
    std::string mant = s.substr(0, epos);
    digits.clear();
    for (char c : mant)
        if (c >= '0' && c <= '9')
            digits += c;
    while (digits.size() > 1 && digits.back() == '0')
        digits.pop_back();
    decpt = exp10 + 1;
}

} // namespace

std::string format(const char *fmt, ...)
{
    va_list ap;
    va_start(ap, fmt);
    va_list cp;
    va_copy(cp, ap);
    const int n = std::vsnprintf(nullptr, 0, fmt, cp);
    va_end(cp);
    std::string out;
    if (n > 0) {
        out.resize(static_cast<size_t>(n) + 1);
        std::vsnprintf(&out[0], out.size(), fmt, ap);
        out.resize(static_cast<size_t>(n));
    }
    va_end(ap);
    return out;
}

std::vector<std::string> split(const std::string &s, const std::string &sep, bool keep_empty)
{
    std::vector<std::string> parts;
    if (sep.empty()) {
        if (!s.empty() || keep_empty)
            parts.push_back(s);
        return parts;
    }
    size_t from = 0;
    while (true) {
        const size_t at = s.find(sep, from);
        const std::string part = s.substr(from, at == std::string::npos ? std::string::npos : at - from);
        if (!part.empty() || keep_empty)
            parts.push_back(part);
        if (at == std::string::npos)
            break;
        from = at + sep.size();
    }
    return parts;
}

std::vector<std::string> split(const std::string &s, char sep, bool keep_empty)
{
    return split(s, std::string(1, sep), keep_empty);
}

std::string join(const std::vector<std::string> &parts, const std::string &sep)
{
    std::string out;
    for (size_t i = 0; i < parts.size(); i++) {
        if (i)
            out += sep;
        out += parts[i];
    }
    return out;
}

std::string trim(const std::string &s)
{
    size_t b = 0, e = s.size();
    while (b < e && is_space(s[b]))
        b++;
    while (e > b && is_space(s[e - 1]))
        e--;
    return s.substr(b, e - b);
}

std::string to_lower(std::string s)
{
    for (char &c : s)
        if (c >= 'A' && c <= 'Z')
            c = static_cast<char>(c - 'A' + 'a');
    return s;
}

std::string to_upper(std::string s)
{
    for (char &c : s)
        if (c >= 'a' && c <= 'z')
            c = static_cast<char>(c - 'a' + 'A');
    return s;
}

bool starts_with(const std::string &s, const std::string &prefix)
{
    return s.size() >= prefix.size() && s.compare(0, prefix.size(), prefix) == 0;
}

bool ends_with(const std::string &s, const std::string &suffix)
{
    return s.size() >= suffix.size()
        && s.compare(s.size() - suffix.size(), suffix.size(), suffix) == 0;
}

bool contains(const std::string &s, const std::string &sub)
{
    return s.find(sub) != std::string::npos;
}

bool icontains(const std::string &s, const std::string &sub)
{
    return to_lower(s).find(to_lower(sub)) != std::string::npos;
}

std::string replace_all(std::string s, const std::string &from, const std::string &to)
{
    if (from.empty())
        return s;
    size_t at = 0;
    while ((at = s.find(from, at)) != std::string::npos) {
        s.replace(at, from.size(), to);
        at += to.size();
    }
    return s;
}

bool to_int64(const std::string &s, int64_t &out, int base)
{
    bool neg = false;
    uint64_t mag = 0;
    if (!parse_integer(s, base, neg, mag))
        return false;
    if (neg) {
        if (mag > static_cast<uint64_t>(INT64_MAX) + 1)
            return false;
        out = mag == static_cast<uint64_t>(INT64_MAX) + 1 ? INT64_MIN
                                                          : -static_cast<int64_t>(mag);
    } else {
        if (mag > static_cast<uint64_t>(INT64_MAX))
            return false;
        out = static_cast<int64_t>(mag);
    }
    return true;
}

bool to_int(const std::string &s, int &out, int base)
{
    int64_t v = 0;
    if (!to_int64(s, v, base) || v < INT_MIN || v > INT_MAX)
        return false;
    out = static_cast<int>(v);
    return true;
}

bool to_uint64(const std::string &s, uint64_t &out, int base)
{
    bool neg = false;
    uint64_t mag = 0;
    if (!parse_integer(s, base, neg, mag))
        return false;
    // Qt rejects every minus sign for unsigned types, "-0" included.
    if (neg)
        return false;
    out = mag;
    return true;
}

bool to_uint(const std::string &s, unsigned &out, int base)
{
    uint64_t v = 0;
    if (!to_uint64(s, v, base) || v > UINT_MAX)
        return false;
    out = static_cast<unsigned>(v);
    return true;
}

bool to_double(const std::string &in, double &out)
{
    const std::string s = trim(in);
    if (s.empty())
        return false;
    size_t i = 0;
    bool neg = false;
    if (s[i] == '+' || s[i] == '-') {
        neg = s[i] == '-';
        i++;
    }
    // Qt reads "inf" and "nan" in any case (nan takes no sign) and nothing longer.
    const std::string rest = to_lower(s.substr(i));
    if (rest == "inf") {
        out = neg ? -HUGE_VAL : HUGE_VAL;
        return true;
    }
    if (rest == "nan" && i == 0) {
        out = std::nan("");
        return true;
    }
    // [digits][.digits][e[+-]digits] with at least one mantissa digit.
    size_t p = i;
    size_t int_digits = 0, frac_digits = 0;
    while (p < s.size() && s[p] >= '0' && s[p] <= '9') {
        p++;
        int_digits++;
    }
    if (p < s.size() && s[p] == '.') {
        p++;
        while (p < s.size() && s[p] >= '0' && s[p] <= '9') {
            p++;
            frac_digits++;
        }
    }
    if (int_digits + frac_digits == 0)
        return false;
    if (p < s.size() && (s[p] == 'e' || s[p] == 'E')) {
        p++;
        if (p < s.size() && (s[p] == '+' || s[p] == '-'))
            p++;
        size_t exp_digits = 0;
        while (p < s.size() && s[p] >= '0' && s[p] <= '9') {
            p++;
            exp_digits++;
        }
        if (exp_digits == 0)
            return false;
    }
    if (p != s.size())
        return false;
    const std::string text = localize_point(s);
    errno = 0;
    const double v = std::strtod(text.c_str(), nullptr);
    // Overflow to infinity and underflow of a non-zero text to 0 are failures (Qt reports
    // ok = false); a denormal result is accepted.
    if (std::isinf(v))
        return false;
    if (v == 0) {
        for (size_t k = i; k < p && s[k] != 'e' && s[k] != 'E'; k++)
            if (s[k] >= '1' && s[k] <= '9')
                return false;
    }
    out = v;
    return true;
}

std::string number(double v, char fmt, int prec)
{
    if (std::isnan(v))
        return "nan";
    if (std::isinf(v))
        return v < 0 ? "-inf" : "inf";
    const char lower = static_cast<char>(fmt | 0x20);
    const bool upper = fmt != lower;
    std::string out;
    if (prec < 0) {
        // Shortest round-trip digits. Like Qt, 'g' takes the exponent form only when it
        // is strictly shorter than the plain form (1e-04, but 0.001 and 0.0001234);
        // 'f' and 'e' always use their own form.
        std::string digits;
        int decpt = 0;
        if (v == 0) {
            digits = "0";
            decpt = 1;
        } else {
            shortest_digits(std::fabs(v), digits, decpt);
        }
        const bool negative = std::signbit(v);
        const int n = static_cast<int>(digits.size());
        std::string exp_text = digits.substr(0, 1);
        if (n > 1)
            exp_text += "." + digits.substr(1);
        {
            const int e = decpt - 1;
            char eb[16];
            std::snprintf(eb, sizeof eb, "e%c%02d", e < 0 ? '-' : '+', e < 0 ? -e : e);
            exp_text += eb;
        }
        std::string plain_text;
        if (decpt <= 0)
            plain_text = "0." + std::string(static_cast<size_t>(-decpt), '0') + digits;
        else if (decpt >= n)
            plain_text = digits + std::string(static_cast<size_t>(decpt - n), '0');
        else
            plain_text = digits.substr(0, static_cast<size_t>(decpt)) + "." + digits.substr(static_cast<size_t>(decpt));
        bool exp_form = lower == 'e';
        if (lower == 'g')
            exp_form = exp_text.size() < plain_text.size();
        const std::string &body = exp_form ? exp_text : plain_text;
        out = (negative ? "-" : "") + body;
    } else {
        // printf rounds an exact tie (2.5 to 0 places) to even, Qt away from zero. On a tie
        // the value is moved one ulp away from zero, which decides the rounding only.
        const std::string f = std::string("%.*") + lower;
        const int digits = lower == 'f' ? prec : (lower == 'g' ? (prec < 1 ? 1 : prec) - 1 : prec);
        char exact[1500];
        std::snprintf(exact, sizeof exact, lower == 'f' ? "%.*f" : "%.*e", digits + 40, v);
        std::string e = unlocalize_point(exact);
        const size_t point = e.find('.');
        const size_t mant_end = e.find('e');
        bool tie = false;
        if (point != std::string::npos) {
            const size_t first = point + 1 + static_cast<size_t>(digits);
            const size_t last = mant_end == std::string::npos ? e.size() : mant_end;
            if (first < last && e[first] == '5') {
                tie = true;
                for (size_t k = first + 1; k < last; k++)
                    if (e[k] != '0')
                        tie = false;
            }
        }
        const double used = tie ? std::nextafter(v, v < 0 ? -HUGE_VAL : HUGE_VAL) : v;
        char buf[512];
        std::snprintf(buf, sizeof buf, f.c_str(), prec, used);
        out = unlocalize_point(buf);
    }
    if (upper)
        for (char &c : out)
            if (c >= 'a' && c <= 'z')
                c = static_cast<char>(c - 'a' + 'A');
    return out;
}

std::string uint_to_string(uint64_t v, int base, int width, char fill)
{
    if (base < 2 || base > 36)
        base = 10;
    std::string s;
    do {
        const int d = static_cast<int>(v % static_cast<uint64_t>(base));
        s += static_cast<char>(d < 10 ? '0' + d : 'a' + d - 10);
        v /= static_cast<uint64_t>(base);
    } while (v);
    std::reverse(s.begin(), s.end());
    if (width > 0 && s.size() < static_cast<size_t>(width))
        s.insert(0, static_cast<size_t>(width) - s.size(), fill);
    return s;
}

std::string int_to_string(int64_t v, int base, int width, char fill)
{
    if (v >= 0)
        return uint_to_string(static_cast<uint64_t>(v), base, width, fill);
    const uint64_t mag = static_cast<uint64_t>(-(v + 1)) + 1;
    std::string digits = uint_to_string(mag, base, 0, fill);
    const size_t total = digits.size() + 1;
    if (width > 0 && total < static_cast<size_t>(width)) {
        const size_t pad = static_cast<size_t>(width) - total;
        if (fill == '0')
            return "-" + std::string(pad, '0') + digits;
        return std::string(pad, fill) + "-" + digits;
    }
    return "-" + digits;
}

size_t utf8_length(const std::string &s)
{
    size_t n = 0;
    for (unsigned char c : s)
        if ((c & 0xC0) != 0x80)
            n++;
    return n;
}

std::string from_hex(const std::string &hex)
{
    std::string out;
    int high = -1;
    for (char c : hex) {
        int v;
        if (c >= '0' && c <= '9')
            v = c - '0';
        else if (c >= 'a' && c <= 'f')
            v = c - 'a' + 10;
        else if (c >= 'A' && c <= 'F')
            v = c - 'A' + 10;
        else
            continue;
        if (high < 0) {
            high = v;
        } else {
            out += static_cast<char>((high << 4) | v);
            high = -1;
        }
    }
    return out;
}

std::string substitute(const std::string &tmpl, const std::vector<std::string> &args)
{
    // First pass: which marker numbers occur, in ascending order.
    std::vector<int> numbers;
    auto marker_at = [&](size_t i, int &n, size_t &len) -> bool {
        if (tmpl[i] != '%' || i + 1 >= tmpl.size() || tmpl[i + 1] < '0' || tmpl[i + 1] > '9')
            return false;
        n = tmpl[i + 1] - '0';
        len = 2;
        if (i + 2 < tmpl.size() && tmpl[i + 2] >= '0' && tmpl[i + 2] <= '9') {
            n = n * 10 + (tmpl[i + 2] - '0');
            len = 3;
        }
        return true;
    };
    for (size_t i = 0; i < tmpl.size(); i++) {
        int n;
        size_t len;
        if (marker_at(i, n, len)) {
            bool seen = false;
            for (int x : numbers)
                seen = seen || x == n;
            if (!seen)
                numbers.push_back(n);
            i += len - 1;
        }
    }
    std::sort(numbers.begin(), numbers.end());
    std::string out;
    for (size_t i = 0; i < tmpl.size(); i++) {
        int n;
        size_t len;
        if (marker_at(i, n, len)) {
            const size_t at = static_cast<size_t>(std::find(numbers.begin(), numbers.end(), n) - numbers.begin());
            if (at < args.size())
                out += args[at];
            else
                out += tmpl.substr(i, len);
            i += len - 1;
        } else {
            out += tmpl[i];
        }
    }
    return out;
}

} // namespace util
} // namespace pv
