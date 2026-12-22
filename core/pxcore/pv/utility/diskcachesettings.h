#pragma once

#include <cstdint>
#include "../util/value.h"

#include <string>
#include "../util/paths.h"
#include "../util/settings.h"
#include "../util/strutil.h"

namespace pv {
namespace utility {

struct DiskCacheSettings {
    bool enabled = false;
    uint64_t ram_limit_gb = 4; // 0 = 32 MB test window
    uint64_t disk_limit_gb = 256; // 0 = unlimited
    std::string spill_dir;

    void load()
    {
        pv::util::Settings s(pv::util::Settings::default_path());
        using pv::util::Value;
        enabled = s.value("diskcache/enabled", Value(enabled)).to_bool();
        ram_limit_gb = s.value("diskcache/ram_limit_gb", Value(ram_limit_gb)).to_uint64();
        disk_limit_gb = s.value("diskcache/disk_limit_gb", Value(disk_limit_gb)).to_uint64();
        spill_dir = s.value("diskcache/spill_dir", Value(pv::util::temp_dir())).to_string();
    }

    void save() const
    {
        pv::util::Settings s(pv::util::Settings::default_path());
        using pv::util::Value;
        s.set_value("diskcache/enabled", Value(enabled));
        s.set_value("diskcache/ram_limit_gb", Value(ram_limit_gb));
        s.set_value("diskcache/disk_limit_gb", Value(disk_limit_gb));
        s.set_value("diskcache/spill_dir", Value(spill_dir));
    }

    static std::string format_ram_limit_text(uint64_t gb)
    {
        return gb == 0 ? std::string("32 MB") : format_gb_text(gb);
    }

    static std::string format_disk_limit_text(uint64_t gb)
    {
        return gb == 0 ? std::string("Unlimited") : format_gb_text(gb);
    }

    static uint64_t stream_sample_limit(uint64_t disk_limit_gb,
                                        uint64_t channel_count)
    {
        if (disk_limit_gb == 0 || channel_count == 0)
            return 0;

        return disk_limit_gb * 1024ULL * 1024ULL * 1024ULL * 8 /
               channel_count;
    }

    static bool parse_ram_limit_text(const std::string& text, uint64_t& out_gb)
    {
        std::string t = normalized_size_text(text);
        if (t == "32mb") {
            out_gb = 0;
            return true;
        }
        return parse_positive_gb(t, out_gb);
    }

    static bool parse_disk_limit_text(const std::string& text, uint64_t& out_gb)
    {
        std::string t = normalized_size_text(text);
        if (t == "unlimited") {
            out_gb = 0;
            return true;
        }
        return parse_positive_gb(t, out_gb);
    }

private:
    static std::string normalized_size_text(const std::string& text)
    {
        std::string t = pv::util::to_lower(pv::util::trim(text));
        t = pv::util::replace_all(t, " ", "");
        return t;
    }

        static bool parse_positive_gb(const std::string& normalized, uint64_t& out_gb)
    {
        std::string digits = normalized;
        if (pv::util::ends_with(digits, "gb"))
            digits.resize(digits.size() - 2);
        if (digits.empty())
            return false;
        uint64_t value = 0;
        if (!pv::util::to_uint64(digits, value) || value == 0)
            return false;
        out_gb = value;
        return true;
    }

    static std::string format_gb_text(uint64_t gb)
    {
        if (gb >= 1024 && gb % 1024 == 0)
            return pv::util::uint_to_string(gb / 1024) + " TB";
        return pv::util::uint_to_string(gb) + " GB";
    }
};

} // namespace utility
} // namespace pv
