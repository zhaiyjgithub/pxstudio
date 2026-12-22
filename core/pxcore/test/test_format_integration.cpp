/*
 * This file is part of the PXTOOL project.
 *
 * Copyright (C) 2026 DreamSourceLab <support@dreamsourcelab.com>
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 2 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>.
 */

#define BOOST_TEST_MODULE DSViewFormatIntegration
#include <string>
#include "../pv/util/strutil.h"
#include "../pv/util/paths.h"
#include "../pv/util/value.h"
#include "../pv/util/tempdir.h"
#include <map>
#include <cstdint>
#include <boost/test/included/unit_test.hpp>

#include <array>
#include <cstring>
#include <vector>



#include <chrono>
#include <thread>
#include "pv/util/eventloop.h"


#include <zlib.h>

#include "pv/ZipMaker.h"
#include "pv/data/inputimporter.h"
#include "pv/data/formatcapability.h"
#include "pv/data/logicsnapshot.h"
#include "pv/sigsession.h"
#include "pv/storesession.h"

extern "C" {
#include "minilzo/minilzo.h"
}

namespace {

class HeadlessApplication final {
public:
    HeadlessApplication()
    {
        static int argc = 1;
        static char program_name[] = "DSView-format-integration-test";
        static char *argv[] = {program_name, nullptr};
        (void)argc;
        (void)argv;
        pv::util::EventLoop::set_instance(&loop_);
    }

private:
    pv::util::EventLoop loop_;
};

HeadlessApplication headless_application;

class HeadlessSessionCallback final : public ISessionCallback {
public:
    void session_error() override {}
    void session_save() override {}
    void data_updated() override { ++data_updated_count; }
    void update_capture() override {}
    void cur_snap_samplerate_changed() override {}
    void signals_changed() override {}
    void receive_trigger(uint64_t) override {}
    void frame_ended() override { ++frame_ended_count; }
    void frame_began() override { ++frame_began_count; }
    void show_region(uint64_t, uint64_t, bool) override {}
    void show_wait_trigger() override {}
    void repeat_hold(int) override {}
    void decode_done() override {}
    void receive_data_len(uint64_t) override {}
    void receive_header() override { ++header_count; }
    void trigger_message(int) override {}
    void delay_prop_msg(const std::string &) override {}

    unsigned int data_updated_count = 0;
    unsigned int frame_began_count = 0;
    unsigned int header_count = 0;
    unsigned int frame_ended_count = 0;
};

class TestSessionDataGetter final : public ISessionDataGetter {
public:
    bool genSessionData(std::string &data) override
    {
        data = "{}";
        return true;
    }
};

struct CanonicalSession {
    HeadlessSessionCallback callback;
    std::unique_ptr<pv::SigSession> session = std::make_unique<pv::SigSession>();
    pv::data::ImportResult result;

};

CanonicalSession &canonicalSession();

std::unique_ptr<CanonicalSession> importCanonicalSession()
{
    auto capture = std::make_unique<CanonicalSession>();
    BOOST_REQUIRE(capture->session->init());
    capture->session->set_callback(&capture->callback);
    capture->session->set_as_current();

    const std::string file_name = std::string(DSVIEW_FORMAT_FIXTURE_PATH);
    pv::data::CsvImportPlan plan;
    BOOST_REQUIRE(pv::data::estimateDsViewCsvImportPlan(file_name, plan));

    const sr_input_module *module = sr_input_find("csv");
    BOOST_REQUIRE(module != nullptr);
    const sr_option **definitions = sr_input_options_get(module);
    BOOST_REQUIRE(definitions != nullptr);
    pv::data::IoOptions options(definitions);
    pv::data::applyDsViewCsvImportPlan(options, plan);
    sr_input_options_free(definitions);

    capture->result = pv::data::InputImporter::importFile(
        *capture->session, std::string("csv"), file_name, options);
    return capture;
}

std::unique_ptr<CanonicalSession> importGenerated(const std::string &format_id,
                                                   const std::string &path)
{
    (void)canonicalSession();
    auto capture = std::make_unique<CanonicalSession>();
    capture->session->set_callback(&capture->callback);
    capture->session->set_as_current();
    std::map<std::string, pv::util::Value> values;
    values.emplace(std::string("numchannels"), 8);
    values.emplace(std::string("samplerate"), uint64_t(1000000));
    capture->result = pv::data::InputImporter::importFile(
        *capture->session, format_id, path, pv::data::IoOptions::fromValues(values));
    return capture;
}

std::unique_ptr<CanonicalSession> importGenerated(const std::string &format_id,
                                                   const std::string &path,
                                                   std::map<std::string, pv::util::Value> values)
{
    (void)canonicalSession();
    auto capture = std::make_unique<CanonicalSession>();
    capture->session->set_callback(&capture->callback);
    capture->session->set_as_current();
    capture->result = pv::data::InputImporter::importFile(
        *capture->session, format_id, path, pv::data::IoOptions::fromValues(values));
    return capture;
}

std::string writeFixture(pv::util::TempDir &temporary, const std::string &name,
                     const std::string &bytes)
{
    const std::string path = temporary.file_path(name);
        BOOST_REQUIRE(pv::util::write_file(path, bytes));
    return path;
}

std::string writeMsoArchive(pv::util::TempDir &temporary, const std::string &name)
{
    const std::string path = temporary.file_path(name);
    const std::string header =
        "[version]\n"
        "version = 3\n"
        "[header]\n"
        "device mode = 3\n"
        "capturefile = data\n"
        "total samples = 64\n"
        "mso logic samples = 64\n"
        "mso logic probes = 1\n"
        "mso logic blocks = 1\n"
        "mso analog samples = 4\n"
        "mso analog probes = 1\n"
        "mso analog blocks = 1\n"
        "mso analog bits = 16\n"
        "samplerate = 1 MHz\n"
        "logic probe0 = D0\n"
        "analog probe0 = A0\n";
    const std::string logic(8, static_cast<char>(0x55));
    const std::string analog = pv::util::from_hex("34127856bc9af0de");
    const std::string session("{}");
    const std::string decoders("[]");

    ZipMaker archive;
    const std::string native_path = path;
    BOOST_REQUIRE(archive.CreateNew(native_path.c_str(), false));
    BOOST_REQUIRE(archive.AddFromBuffer("header", header.data(), header.size()));
    BOOST_REQUIRE(archive.AddFromBuffer("session", session.data(), session.size()));
    BOOST_REQUIRE(archive.AddFromBuffer("decoders", decoders.data(), decoders.size()));
    BOOST_REQUIRE(archive.AddFromBuffer("L-0/0", logic.data(), logic.size()));
    BOOST_REQUIRE(archive.AddFromBuffer("A-0/0", analog.data(), analog.size()));
    BOOST_REQUIRE(archive.Close());
    return path;
}

ds_device_handle addMsoArchiveDevice(const std::string &path)
{
    BOOST_REQUIRE_EQUAL(ds_device_from_file(path.c_str()), SR_OK);
    ds_device_base_info *devices = nullptr;
    int count = 0;
    BOOST_REQUIRE_EQUAL(ds_get_device_list(&devices, &count), SR_OK);
    BOOST_REQUIRE(devices != nullptr);
    BOOST_REQUIRE(count > 0);
    const ds_device_handle handle = devices[count - 1].handle;
    free(devices);
    return handle;
}

void waitForCaptureEnd(HeadlessSessionCallback &callback)
{
    for (int attempt = 0; attempt < 100 && callback.frame_ended_count == 0; ++attempt) {
        pv::util::process_events();
        std::this_thread::sleep_for(std::chrono::milliseconds(10));
    }
    BOOST_REQUIRE_EQUAL(callback.frame_ended_count, 1U);
}

void appendU32(std::string &data, uint32_t value)
{
    for (int shift = 0; shift < 32; shift += 8)
        data.push_back(static_cast<char>((value >> shift) & 0xff));
}

void appendU64(std::string &data, uint64_t value)
{
    for (int shift = 0; shift < 64; shift += 8)
        data.push_back(static_cast<char>((value >> shift) & 0xff));
}

void appendDouble(std::string &data, double value)
{
    uint64_t bits = 0;
    static_assert(sizeof(bits) == sizeof(value), "double must be 64-bit");
    std::memcpy(&bits, &value, sizeof(bits));
    appendU64(data, bits);
}

std::string saleaeFixture()
{
    std::string data("<SALEAE>");
    appendU32(data, 0);
    appendU32(data, 0);
    appendU32(data, 0);
    appendDouble(data, 0.0);
    appendDouble(data, 4e-6);
    appendU64(data, 3);
    appendDouble(data, 1e-6);
    appendDouble(data, 2e-6);
    appendDouble(data, 3e-6);
    return data;
}

std::string isfFixture()
{
    std::string data;
    data.append("NR_PT 3;YOFF 0;YZERO 0;YMULT 1;XINCR 0.5;");
    data.append("BYT_NR 1;BYT_OR LSB;BN_FMT RI;ENCDG BIN;");
    data.append("WFID \"CH1,DC\";CURVE #13");
    data.append(pv::util::from_hex("000102"));
    return data;
}

std::string trace32Fixture()
{
    std::string data(0x50, '\0');
    const std::string name("trace32 power integrator data");
    std::copy(name.begin(), name.end(), data.begin());
    data[0x20] = 0x01;
    data[0x36] = 0x08;
    data[0x38] = 28;
    data[0x3c] = 0x02;
    data[0x40] = 0x02;
    std::string first(28, '\0');
    std::string second(28, '\0');
    first[0x08] = 0x01;
    second[0x00] = 0x01;
    data.append(first);
    data.append(second);
    return data;
}

std::string stfFixture()
{
    std::string raw;
    std::string compressed(1600, '\0');
    lzo_uint compressed_size = compressed.size();
    std::vector<unsigned char> workmem(LZO1X_1_MEM_COMPRESS);

    appendU32(raw, 0); appendU32(raw, 1); appendU64(raw, 0);
    appendU64(raw, 447); appendU64(raw, 448);
    for (int cluster = 0; cluster < 64; ++cluster)
        appendU64(raw, static_cast<uint64_t>(cluster * 7));
    for (int cluster = 0; cluster < 64; ++cluster)
        for (int sample = 0; sample < 7; ++sample) {
            const uint16_t value = ((cluster * 7 + sample) & 1) ? 1 : 0;
            raw.push_back(static_cast<char>(value & 0xff));
            raw.push_back(static_cast<char>(value >> 8));
        }
    BOOST_REQUIRE_EQUAL(raw.size(), 1440);
    BOOST_REQUIRE_EQUAL(lzo1x_1_compress(
        reinterpret_cast<const unsigned char *>(raw.data()), raw.size(),
        reinterpret_cast<unsigned char *>(compressed.data()), &compressed_size,
        workmem.data()), 0);
    compressed.resize(static_cast<int>(compressed_size));

    std::string data("Sigma Test File", 16);
    data.append("TestFirstTS=0\r\nTestLengthTS=447\r\n");
    data.append("Sigma.ClockSource=ClockScheme=0;Period=1\r\n");
    data.append("Sigma.SigmaInputs=A0\r\n");
    data.append("Traces.Traces=Type=Input:Caption=D0:Input0=0\r\n");
    data.push_back('\0');
    appendU32(data, static_cast<uint32_t>(compressed.size()));
    appendU32(data, crc32(0, reinterpret_cast<const Bytef *>(compressed.data()), compressed.size()));
    data.append(compressed);
    appendU32(data, 0xffffffffu); appendU32(data, 0);
    return data;
}

std::string logicportFixture()
{
    const char dc1 = '\x11';
    std::string data;
    data += "Version"; data += dc1; data += "1.2"; data += dc1;
    data += "123"; data += dc1;
    data += " CAUTION: Do not change the contents of this file.\r\n";
    data += "SampleData"; data += dc1; data += "1"; data += dc1; data += "2\r\n";
    data += "{\r\nD0,Count\r\n0,1\r\n1,1\r\n}\r\n";
    data += "AcquiredSamplePeriod"; data += dc1; data += "1e-6\r\n";
    data += "AcquiredChannelList"; data += dc1; data += "True\r\n";
    data += "InvertedChannelList"; data += dc1; data += "False\r\n";
    data += "Signals"; data += dc1; data += "D0\r\n";
    data += "NotesString/"; data += dc1; data += "\r\n";
    data += dc1; data += "/\r\n";
    return data;
}

CanonicalSession &canonicalSession()
{
    static std::unique_ptr<CanonicalSession> capture = importCanonicalSession();
    BOOST_REQUIRE_MESSAGE(capture->result.ok, capture->result.error);
    return *capture;
}

void assertCanonicalLogic(pv::SigSession &session)
{
    BOOST_CHECK_EQUAL(session.cur_samplerate(), 1000000ULL);
    BOOST_CHECK_EQUAL(session.cur_samplelimits(), 1024ULL);

    auto *snapshot = dynamic_cast<pv::data::LogicSnapshot *>(
        session.get_snapshot(SR_CHANNEL_LOGIC));
    BOOST_REQUIRE(snapshot != nullptr);
    BOOST_CHECK_EQUAL(snapshot->get_sample_count(), 1024ULL);

    const auto &session_signals = session.get_signals();
    BOOST_CHECK_EQUAL(session_signals.size(), 8U);
    for (int channel = 0; channel < 8; ++channel) {
        BOOST_CHECK_EQUAL(snapshot->get_sample(0, channel), false);
        BOOST_CHECK_EQUAL(snapshot->get_sample(1, channel), true);
    }
}

std::string exportCanonical(const std::string &format_id, pv::util::TempDir &temporary)
{
    auto &source = canonicalSession();
    const auto formats = pv::data::exportFormats();
    const auto *format = pv::data::findFormatById(formats, format_id);
    BOOST_REQUIRE(format != nullptr);

    const std::string suffix = format->extensions.empty()
        ? format_id
        : format->extensions.front();
    const std::string path = temporary.file_path(std::string("canonical.") + suffix);
    pv::StoreSession store(source.session.get());
    store.setSelectedOutputFormatId(format_id);
    store.setOutputFileName(path);
    BOOST_REQUIRE_MESSAGE(store.export_start(), store.error());
    store.wait();
    BOOST_REQUIRE_MESSAGE(store.error().empty(), store.error());
    BOOST_REQUIRE(pv::util::file_size(path) > 0);
    return path;
}

} // namespace

BOOST_AUTO_TEST_CASE(store_session_uses_explicit_output_file_name)
{
    pv::StoreSession store(nullptr);
    pv::util::TempDir temporary;
    BOOST_REQUIRE(temporary.is_valid());

    const std::string path = temporary.file_path(std::string("capture.vcd"));
    store.setOutputFileName(path);

    BOOST_CHECK_EQUAL(store.GetFileName(), path);
}

BOOST_AUTO_TEST_CASE(mso_archive_round_trip_replays_logic_and_analog)
{
    auto &canonical = canonicalSession();
    struct RestoreCurrentSession {
        pv::SigSession *session;
        ~RestoreCurrentSession() { session->set_as_current(); }
    } restore_current{canonical.session.get()};
    pv::util::TempDir temporary;
    BOOST_REQUIRE(temporary.is_valid());

    HeadlessSessionCallback callback;
    pv::SigSession session;
    session.set_callback(&callback);
    session.set_as_current();
    const ds_device_handle handle = addMsoArchiveDevice(
        writeMsoArchive(temporary, std::string("mso-source.pxs")));
    BOOST_REQUIRE(session.set_device(handle));
    session.set_as_current();
    BOOST_REQUIRE_EQUAL(session.get_device()->get_work_mode(), MSO);
    BOOST_REQUIRE(session.start_capture(true));
    waitForCaptureEnd(callback);

    BOOST_CHECK_EQUAL(callback.header_count, 1U);
    BOOST_CHECK_EQUAL(session.get_ch_num(SR_CHANNEL_LOGIC), 1);
    BOOST_CHECK_EQUAL(session.get_ch_num(SR_CHANNEL_ANALOG), 1);

    auto *logic = dynamic_cast<pv::data::LogicSnapshot *>(
        session.get_snapshot(SR_CHANNEL_LOGIC));
    auto *analog = dynamic_cast<pv::data::AnalogSnapshot *>(
        session.get_snapshot(SR_CHANNEL_ANALOG));
    BOOST_REQUIRE(logic != nullptr);
    BOOST_REQUIRE(analog != nullptr);
    BOOST_CHECK_EQUAL(logic->get_sample_count(), 64ULL);
    BOOST_CHECK(logic->get_sample(0, 0));
    BOOST_CHECK(!logic->get_sample(1, 0));
    BOOST_CHECK_EQUAL(analog->get_sample_count(), 4ULL);
    BOOST_CHECK_EQUAL(analog->get_unit_bytes(), 2U);
    BOOST_CHECK_EQUAL(analog->sample_as_double(0, 0), 0x1234);

    TestSessionDataGetter getter;
    pv::StoreSession store(&session);
    store._sessionDataGetter = &getter;
    const std::string saved_path = temporary.file_path(std::string("mso-saved.pxs"));
    store.setOutputFileName(saved_path);
    BOOST_REQUIRE_MESSAGE(store.save_start(), store.error());
    store.wait();
    BOOST_REQUIRE_MESSAGE(store.error().empty(), store.error());
    BOOST_REQUIRE(pv::util::file_size(saved_path) > 0);
    HeadlessSessionCallback restored_callback;
    pv::SigSession restored;
    restored.set_callback(&restored_callback);
    restored.set_as_current();
    BOOST_REQUIRE(restored.set_device(addMsoArchiveDevice(saved_path)));
    restored.set_as_current();
    BOOST_REQUIRE(restored.start_capture(true));
    waitForCaptureEnd(restored_callback);

    BOOST_CHECK_EQUAL(restored.get_ch_num(SR_CHANNEL_LOGIC), 1);
    BOOST_CHECK_EQUAL(restored.get_ch_num(SR_CHANNEL_ANALOG), 1);
    auto *restored_logic = dynamic_cast<pv::data::LogicSnapshot *>(
        restored.get_snapshot(SR_CHANNEL_LOGIC));
    auto *restored_analog = dynamic_cast<pv::data::AnalogSnapshot *>(
        restored.get_snapshot(SR_CHANNEL_ANALOG));
    BOOST_REQUIRE(restored_logic != nullptr);
    BOOST_REQUIRE(restored_analog != nullptr);
    BOOST_CHECK_EQUAL(restored_logic->get_sample_count(), 64ULL);
    BOOST_CHECK(restored_logic->get_sample(0, 0));
    BOOST_CHECK_EQUAL(restored_analog->get_sample_count(), 4ULL);
    BOOST_CHECK_EQUAL(restored_analog->get_unit_bytes(), 2U);
    BOOST_CHECK_EQUAL(restored_analog->sample_as_double(0, 3), 0xdef0);
}

BOOST_AUTO_TEST_CASE(canonical_csv_imports_as_expected_logic_capture)
{
    auto &capture = canonicalSession();
    assertCanonicalLogic(*capture.session);
}

BOOST_AUTO_TEST_CASE(binary_export_writes_canonical_capture)
{
    pv::util::TempDir temporary;
    BOOST_REQUIRE(temporary.is_valid());
    const std::string path = exportCanonical(std::string("binary"), temporary);
    BOOST_CHECK_EQUAL(pv::util::file_size(path), 1024);
}

BOOST_AUTO_TEST_CASE(binary_export_import_round_trips_canonical_logic)
{
    pv::util::TempDir temporary;
    BOOST_REQUIRE(temporary.is_valid());
    const std::string path = exportCanonical(std::string("binary"), temporary);
        std::string contents;
    BOOST_REQUIRE(pv::util::read_file(path, contents));
    const std::string bytes = contents.substr(0, 4);
    BOOST_TEST(static_cast<unsigned int>(static_cast<unsigned char>(bytes[0])) == 0U);
    BOOST_TEST(static_cast<unsigned int>(static_cast<unsigned char>(bytes[1])) == 0xffU);
    const auto imported = importGenerated(std::string("binary"), path);
    BOOST_REQUIRE_MESSAGE(imported->result.ok, imported->result.error);
    BOOST_CHECK_EQUAL(imported->callback.header_count, 1U);
    BOOST_CHECK_EQUAL(imported->callback.frame_began_count, 1U);
    assertCanonicalLogic(*imported->session);
}

BOOST_AUTO_TEST_CASE(chronovu_export_writes_full_la8_container)
{
    pv::util::TempDir temporary;
    BOOST_REQUIRE(temporary.is_valid());
    const std::string path = exportCanonical(std::string("chronovu-la8"), temporary);
    BOOST_CHECK_EQUAL(pv::util::file_size(path), 8 * 1024 * 1024 + 5);
        std::string contents;
    BOOST_REQUIRE(pv::util::read_file(path, contents));
    BOOST_REQUIRE(contents.size() >= 8 * 1024 * 1024);
    const std::string header = contents.substr(8 * 1024 * 1024, 5);
    BOOST_REQUIRE_EQUAL(header.size(), 5);
    BOOST_CHECK_EQUAL(static_cast<unsigned char>(header[0]), 99U);
    BOOST_CHECK(header.substr(1) == std::string(4, '\0'));
}

BOOST_AUTO_TEST_CASE(chronovu_export_import_preserves_canonical_logic_prefix)
{
    pv::util::TempDir temporary;
    BOOST_REQUIRE(temporary.is_valid());
    const std::string path = exportCanonical(std::string("chronovu-la8"), temporary);
    const auto imported = importGenerated(std::string("chronovu-la8"), path);
    BOOST_REQUIRE_MESSAGE(imported->result.ok, imported->result.error);

    auto *snapshot = dynamic_cast<pv::data::LogicSnapshot *>(
        imported->session->get_snapshot(SR_CHANNEL_LOGIC));
    BOOST_REQUIRE(snapshot != nullptr);
    BOOST_CHECK_EQUAL(imported->session->cur_samplerate(), 1000000ULL);
    BOOST_CHECK_EQUAL(imported->session->cur_samplelimits(), 8ULL * 1024 * 1024);
    BOOST_CHECK_EQUAL(snapshot->get_sample_count(), 8ULL * 1024 * 1024);
    for (int channel = 0; channel < 8; ++channel) {
        BOOST_CHECK_EQUAL(snapshot->get_sample(0, channel), false);
        BOOST_CHECK_EQUAL(snapshot->get_sample(1, channel), true);
        BOOST_CHECK_EQUAL(snapshot->get_sample(1023, channel), true);
        BOOST_CHECK_EQUAL(snapshot->get_sample(1024, channel), false);
    }
}

BOOST_AUTO_TEST_CASE(import_only_logic_formats_produce_waveforms)
{
    struct Fixture {
        std::string format;
        std::string name;
        std::string bytes;
        std::map<std::string, pv::util::Value> options;
        uint64_t minimum_samples;
        bool sample_zero_high;
        bool verify_sample_one;
        bool sample_one_high;
    };
    const std::array<Fixture, 5> fixtures = {{
        {std::string("saleae"), std::string("logic.logic"), saleaeFixture(),
         {{std::string("format"), std::string("logic2-digital")},
          {std::string("changed"), false}, {std::string("wordsize"), 8U},
          {std::string("samplerate"), uint64_t(1000000)}}, 3, false, true, true},
        {std::string("protocoldata"), std::string("uart.bin"), std::string(1, '\x41'),
         {{std::string("protocol"), std::string("uart")}}, 2, true, true, true},
        {std::string("logicport"), std::string("capture.lpf"), logicportFixture(),
         {}, 2, false, true, true},
        {std::string("trace32_ad"), std::string("capture.ad"), trace32Fixture(),
         {}, 1, true, false, false},
        {std::string("stf"), std::string("capture.stf"), stfFixture(),
         {}, 448, false, true, true},
    }};

    for (const Fixture &fixture : fixtures) {
        pv::util::TempDir temporary;
        BOOST_REQUIRE(temporary.is_valid());
        const auto imported = importGenerated(fixture.format,
            writeFixture(temporary, fixture.name, fixture.bytes), fixture.options);
        BOOST_REQUIRE_MESSAGE(imported->result.ok,
            fixture.format + ": " + imported->result.error);
        auto *snapshot = dynamic_cast<pv::data::LogicSnapshot *>(
            imported->session->get_snapshot(SR_CHANNEL_LOGIC));
        BOOST_REQUIRE(snapshot != nullptr);
        BOOST_CHECK_GE(snapshot->get_sample_count(), fixture.minimum_samples);
        BOOST_CHECK_MESSAGE(snapshot->get_sample(0, 0) == fixture.sample_zero_high,
            fixture.format + " sample 0 differs from fixture");
        if (fixture.verify_sample_one) {
            BOOST_CHECK_MESSAGE(snapshot->get_sample(1, 0) == fixture.sample_one_high,
                fixture.format + " sample 1 differs from fixture");
        }
    }
}

BOOST_AUTO_TEST_CASE(import_only_analog_formats_produce_samples)
{
    const std::array<std::string, 2> formats = {
        std::string("raw_analog"), std::string("isf")};
    const std::array<std::string, 2> fixtures = {
        pv::util::from_hex("0080ff"), isfFixture()};
    const std::map<std::string, pv::util::Value> raw_options = {
        {std::string("numchannels"), 1},
        {std::string("samplerate"), uint64_t(1234)},
        {std::string("format"), std::string("U8 (0..255)")}};

    for (size_t index = 0; index < formats.size(); ++index) {
        pv::util::TempDir temporary;
        BOOST_REQUIRE(temporary.is_valid());
        const auto imported = importGenerated(formats[index],
            writeFixture(temporary, std::string("capture.bin"), fixtures[index]),
            index == 0 ? raw_options : std::map<std::string, pv::util::Value>());
        BOOST_REQUIRE_MESSAGE(imported->result.ok, imported->result.error);
        auto *snapshot = dynamic_cast<pv::data::AnalogSnapshot *>(
            imported->session->get_snapshot(SR_CHANNEL_ANALOG));
        BOOST_REQUIRE(snapshot != nullptr);
        BOOST_CHECK_MESSAGE(snapshot->get_sample_count() == 3ULL,
            formats[index] + " sample count=" +
            std::to_string(snapshot->get_sample_count()));
    }
}

BOOST_AUTO_TEST_CASE(logic_export_only_formats_write_artifacts)
{
    const std::array<std::string, 7> formats = {
        std::string("ascii"), std::string("bits"), std::string("hex"),
        std::string("gnuplot"), std::string("wavedrom"),
        std::string("ols"), std::string("srzip")};
    for (const std::string &format_id : formats) {
        pv::util::TempDir temporary;
        BOOST_REQUIRE(temporary.is_valid());
        const std::string path = exportCanonical(format_id, temporary);
                std::string bytes;
        BOOST_REQUIRE(pv::util::read_file(path, bytes));
        BOOST_REQUIRE(!bytes.empty());
        if (format_id == std::string("srzip"))
            BOOST_CHECK(bytes.compare(0, 4, "PK\x03\x04") == 0);
        else if (format_id == std::string("wavedrom"))
            BOOST_CHECK(pv::util::contains(bytes, "signal"));
        else if (format_id == std::string("gnuplot"))
            BOOST_CHECK(pv::util::contains(bytes, "#"));
        else
            BOOST_CHECK(pv::util::contains(bytes, "0") || pv::util::contains(bytes, "1"));
    }
}
