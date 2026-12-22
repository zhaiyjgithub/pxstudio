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

#ifndef PXCORE_UTIL_VALUE_H
#define PXCORE_UTIL_VALUE_H

#include <cstdint>
#include <string>
#include <variant>

#include "strutil.h"

namespace pv {
namespace util {

/*
 * A small tagged value for the places that held a QVariant: option values that follow
 * a GVariant type (iooptions, inputimporter, export options) and settings. The
 * integer widths are kept apart because the code matches them against GVariant type
 * signatures ('y' 'n' 'q' 'i' 'u' 'x' 't'). An empty Value is "invalid" (QVariant()).
 */
class Value
{
public:
    enum class Type { Invalid, Bool, UInt8, Int16, UInt16, Int32, UInt32, Int64, UInt64, Double, String };

    Value() = default;
    Value(bool v) : _v(v) {}
    Value(uint8_t v) : _v(v) {}
    Value(int16_t v) : _v(v) {}
    Value(uint16_t v) : _v(v) {}
    Value(int32_t v) : _v(v) {}
    Value(uint32_t v) : _v(v) {}
    Value(int64_t v) : _v(v) {}
    Value(uint64_t v) : _v(v) {}
    Value(double v) : _v(v) {}
    Value(std::string v) : _v(std::move(v)) {}
    Value(const char *v) : _v(std::string(v ? v : "")) {}

    Type type() const { return static_cast<Type>(_v.index()); }
    bool is_valid() const { return _v.index() != 0; }
    bool is_integer() const
    {
        const Type t = type();
        return t >= Type::UInt8 && t <= Type::UInt64;
    }
    bool is_number() const { return is_integer() || type() == Type::Double; }
    bool is_string() const { return type() == Type::String; }
    bool is_bool() const { return type() == Type::Bool; }

    // QVariant-like conversions. An invalid value converts to false, 0, 0.0 and "".
    // `ok` (optional) tells whether the conversion was meaningful (a string that is
    // not a number, or an invalid value, is not).
    bool to_bool() const;
    int64_t to_int64(bool *ok = nullptr) const;
    uint64_t to_uint64(bool *ok = nullptr) const;
    double to_double(bool *ok = nullptr) const;
    std::string to_string() const;

    bool operator==(const Value &o) const { return _v == o._v; }
    bool operator!=(const Value &o) const { return !(*this == o); }

private:
    // The alternatives are in the order of Type.
    std::variant<std::monostate, bool, uint8_t, int16_t, uint16_t, int32_t, uint32_t, int64_t,
                 uint64_t, double, std::string> _v;
};

inline bool Value::to_bool() const
{
    switch (type()) {
    case Type::Invalid: return false;
    case Type::Bool: return std::get<bool>(_v);
    case Type::UInt8: return std::get<uint8_t>(_v) != 0;
    case Type::Int16: return std::get<int16_t>(_v) != 0;
    case Type::UInt16: return std::get<uint16_t>(_v) != 0;
    case Type::Int32: return std::get<int32_t>(_v) != 0;
    case Type::UInt32: return std::get<uint32_t>(_v) != 0;
    case Type::Int64: return std::get<int64_t>(_v) != 0;
    case Type::UInt64: return std::get<uint64_t>(_v) != 0;
    case Type::Double: return std::get<double>(_v) != 0;
    case Type::String: {
        const std::string s = to_lower(trim(std::get<std::string>(_v)));
        return !(s.empty() || s == "0" || s == "false");
    }
    }
    return false;
}

inline int64_t Value::to_int64(bool *ok) const
{
    bool good = true;
    int64_t out = 0;
    switch (type()) {
    case Type::Invalid: good = false; break;
    case Type::Bool: out = std::get<bool>(_v) ? 1 : 0; break;
    case Type::UInt8: out = std::get<uint8_t>(_v); break;
    case Type::Int16: out = std::get<int16_t>(_v); break;
    case Type::UInt16: out = std::get<uint16_t>(_v); break;
    case Type::Int32: out = std::get<int32_t>(_v); break;
    case Type::UInt32: out = std::get<uint32_t>(_v); break;
    case Type::Int64: out = std::get<int64_t>(_v); break;
    case Type::UInt64: out = static_cast<int64_t>(std::get<uint64_t>(_v)); break;
    case Type::Double: out = static_cast<int64_t>(std::get<double>(_v)); break;
    case Type::String: good = util::to_int64(std::get<std::string>(_v), out); break;
    }
    if (ok)
        *ok = good;
    return good ? out : 0;
}

inline uint64_t Value::to_uint64(bool *ok) const
{
    bool good = true;
    uint64_t out = 0;
    if (type() == Type::String) {
        good = util::to_uint64(std::get<std::string>(_v), out);
    } else if (type() == Type::UInt64) {
        out = std::get<uint64_t>(_v);
    } else {
        out = static_cast<uint64_t>(to_int64(&good));
    }
    if (ok)
        *ok = good;
    return good ? out : 0;
}

inline double Value::to_double(bool *ok) const
{
    bool good = true;
    double out = 0;
    switch (type()) {
    case Type::Double: out = std::get<double>(_v); break;
    case Type::String: good = util::to_double(std::get<std::string>(_v), out); break;
    case Type::UInt64: out = static_cast<double>(std::get<uint64_t>(_v)); break;
    default: out = static_cast<double>(to_int64(&good)); break;
    }
    if (ok)
        *ok = good;
    return good ? out : 0;
}

inline std::string Value::to_string() const
{
    switch (type()) {
    case Type::Invalid: return std::string();
    case Type::Bool: return std::get<bool>(_v) ? "true" : "false";
    case Type::UInt8: return int_to_string(std::get<uint8_t>(_v));
    case Type::Int16: return int_to_string(std::get<int16_t>(_v));
    case Type::UInt16: return int_to_string(std::get<uint16_t>(_v));
    case Type::Int32: return int_to_string(std::get<int32_t>(_v));
    case Type::UInt32: return int_to_string(std::get<uint32_t>(_v));
    case Type::Int64: return int_to_string(std::get<int64_t>(_v));
    case Type::UInt64: return uint_to_string(std::get<uint64_t>(_v));
    case Type::Double: return number(std::get<double>(_v), 'g', -1);
    case Type::String: return std::get<std::string>(_v);
    }
    return std::string();
}

} // namespace util
} // namespace pv

#endif // PXCORE_UTIL_VALUE_H
