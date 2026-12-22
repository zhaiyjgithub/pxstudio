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
 * File compatibility against the golden data of the base (Qt) build: the .dsl that the
 * current code saves from the golden fixture, the .dsc and decoders text it writes, and
 * what it reads back from the golden .dsl.
 *
 * A .dsl is a zip file. Zip entry timestamps change on every save, and so does the
 * "trigger time" line of the header (the session time in ms). The comparison therefore
 * works on the unpacked entries and masks exactly that one header line; every other byte
 * of every entry (header, decoders, session, the sample chunks) is compared.
 *
 * Run once per mode ("save", "load"): libsigrok is initialised once per process.
 *
 * The event spin in golden_fixture.h is the only Qt use; it moves to pv::util with the
 * dispatcher.
 */
#include <cstdint>
#include <stdio.h>
#include <map>
#include <regex>
#include <string>
#include <vector>
#include "pv/util/eventloop.h"
#include <minizip/unzip.h>
#include "golden/golden_fixture.h"
#include "golden_io.h"
#include "pv/util/json.h"
#include "pv/util/paths.h"
#include "pv/util/tempdir.h"

static int g_failures = 0;
static int g_checks = 0;

static bool check_impl(bool ok, const char *expr, int line)
{
    g_checks++;
    if (!ok) {
        g_failures++;
        fprintf(stderr, "%s:%d: CHECK failed: %s\n", __FILE__, line, expr);
    }
    return ok;
}
#define CHECK(cond) check_impl((cond), #cond, __LINE__)

struct Entry
{
    std::string name;
    std::string data;
};

static bool read_zip(const std::string &path, std::vector<Entry> &out)
{
    unzFile zf = unzOpen64(path.c_str());
    if (!zf)
        return false;
    bool ok = unzGoToFirstFile(zf) == UNZ_OK;
    while (ok) {
        char name[256] = {0};
        unz_file_info64 info;
        if (unzGetCurrentFileInfo64(zf, &info, name, sizeof name, nullptr, 0, nullptr, 0) != UNZ_OK
            || unzOpenCurrentFile(zf) != UNZ_OK) {
            ok = false;
            break;
        }
        Entry e;
        e.name = name;
        std::vector<char> buf(info.uncompressed_size);
        int n = buf.empty() ? 0 : unzReadCurrentFile(zf, buf.data(), static_cast<unsigned>(buf.size()));
        unzCloseCurrentFile(zf);
        if (n < 0 || static_cast<size_t>(n) != buf.size()) {
            ok = false;
            break;
        }
        e.data.assign(buf.begin(), buf.end());
        out.push_back(std::move(e));
        const int next = unzGoToNextFile(zf);
        if (next == UNZ_END_OF_LIST_OF_FILE)
            break;
        ok = next == UNZ_OK;
    }
    unzClose(zf);
    return ok;
}

// The one masked field: the session time in the header.
static std::string mask_header(const std::string &header)
{
    static const std::regex trigger_time("trigger time = [0-9-]+");
    return std::regex_replace(header, trigger_time, "trigger time = <masked>");
}

static const Entry *find(const std::vector<Entry> &v, const std::string &name)
{
    for (const auto &e : v)
        if (e.name == name)
            return &e;
    return nullptr;
}

int main(int argc, char **argv)
{
    if (argc < 4) {
        fprintf(stderr, "usage: %s <resources dir> <lib dir> save|load\n", argv[0]);
        return 2;
    }
    pv::util::EventLoop loop;
    pv::util::EventLoop::set_instance(&loop);
    const std::string resources = argv[1], lib = argv[2];
    // One mode per process: libsigrok cannot be initialised twice in a process.
    const std::string mode = argv[3];
    const std::string golden_dsl = golden::golden_path("session.dsl");
    pv::util::TempDir tmp("pxcore-file-compat");
    if (!CHECK(tmp.is_valid()))
        return 1;

    std::string dsc;
    CHECK(pv::util::read_file(golden::golden_path("session.dsc"), dsc));
    std::vector<Entry> want;
    CHECK(read_zip(golden_dsl, want));
    CHECK(want.size() > 3);

    if (mode == "save") {
    // ---- save again: the same entries, byte for byte (header time masked) ----
    const std::string fresh_path = tmp.file_path("fresh.dsl");
    CHECK(golden::save_fixture(resources, lib, dsc, fresh_path));
    std::vector<Entry> got;
    CHECK(read_zip(fresh_path, got));
    if (CHECK(got.size() == want.size())) {
        for (size_t i = 0; i < want.size(); i++) {
            CHECK(got[i].name == want[i].name);
            const bool header = want[i].name == "header";
            const bool same = header ? mask_header(got[i].data) == mask_header(want[i].data)
                                     : got[i].data == want[i].data;
            if (!CHECK(same))
                fprintf(stderr, "  entry %s differs\n", want[i].name.c_str());
        }
    }

    // ---- the text files: read golden, write again, same bytes ----
    const Entry *session = find(want, "session");
    const Entry *decoders = find(want, "decoders");
    if (CHECK(session != nullptr) && CHECK(decoders != nullptr)) {
        CHECK(session->data == dsc);
        pv::util::Json j;
        std::string error;
        if (CHECK(pv::util::parse(dsc, j, &error)))
            CHECK(pv::util::dump_indented(j) == dsc);
        pv::util::Json d;
        if (CHECK(pv::util::parse(decoders->data, d, &error)))
            CHECK(pv::util::dump_indented(d) == decoders->data);
    }

    }
    if (mode == "load") {
    // ---- read the golden .dsl with the current code and save what was read ----
    const std::string again_path = tmp.file_path("again.dsl");
    uint64_t samples = 0;
    CHECK(golden::resave_file(resources, lib, golden_dsl, dsc, again_path, samples));
    const Entry *header = find(want, "header");
    if (CHECK(header != nullptr)) {
        const std::string key = "total samples = ";
        const size_t at = header->data.find(key);
        CHECK(at != std::string::npos);
        if (at != std::string::npos)
            CHECK(samples == std::stoull(header->data.substr(at + key.size())));
    }
    std::vector<Entry> again;
    CHECK(read_zip(again_path, again));
    int chunks = 0;
    for (const auto &e : want) {
        if (e.name.compare(0, 2, "L-") != 0)
            continue;
        const Entry *other = find(again, e.name);
        if (CHECK(other != nullptr))
            CHECK(other->data == e.data);
        chunks++;
    }
    CHECK(chunks == 16);
    }

    printf("%d checks, %d failures\n", g_checks, g_failures);
    return g_failures == 0 ? 0 : 1;
}
