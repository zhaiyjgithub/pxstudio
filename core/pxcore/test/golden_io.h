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
/*
 * Reader for the golden data files written by golden/gen/gen_golden.cpp: one case per
 * line, fields separated by TAB, with \\ \t \n \r and \xNN escapes.
 */
#ifndef PXCORE_TEST_GOLDEN_IO_H
#define PXCORE_TEST_GOLDEN_IO_H

#include <fstream>
#include <string>
#include <vector>

#ifndef PXCORE_GOLDEN_DIR
#error "PXCORE_GOLDEN_DIR must name core/pxcore/test/golden"
#endif

namespace golden {

inline std::string golden_path(const std::string &name)
{
    return std::string(PXCORE_GOLDEN_DIR) + "/" + name;
}

inline std::string unescape(const std::string &s)
{
    std::string out;
    for (size_t i = 0; i < s.size(); i++) {
        if (s[i] != '\\' || i + 1 >= s.size()) {
            out += s[i];
            continue;
        }
        const char c = s[++i];
        if (c == 't')
            out += '\t';
        else if (c == 'n')
            out += '\n';
        else if (c == 'r')
            out += '\r';
        else if (c == 'x' && i + 2 < s.size()) {
            out += static_cast<char>(std::stoi(s.substr(i + 1, 2), nullptr, 16));
            i += 2;
        } else
            out += c;
    }
    return out;
}

// All lines of a golden file, each split into its unescaped fields.
inline std::vector<std::vector<std::string>> read_cases(const std::string &name)
{
    std::vector<std::vector<std::string>> rows;
    std::ifstream in(golden_path(name), std::ios::binary);
    std::string line;
    while (std::getline(in, line)) {
        std::vector<std::string> fields;
        size_t from = 0;
        while (true) {
            const size_t at = line.find('\t', from);
            fields.push_back(unescape(line.substr(from, at == std::string::npos ? std::string::npos : at - from)));
            if (at == std::string::npos)
                break;
            from = at + 1;
        }
        rows.push_back(std::move(fields));
    }
    return rows;
}

} // namespace golden

#endif // PXCORE_TEST_GOLDEN_IO_H
