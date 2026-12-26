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
 * InputImporter on a headless SigSession: the formats the other tests only
 * scan (null, logicport, trace32_ad, stf), a 16-bit WAV (wav.c's analog
 * packet once went out with an uninitialised status) and the stable failure
 * reasons the bridge hands to the UI.
 */
#include <algorithm>
#include <cstdint>
#include <map>
#include <stdio.h>
#include <string>
#include <vector>
#include <zlib.h>
#include "pv/util/eventloop.h"
#include <libsigrok.h>
#include "pv/sigsession.h"
#include "pv/data/inputimporter.h"
#include "pv/data/iooptions.h"
#include "pv/data/logicsnapshot.h"
#include "pv/util/paths.h"
#include "pv/util/strutil.h"
#include "pv/util/tempdir.h"
extern "C" {
#include "minilzo/minilzo.h"
}

static int g_failures = 0;
static bool check_impl(bool ok, const char *expr, int line)
{
    if (!ok) {
        g_failures++;
        fprintf(stderr, "%s:%d: CHECK failed: %s\n", __FILE__, line, expr);
    }
    return ok;
}
#define CHECK(cond) check_impl((cond), #cond, __LINE__)

class TestCallback : public ISessionCallback
{
public:
    void session_error() override {}
    void session_save() override {}
    void data_updated() override {}
    void update_capture() override {}
    void cur_snap_samplerate_changed() override {}
    void signals_changed() override {}
    void receive_trigger(uint64_t) override {}
    void frame_ended() override {}
    void frame_began() override {}
    void show_region(uint64_t, uint64_t, bool) override {}
    void show_wait_trigger() override {}
    void repeat_hold(int) override {}
    void decode_done() override {}
    void receive_data_len(uint64_t) override {}
    void receive_header() override {}
    void trigger_message(int) override {}
    void delay_prop_msg(const std::string &) override {}
};

static void appendU32(std::string &d, uint32_t v)
{
    for (int s = 0; s < 32; s += 8)
        d.push_back(static_cast<char>((v >> s) & 0xff));
}
static void appendU64(std::string &d, uint64_t v)
{
    for (int s = 0; s < 64; s += 8)
        d.push_back(static_cast<char>((v >> s) & 0xff));
}

static std::string trace32_fixture()
{
    std::string data(0x50, '\0');
    const std::string name("trace32 power integrator data");
    std::copy(name.begin(), name.end(), data.begin());
    data[0x20] = 0x01;
    data[0x36] = 0x08;
    data[0x38] = 28;
    data[0x3c] = 0x02;
    data[0x40] = 0x02;
    std::string first(28, '\0'), second(28, '\0');
    first[0x08] = 0x01;
    second[0x00] = 0x01;
    return data + first + second;
}

static std::string stf_fixture()
{
    std::string raw;
    std::string compressed(1600, '\0');
    lzo_uint size = compressed.size();
    std::vector<unsigned char> workmem(LZO1X_1_MEM_COMPRESS);
    appendU32(raw, 0); appendU32(raw, 1); appendU64(raw, 0);
    appendU64(raw, 447); appendU64(raw, 448);
    for (int cluster = 0; cluster < 64; ++cluster)
        appendU64(raw, static_cast<uint64_t>(cluster * 7));
    for (int cluster = 0; cluster < 64; ++cluster)
        for (int sample = 0; sample < 7; ++sample) {
            raw.push_back(static_cast<char>(((cluster * 7 + sample) & 1) ? 1 : 0));
            raw.push_back('\0');
        }
    if (lzo1x_1_compress(reinterpret_cast<const unsigned char *>(raw.data()), raw.size(),
            reinterpret_cast<unsigned char *>(compressed.data()), &size, workmem.data()) != 0)
        return std::string();
    compressed.resize(static_cast<size_t>(size));
    std::string data("Sigma Test File", 16);
    data.append("TestFirstTS=0\r\nTestLengthTS=447\r\n");
    data.append("Sigma.ClockSource=ClockScheme=0;Period=1\r\n");
    data.append("Sigma.SigmaInputs=A0\r\n");
    data.append("Traces.Traces=Type=Input:Caption=D0:Input0=0\r\n");
    data.push_back('\0');
    appendU32(data, static_cast<uint32_t>(compressed.size()));
    appendU32(data, crc32(0, reinterpret_cast<const Bytef *>(compressed.data()), compressed.size()));
    data.append(compressed);
    appendU32(data, 0xffffffffu);
    appendU32(data, 0);
    return data;
}

static std::string logicport_fixture()
{
    const char dc1 = '\x11';
    std::string d;
    d += "Version"; d += dc1; d += "1.2"; d += dc1;
    d += "123"; d += dc1;
    d += " CAUTION: Do not change the contents of this file.\r\n";
    d += "SampleData"; d += dc1; d += "1"; d += dc1; d += "2\r\n";
    d += "{\r\nD0,Count\r\n0,1\r\n1,1\r\n}\r\n";
    d += "AcquiredSamplePeriod"; d += dc1; d += "1e-6\r\n";
    d += "AcquiredChannelList"; d += dc1; d += "True\r\n";
    d += "InvertedChannelList"; d += dc1; d += "False\r\n";
    d += "Signals"; d += dc1; d += "D0\r\n";
    d += "NotesString/"; d += dc1; d += "\r\n";
    d += dc1; d += "/\r\n";
    return d;
}

static pv::data::ImportResult import_file(const std::string &format, const std::string &path,
    pv::data::IoOptions options = pv::data::IoOptions::fromValues({}),
    uint64_t *samples = nullptr)
{
    TestCallback callback;
    pv::SigSession session;
    session.set_callback(&callback);
    session.init();
    session.set_as_current();
    pv::data::ImportResult result =
        pv::data::InputImporter::importFile(session, format, path, options);
    if (samples) {
        auto *snapshot = dynamic_cast<pv::data::LogicSnapshot *>(
            session.get_snapshot(SR_CHANNEL_LOGIC));
        *samples = snapshot ? snapshot->get_sample_count() : 0;
    }
    return result;
}

int main()
{
    pv::util::EventLoop loop;
    pv::util::EventLoop::set_instance(&loop);

    pv::util::TempDir dir("pxcore-import-test");
    if (!dir.is_valid())
        return 2;
    auto write = [&](const char *name, const std::string &bytes) {
        const std::string path = dir.file_path(name);
        pv::util::write_file(path, bytes);
        return path;
    };

    uint64_t samples = 0;
    pv::data::ImportResult r;

    r = import_file("logicport", write("capture.lpf", logicport_fixture()),
        pv::data::IoOptions::fromValues({}), &samples);
    CHECK(r.ok);
    CHECK(samples >= 2);

    r = import_file("trace32_ad", write("capture.ad", trace32_fixture()),
        pv::data::IoOptions::fromValues({}), &samples);
    CHECK(r.ok);
    CHECK(samples >= 1);

    r = import_file("stf", write("capture.stf", stf_fixture()), pv::data::IoOptions::fromValues({}), &samples);
    CHECK(r.ok);
    CHECK(samples >= 448);

    {
        std::string wav("RIFF", 4);
        appendU32(wav, 36 + 2048);
        wav.append("WAVEfmt ", 8);
        appendU32(wav, 16);
        wav.append(std::string("\x01\x00\x01\x00", 4));
        appendU32(wav, 8000);
        appendU32(wav, 16000);
        wav.append(std::string("\x02\x00\x10\x00", 4));
        wav.append("data", 4);
        appendU32(wav, 2048);
        for (int i = 0; i < 1024; i++) {
            const uint16_t v = static_cast<uint16_t>(((i % 64) - 32) * 512);
            wav.push_back(static_cast<char>(v & 0xff));
            wav.push_back(static_cast<char>(v >> 8));
        }
        TestCallback callback;
        pv::SigSession session;
        session.set_callback(&callback);
        session.init();
        session.set_as_current();
        r = pv::data::InputImporter::importFile(session, "wav", write("tone.wav", wav), pv::data::IoOptions::fromValues({}));
        CHECK(r.ok);
        auto *snapshot = session.get_snapshot(SR_CHANNEL_ANALOG);
        CHECK(session.have_view_data());
        CHECK(snapshot && snapshot->get_sample_count() == 1024);
    }

    // The null module takes any input and never publishes a device.
    r = import_file("null", write("any.bin", "abc"));
    CHECK(!r.ok);
    CHECK(r.reason == "noDevice");

    const std::string file = write("any.bin", "abc");
    CHECK(import_file("", file).reason == "emptyFormat");
    CHECK(import_file("binary", "").reason == "emptyFile");
    CHECK(import_file("no-such-format", file).reason == "unsupportedFormat");
    CHECK(import_file("binary", dir.file_path("missing.bin")).reason == "openFailed");

    if (g_failures)
        fprintf(stderr, "%d checks failed\n", g_failures);
    return g_failures ? 1 : 0;
}
