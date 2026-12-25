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
 * Headless SigSession test on the demo device. No widgets, no view: the
 * session runs on a pv::util::EventLoop and is observed through
 * the model layer (ViewState, measure) and the session-file decoder JSON.
 */

#include <cstdint>
#include <stdio.h>
#include <string.h>
#include <regex>
#include <set>
#include <string>
#include <vector>

#include "pv/util/eventloop.h"

#include <libsigrok.h>
#include <libsigrokdecode.h>

#include "pv/sigsession.h"
#include "pv/storesession.h"
#include "pv/model/dsosignal.h"
#include "pv/model/logicsignal.h"
#include "pv/model/decodetrace.h"
#include "pv/model/measure.h"
#include "pv/model/viewstate.h"
#include "pv/data/logicsnapshot.h"
#include "pv/data/decoderstack.h"
#include "pv/data/decode/decoder.h"
#include "pv/api/session_service.h"
#include "pv/config/appconfig.h"
#include "pv/util/json.h"
#include "pv/util/paths.h"
#include "pv/util/strutil.h"
#include "pv/util/tempdir.h"
#include "pv/util/timeutil.h"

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

#define REQUIRE(cond) do { \
    if (!check_impl((cond), #cond, __LINE__)) { finish(); return 1; } \
} while (0)

class TestCallback : public ISessionCallback
{
public:
    int frames_ended = 0;
    int signals_changed_count = 0;
    int data_updated_count = 0;
    int decode_done_count = 0;

    void session_error() override {}
    void session_save() override {}
    void data_updated() override { data_updated_count++; }
    void update_capture() override {}
    void cur_snap_samplerate_changed() override {}
    void signals_changed() override { signals_changed_count++; }
    void receive_trigger(uint64_t) override {}
    void frame_ended() override { frames_ended++; }
    void frame_began() override {}
    void show_region(uint64_t, uint64_t, bool) override {}
    void show_wait_trigger() override {}
    void repeat_hold(int) override {}
    void decode_done() override { decode_done_count++; }
    void receive_data_len(uint64_t) override {}
    void receive_header() override {}
    void trigger_message(int) override {}
    void delay_prop_msg(const std::string &) override {}
};

class TestSink : public IMessageSink
{
public:
    std::vector<std::pair<int, std::string>> messages;
    void post_message(int level, const std::string &text) override
    {
        messages.push_back({level, text});
    }
};

/* The session entry of a saved file (the bridge writes the same minimal
 * form; MainWindow wrote the full device/view configuration). */
class TestDataGetter : public ISessionDataGetter
{
public:
    bool genSessionData(std::string &str) override
    {
        str = "{\"Version\": 3}";
        return true;
    }
};

static pv::SigSession *g_session = nullptr;
/* The number in a DsoSignal::get_measure() text ("1.25mV", "10.00kHz", "50.00%"), in the unit
 * measure_value() uses; `tolerance` is its rounding (the text has two decimals of its unit). */
static bool text_number(const std::string &text, double &value, double &tolerance)
{
    static const std::regex re("^(-?[0-9.]+)(mV|V|nS|uS|mS|S|Hz|kHz|MHz|%|K|M)?$");
    std::smatch m;
    if (!std::regex_match(text, m, re))
        return false;
    const std::string unit = m[2].str();
    double mult = 1;
    if (unit == "mV" || unit == "mS")
        mult = 1e-3;
    else if (unit == "uS")
        mult = 1e-6;
    else if (unit == "nS")
        mult = 1e-9;
    else if (unit == "kHz" || unit == "K")
        mult = 1e3;
    else if (unit == "MHz" || unit == "M")
        mult = 1e6;
    double number = 0;
    pv::util::to_double(m[1].str(), number);
    value = number * mult;
    tolerance = mult * 0.0051;
    return true;
}

static void finish()
{
    if (g_session)
        g_session->uninit();
    printf("%d checks, %d failures\n", g_checks, g_failures);
}

template <typename Pred>
static bool spin_until(Pred pred, int timeout_ms)
{
    return pv::util::EventLoop::instance()->run_until(pred, timeout_ms, 20);
}

/* Edges around `sample` found by scanning raw samples, for comparison
 * with model::measure_logic_pulse(). */
static pv::model::LogicPulse brute_pulse(pv::data::LogicSnapshot *s, int ch, uint64_t sample)
{
    pv::model::LogicPulse p;
    const uint64_t n = s->get_ring_sample_count();
    p.samplerate = s->samplerate();

    const bool level = s->get_sample(sample, ch);
    uint64_t start = sample;
    while (start > 0 && s->get_sample(start - 1, ch) == level)
        start--;
    uint64_t mid = sample + 1;
    while (mid < n && s->get_sample(mid, ch) == level)
        mid++;
    if (mid >= n) {
        if (start == 0)
            return p;
        p.valid = true;
        p.start = start;
        p.mid = n;
        return p;
    }
    uint64_t end = mid + 1;
    while (end < n && s->get_sample(end, ch) != level)
        end++;
    p.valid = p.period_valid = true;
    p.start = start;
    p.mid = mid;
    p.end = end;
    return p;
}

int main(int argc, char **argv)
{
    if (argc < 3) {
        fprintf(stderr, "usage: %s <resources dir> <lib dir>\n", argv[0]);
        return 2;
    }

    pv::util::EventLoop loop;
    pv::util::EventLoop::set_instance(&loop);

    ds_set_user_data_dir(argv[1]);
    REQUIRE(srd_init(argv[2]) == SRD_OK);
    REQUIRE(srd_decoder_load_all() == SRD_OK);

    TestCallback callback;
    TestSink sink;
    pv::SigSession session;
    g_session = &session;
    session.set_callback(&callback);
    session.set_message_sink(&sink);
    REQUIRE(session.init());
    REQUIRE(session.set_default_device());

    DeviceAgent *dev = session.get_device();
    REQUIRE(dev->is_demo());
    if (dev->get_work_mode() != LOGIC)
        REQUIRE(session.switch_work_mode(LOGIC));
    REQUIRE(dev->get_work_mode() == LOGIC);
    CHECK(dev->set_config_string(SR_CONF_PATTERN_MODE, "random"));
    CHECK(dev->set_config_uint64(SR_CONF_SAMPLERATE, 1000000));
    CHECK(dev->set_config_uint64(SR_CONF_LIMIT_SAMPLES, 65536));
    session.init_signals();

    // ---- capture ----
    const auto &sigs = session.get_signals();
    REQUIRE(!sigs.empty());
    for (auto *s : sigs)
        CHECK(s->signal_type() == SR_CHANNEL_LOGIC);

    REQUIRE(session.start_capture(false));
    CHECK(spin_until([&]() { return !session.is_working(); }, 30000));

    pv::data::LogicSnapshot *logic = session.get_view_logic_snapshot();
    REQUIRE(logic != nullptr);
    const uint64_t n = logic->get_ring_sample_count();
    printf("captured %llu samples on %d signals at %llu Hz\n",
           (unsigned long long)n, (int)sigs.size(),
           (unsigned long long)session.cur_snap_samplerate());
    REQUIRE(n == 65536);
    CHECK(session.cur_snap_samplerate() == 1000000);
    CHECK(callback.data_updated_count > 0);

    // Saved now, reopened at the end (set_file).
    TestDataGetter data_getter;
    pv::util::TempDir scratch("pxcore-session-test");
    REQUIRE(scratch.is_valid());
    const std::string saved_file = scratch.file_path("pxcore_session_test.dsl");
    pv::util::remove_file(saved_file);
    {
        pv::StoreSession saver(&session);
        saver._sessionDataGetter = &data_getter;
        saver.setOutputFileName(saved_file);
        CHECK(saver.save_start());
        saver.wait();
        CHECK(saver.error().empty());
    }
    CHECK(pv::util::is_regular_file(saved_file));

    // ---- view state ----
    pv::model::ViewState *vs = session.view_state();
    int changes = 0;
    vs->on_changed = [&changes]() { changes++; };
    vs->set_width(1000);
    vs->auto_set_max_scale();
    CHECK(vs->offset() == 0);
    // Fit uses the session's sample limit (as View::auto_set_max_scale did),
    // so the captured samples always fit in the width.
    CHECK(vs->pixel2index(vs->width()) >= n * 0.99);
    CHECK(vs->pixel2index(vs->width()) >= session.cur_samplelimits() * 0.99);
    CHECK(vs->pixel2index(vs->width()) <= session.cur_samplelimits() * 1.01);
    CHECK(vs->index2pixel(0) == 0);

    const double fit_scale = vs->scale();
    vs->zoom(1);
    CHECK(vs->scale() < fit_scale);
    vs->zoom(-1);
    CHECK(vs->scale() <= fit_scale * 1.0001);
    CHECK(changes > 0);

    vs->show_region(1000, 2000, false);
    CHECK(vs->pixel2index(0) <= 1000.5);
    CHECK(vs->pixel2index(vs->width()) >= 1999.5);

    // ---- display option: trigger position in the middle ----
    {
        AppOptions &o = AppConfig::Instance().appOptions;
        vs->set_width(1000);
        vs->set_scale_offset(fit_scale / 10, 0);
        CHECK(vs->offset() == 0);
        const uint64_t trig = session.cur_samplelimits() / 2;
        o.trigPosDisplayInMid = false;
        vs->set_trig_index((int64_t)trig);
        CHECK(vs->trig_index() == (int64_t)trig);
        CHECK(vs->offset() == 0);   // off: the view stays where it is
        o.trigPosDisplayInMid = true;
        vs->set_trig_index((int64_t)trig);
        // On: the trigger is at the middle of the width.
        const double mid = vs->index2pixel(trig);
        CHECK(mid > 499 && mid < 501);
        CHECK(vs->offset() > 0);
        o.trigPosDisplayInMid = false;
        vs->set_trig_index(-1);
    }
    // ---- cursors through SessionService (the RPC layer) ----
    pv::api::SessionService service(&session, dev);
    CHECK(service.add_cursor(100).ok());
    CHECK(service.add_cursor(5000).ok());
    auto cursors = service.get_cursors();
    REQUIRE(cursors.size() == 2);
    CHECK(cursors[0].sample_pos == 100);
    CHECK(cursors[1].sample_pos == 5000);
    CHECK(cursors[1].time_sec > 0.004999 && cursors[1].time_sec < 0.005001);
    CHECK(service.remove_cursor(0).ok());
    CHECK(service.get_cursors().size() == 1);
    CHECK(!service.remove_cursor(5).ok());
    CHECK(service.clear_cursors().ok());
    CHECK(service.get_cursors().empty());

    // ---- measure ----
    CHECK(service.get_measurements().empty());   // no measure point yet
    const int ch = sigs.front()->get_index();
    int compared = 0;
    for (uint64_t sample = 1; sample < n; sample += 4099) {
        auto m = pv::model::measure_logic_pulse(logic, ch, sample);
        auto b = brute_pulse(logic, ch, sample);
        CHECK(m.valid == b.valid);
        CHECK(m.period_valid == b.period_valid);
        if (m.valid && b.valid) {
            CHECK(m.start == b.start);
            CHECK(m.mid == b.mid);
            if (m.period_valid)
                CHECK(m.end == b.end);
        }
        compared++;
    }
    printf("compared %d pulse measurements against a raw scan\n", compared);

    vs->set_measure_point(ch, 3000);
    auto values = service.get_measurements();
    REQUIRE(values.size() == 4);
    auto expect = pv::model::measure_logic_pulse(logic, ch, 3000);
    CHECK(values[0].valid);
    CHECK(values[0].unit == "s");
    CHECK(values[0].value == expect.width_seconds());
    CHECK(values[2].unit == "Hz");

    auto edges = pv::model::count_edges(logic, ch, 0, n - 1);
    CHECK(edges.valid);
    CHECK(edges.rising + edges.falling > 0);

    // Edge counts against a raw scan: an edge is the sample where the level
    // changes, after the earlier sample and up to the later one, either order.
    auto brute_edges = [&](uint64_t a, uint64_t b, uint64_t &rising, uint64_t &falling) {
        const uint64_t lo = std::min(a, b), hi = std::max(a, b);
        rising = falling = 0;
        for (uint64_t i = lo + 1; i <= hi; i++) {
            const bool was = logic->get_sample(i - 1, ch), now = logic->get_sample(i, ch);
            rising += !was && now;
            falling += was && !now;
        }
    };
    const uint64_t ranges[][2] = {{0, n - 1}, {0, 0}, {5, 5}, {100, 9000}, {9000, 100}, {n / 3, n / 2}, {n - 1000, n - 1}};
    for (const auto &r : ranges) {
        uint64_t rising = 0, falling = 0;
        brute_edges(r[0], r[1], rising, falling);
        auto c = pv::model::count_edges(logic, ch, r[0], r[1]);
        CHECK(c.valid);
        CHECK(c.rising == rising);
        CHECK(c.falling == falling);
    }
    CHECK(edges.rising + edges.falling > 2);
    CHECK(!pv::model::count_edges(logic, ch, 0, n).valid);   // past the last sample
    CHECK(!pv::model::count_edges(nullptr, ch, 0, 10).valid);

    // ---- logic_runs: the runs equal a raw scan, the edges equal count_edges, and pages join up ----
    {
        auto brute_runs = [&](uint64_t a, uint64_t b) {
            std::vector<pv::model::LogicRun> out;
            out.push_back({a, logic->get_sample(a, ch)});
            for (uint64_t i = a + 1; i <= b; i++) {
                const bool was = logic->get_sample(i - 1, ch), now = logic->get_sample(i, ch);
                if (was != now)
                    out.push_back({i, now});
            }
            return out;
        };
        const uint64_t spans[][2] = {{0, n - 1}, {0, 0}, {5, 5}, {100, 9000}, {n / 3, n / 2}, {n - 1000, n - 1}, {n - 1, n - 1}};
        for (const auto &r : spans) {
            const auto want = brute_runs(r[0], r[1]);
            auto got = pv::model::logic_runs(logic, ch, r[0], r[1], 1000000);
            REQUIRE(got.valid);
            CHECK(!got.more);
            REQUIRE(got.runs.size() == want.size());
            for (size_t i = 0; i < want.size(); i++) {
                CHECK(got.runs[i].sample == want[i].sample);
                CHECK(got.runs[i].level == want[i].level);
            }
            auto c = pv::model::count_edges(logic, ch, r[0], r[1]);
            CHECK(got.runs.size() - 1 == c.rising + c.falling);
            // Pages of 7 runs: the next page starts one sample before the cursor, drops its
            // first run, and the pieces joined equal the whole.
            std::vector<pv::model::LogicRun> joined = pv::model::logic_runs(logic, ch, r[0], r[1], 7).runs;
            auto page = pv::model::logic_runs(logic, ch, r[0], r[1], 7);
            while (page.more) {
                const uint64_t from = page.next_sample;
                page = pv::model::logic_runs(logic, ch, from - 1, r[1], 8);
                REQUIRE(page.valid);
                joined.insert(joined.end(), page.runs.begin() + 1, page.runs.end());
                if (page.more)
                    CHECK(page.runs.size() == 8);
                // Pages overlap by one run at most: the cursor edge is the one dropped run.
                CHECK(page.runs.size() < 2 || page.runs[1].sample >= from);
            }
            REQUIRE(joined.size() == want.size());
            for (size_t i = 0; i < want.size(); i++)
                CHECK(joined[i].sample == want[i].sample);
        }
        CHECK(!pv::model::logic_runs(logic, ch, 0, n, 100).valid);       // past the last sample
        CHECK(!pv::model::logic_runs(logic, ch, 10, 9, 100).valid);      // ends before it starts
        CHECK(!pv::model::logic_runs(logic, ch, 0, 10, 0).valid);   // no room for a run
        CHECK(!pv::model::logic_runs(nullptr, ch, 0, 10, 5).valid);
        CHECK(!pv::model::logic_runs(logic, 99, 0, 10, 5).valid);   // a channel with no data
    }

    // ---- export: range, channel subset, original or compressed ----
    {
        struct Csv {
            bool ok = false;
            std::vector<std::string> header;   // the column names after the comment lines
            int rows = 0;
            double first_time = -1;
        };
        const std::string csv_file = scratch.file_path("pxcore_export_test.csv");
        auto export_csv = [&](uint64_t start, uint64_t end, const std::set<int> &channels, int original) {
            Csv r;
            pv::util::remove_file(csv_file);
            pv::StoreSession ex(&session);
            ex.setSelectedOutputFormatId("csv");
            ex.setOutputFileName(csv_file);
            ex.SetDataRange(start, end);
            ex.setExportChannels(channels);
            if (original >= 0)
                ex.setExportOriginalData(original != 0);
            if (!ex.export_start())
                return r;
            ex.wait();
            if (!ex.error().empty())
                return r;
            std::string content;
            if (!pv::util::read_file(csv_file, content))
                return r;
            for (const std::string &raw : pv::util::split(content, '\n')) {
                const std::string line = pv::util::trim(raw);
                if (line.empty() || line[0] == ';')
                    continue;
                if (r.header.empty()) {
                    for (const std::string &c : pv::util::split(line, ','))
                        r.header.push_back(pv::util::trim(c));
                    continue;
                }
                if (r.rows == 0) {
                    double first = 0;
                    pv::util::to_double(pv::util::split(line, ',')[0], first);
                    r.first_time = first;
                }
                r.rows++;
            }
            r.ok = true;
            return r;
        };
        // Every sample, every channel.
        Csv all = export_csv(0, 0, {}, 1);
        CHECK(all.ok);
        CHECK(all.header.size() == 1 + (int)sigs.size());
        CHECK(all.rows == (int)n);
        // A range: exactly the samples from 1000 up to (not including) 3000,
        // the first row at the time of sample 1000 (1 MHz).
        Csv ranged = export_csv(1000, 3000, {}, 1);
        CHECK(ranged.ok);
        CHECK(ranged.rows == 2000);
        CHECK(ranged.first_time > 0.000999 && ranged.first_time < 0.001001);
        // A range inside the first block, and one that starts in the middle of a block.
        Csv head = export_csv(0, 500, {}, 1);
        CHECK(head.ok && head.rows == 500);
        Csv tail = export_csv(60000, 0, {}, 1);
        CHECK(tail.ok && tail.rows == (int)n - 60000);
        // A channel subset: exactly those columns.
        Csv two = export_csv(0, 0, {0, 2}, 1);
        CHECK(two.ok);
        CHECK(two.header.size() == 3);
        CHECK(two.rows == (int)n);
        // Original writes every sample; compressed only where the data changes.
        Csv compressed = export_csv(0, 0, {0}, 0);
        CHECK(compressed.ok);
        CHECK(compressed.rows > 0 && compressed.rows < all.rows);
        // A start past the data is refused.
        Csv bad = export_csv((uint64_t)n + 10, 0, {}, 1);
        CHECK(!bad.ok);
        pv::util::remove_file(csv_file);
    }
    // ---- decoders from a PXTOOL session file (legacy ids) ----
    pv::StoreSession store(&session);
    const char *legacy_json = R"([
        {"id": "0:uart", "channel": [{"rxtx": 0}],
         "options": {"baudrate": 115200}, "stacked decoders": [],
         "label": "UART-A", "engine_hint": 2, "version": 1},
        {"id": "i2c", "channel": [{"scl": 1}, {"sda": 2}],
         "options": {}, "stacked decoders": [], "version": 1},
        {"id": "nosuch_decoder", "channel": [], "options": {}}
    ])";
    pv::util::Json dec_array;
    REQUIRE(pv::util::parse(legacy_json, dec_array));
    REQUIRE(dec_array.is_array());
    REQUIRE(dec_array.size() == 3);

    std::vector<pv::DecoderLoadResult> results;
    CHECK(store.load_decoders(dec_array, &results));
    REQUIRE(results.size() == 3);
    CHECK(results[0].resolved_id == "uart_c");
    CHECK(results[0].trace_index == 0);
    CHECK(!results[0].missing_channels);
    CHECK(results[1].resolved_id == "i2c_c");
    CHECK(results[1].trace_index == 1);
    CHECK(results[2].trace_index == -1);
    CHECK(!results[2].error.empty());

    auto &traces = session.get_decode_signals();
    REQUIRE(traces.size() == 2);
    CHECK(traces[0]->get_name() == "UART-A");
    CHECK(traces[0]->decoder()->stack().front()->decoder() == srd_decoder_get_by_id("uart_c"));

    // Saved JSON uses the current ids and no longer carries engine_hint.
    pv::util::Json saved = pv::util::Json::array();
    CHECK(store.gen_decoders_json(saved));
    REQUIRE(saved.size() == 2);
    CHECK(saved[0]["id"].get<std::string>() == "uart_c");
    CHECK(saved[1]["id"].get<std::string>() == "i2c_c");
    CHECK(!pv::util::json_contains(saved[0], "engine_hint"));
    CHECK(pv::util::json_int(saved[0]["options"]["baudrate"]) == 115200);

    // Loaded onto decoders that are there already: the results and the
    // labels point at the new traces, not at the first ones.
        pv::util::Json more;
    REQUIRE(pv::util::parse(
        R"([{"id": "uart", "channel": [{"rx": 3}], "options": {}, "label": "UART-B"}])", more));
    std::vector<pv::DecoderLoadResult> more_results;
    CHECK(store.load_decoders(more, &more_results));
    REQUIRE(more_results.size() == 1);
    CHECK(more_results[0].trace_index == 2);
    REQUIRE(traces.size() == 3);
    CHECK(traces[0]->get_name() == "UART-A");
    CHECK(traces[2]->get_name() == "UART-B");
    session.remove_decoder(2);
    CHECK(traces.size() == 2);

    // ---- message sink instead of MsgBox ----
    for (GSList *l = dev->get_channels(); l; l = l->next)
        dev->enable_probe((sr_channel *)l->data, false);
    sink.messages.clear();
    CHECK(!session.start_capture(false));
    CHECK(!sink.messages.empty());
    if (!sink.messages.empty())
        CHECK(sink.messages.front().first == MSG_LEVEL_ERROR);

    // ---- set_file selects the file's device, not the Demo Device ----
    for (GSList *l = dev->get_channels(); l; l = l->next)
        dev->enable_probe((sr_channel *)l->data, true);
    REQUIRE(session.set_file(saved_file));
    CHECK(dev->is_file());
    CHECK(!dev->is_demo());
    CHECK(pv::util::file_name(dev->path()) == pv::util::file_name(saved_file));
    REQUIRE(session.start_capture(true));
    CHECK(spin_until([&]() { return !session.is_working(); }, 30000));
    pv::data::LogicSnapshot *reread = session.get_view_logic_snapshot();
    REQUIRE(reread != nullptr);
    CHECK(reread->get_ring_sample_count() == n);

    // SessionService::load_file goes through the same path.
    REQUIRE(session.set_default_device());
    CHECK(dev->is_demo());
    pv::api::SessionService file_service(&session, dev);
    CHECK(file_service.load_file(saved_file).ok());
    CHECK(dev->is_file());
    CHECK(!dev->is_demo());
        pv::util::remove_file(saved_file);
    // ---- DSO measurements: the numbers are what the texts show ----
    REQUIRE(session.set_default_device());
    REQUIRE(dev->is_demo());
    REQUIRE(session.switch_work_mode(DSO));
    session.init_signals();
    pv::model::DsoSignal *dso = nullptr;
    for (auto *s : session.get_signals())
        if (!dso && s->signal_type() == SR_CHANNEL_DSO && s->enabled())
            dso = static_cast<pv::model::DsoSignal *>(s);
    REQUIRE(dso != nullptr);
    double none = 0;
    CHECK(!dso->measure_value(DSO_MS_VP2P, none));   // nothing captured yet
    CHECK(dso->get_measure(DSO_MS_VP2P) == "--");
    REQUIRE(session.start_capture(false));
    // Stopping before the first frame can leave the demo's collect thread running.
    CHECK(spin_until([&]() { return dso->mValid(); }, 20000));
    int valid = 0;
    for (int t = DSO_MS_BEGIN + 1; t < DSO_MS_END; t++) {
        const auto type = static_cast<DSO_MEASURE_TYPE>(t);
        double number = 0;
        const bool has = dso->measure_value(type, number);
        const std::string text = dso->get_measure(type);
        CHECK(has == (text != "--"));
        if (!has)
            continue;
        double parsed = 0, tolerance = 0;
        if (!CHECK(text_number(text, parsed, tolerance))) {
            fprintf(stderr, "  type %d text \"%s\"\n", t, text.c_str());
            continue;
        }
        valid++;
        const bool same = fabs(parsed - number) <= tolerance + fabs(number) * 1e-6;
        CHECK(same);
        if (!same)
            fprintf(stderr, "  type %d: text \"%s\" (%g) vs number %g\n", t, text.c_str(), parsed, number);
    }
    printf("%d of %d DSO measurements have a value\n", valid, (int)(DSO_MS_END - DSO_MS_BEGIN - 1));
    CHECK(valid > 0);
    CHECK(!dso->measure_value(DSO_MS_BEGIN, none));
    CHECK(!dso->measure_value(DSO_MS_END, none));
    session.stop_capture();
    CHECK(spin_until([&]() { return !session.is_working(); }, 30000));

    finish();
    return g_failures == 0 ? 0 : 1;
}
