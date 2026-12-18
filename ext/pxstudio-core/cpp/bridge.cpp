/*
 * This file is part of the PXTOOL project.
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

#include "bridge.h"
#include "pxstudio-core/src/ffi.rs.h"

#include <algorithm>
#include <atomic>
#include <cstdlib>
#include <map>
#include <memory>
#include <stdexcept>
#include <string>
#include <utility>

#include <QCoreApplication>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QMetaObject>
#include <QThread>
#include <QTimer>

#include <glib.h>
#include <libsigrok.h>
#include <libsigrokdecode.h>

#include "pv/ZipMaker.h"
#include "pv/sigsession.h"
#include "pv/storesession.h"
#include "pv/deviceagent.h"
#include "pv/api/session_service.h"
#include "pv/data/decoderstack.h"
#include "pv/data/decode/annotation.h"
#include "pv/data/formatcapability.h"
#include "pv/model/decodetrace.h"
#include "pv/model/signal.h"
#include "pv/model/viewstate.h"

namespace pxbridge {

using pv::api::ErrorCode;

namespace {

// Thrown as "<ErrorCode>\x1f<message>"; PxError::from_cxx parses it back.
[[noreturn]] void fail(ErrorCode code, const std::string &message)
{
    throw std::runtime_error(std::to_string(static_cast<int>(code)) + "\x1f" + message);
}

template <typename T>
T check(pv::api::Result<T> r)
{
    if (!r.ok())
        fail(r.error().code, r.error().message);
    return std::move(r.value());
}

void check(pv::api::Result<void> r)
{
    if (!r.ok())
        fail(r.error().code, r.error().message);
}

void push(EventKind kind, int64_t code = 0, uint64_t value = 0,
          const std::string &text = std::string())
{
    CoreEvent e;
    e.kind = kind;
    e.code = code;
    e.value = value;
    e.text = rust::String(text);
    core_push_event(std::move(e));
}

/* Runs f on the core thread: at once when already there (as the old Qt
 * AutoConnection did), else queued. */
void on_core(std::function<void()> f)
{
    QCoreApplication *app = QCoreApplication::instance();
    if (!app)
        return;
    if (QThread::currentThread() == app->thread())
        f();
    else
        QMetaObject::invokeMethod(app, std::move(f), Qt::QueuedConnection);
}

class SessionCallback;

class SessionDataGetter : public ISessionDataGetter
{
public:
    bool genSessionData(std::string &str) override;
};

struct Core
{
    std::unique_ptr<QCoreApplication> app;
    std::unique_ptr<pv::SigSession> session;
    std::unique_ptr<SessionCallback> callback;
    std::unique_ptr<pv::api::SessionService> service;
    std::unique_ptr<pv::StoreSession> store;
    SessionDataGetter data_getter;
    bool store_is_save = false;
    std::atomic<uint64_t> received_bytes{0};
};

Core *g_core = nullptr;
int g_argc = 1;
char g_arg0[] = "pxstudio-core";
char *g_argv[] = {g_arg0, nullptr};

Core &core()
{
    if (!g_core)
        fail(ErrorCode::InternalError, "the core is not initialised");
    return *g_core;
}

void handle_message(int msg)
{
    if (!g_core)
        return;
    pv::SigSession *session = g_core->session.get();
    session->broadcast_msg(msg);

    pv::model::ViewState *vs = session->view_state();
    DeviceAgent *dev = session->get_device();
    switch (msg) {
    case DSV_MSG_START_COLLECT_WORK_PREV:
        g_core->received_bytes = 0;
        vs->capture_init();
        break;
    case DSV_MSG_CURRENT_DEVICE_CHANGED:
    case DSV_MSG_DEVICE_MODE_CHANGED:
        if (dev->have_instance() && dev->get_work_mode() == LOGIC && !dev->is_file())
            vs->auto_set_max_scale();
        break;
    default:
        break;
    }
    push(EventKind::CoreMessage, msg);
}

/* Session callbacks fire on libsigrok's and the decoders' threads as well
 * as on the core thread. They never touch NSH: they queue core-side work
 * (what the Qt MainWindow used to do) and push events to Rust. */
class SessionCallback : public ISessionCallback, public IMessageSink
{
public:
    void session_error() override
    {
        on_core([]() {
            if (!g_core)
                return;
            pv::SigSession *s = g_core->session.get();
            const int err = static_cast<int>(s->get_error());
            if (s->is_working())
                s->stop_capture();
            push(EventKind::SessionError, err);
            const char *text = "The capture failed.";
            switch (err) {
            case pv::SigSession::Hw_err: text = "Hardware operation failed. Replug the device."; break;
            case pv::SigSession::Malloc_err: text = "Out of memory during the capture."; break;
            case pv::SigSession::Test_timeout_err: text = "The data test timed out."; break;
            case pv::SigSession::Pkt_data_err: text = "The device sent invalid data."; break;
            case pv::SigSession::Data_overflow: text = "The data buffer overflowed."; break;
            default: break;
            }
            push(EventKind::Message, MSG_LEVEL_ERROR, 0, text);
        });
    }
    void session_save() override {}
    void data_updated() override { push(EventKind::DataUpdated); }
    void update_capture() override { push(EventKind::DataUpdated); }
    void cur_snap_samplerate_changed() override { push(EventKind::DataUpdated); }
    void signals_changed() override { push(EventKind::SignalsChanged); }
    void receive_trigger(quint64 pos) override
    {
        on_core([pos]() {
            if (g_core)
                g_core->session->view_state()->set_trig_index(static_cast<int64_t>(pos));
        });
        push(EventKind::TriggerReceived, 0, pos);
    }
    void frame_ended() override { push(EventKind::FrameEnded); }
    void frame_began() override { push(EventKind::FrameBegan); }
    void show_region(uint64_t start, uint64_t end, bool keep) override
    {
        on_core([start, end, keep]() {
            if (g_core)
                g_core->session->view_state()->show_region(start, end, keep);
        });
    }
    void show_wait_trigger() override { push(EventKind::DataUpdated); }
    void repeat_hold(int percent) override
    {
        push(EventKind::RepeatHold, 0, percent < 0 ? 0 : static_cast<uint64_t>(percent));
    }
    void decode_done() override { push(EventKind::DecodeDone); }
    void receive_data_len(quint64 len) override
    {
        if (g_core)
            g_core->received_bytes = len;
        push(EventKind::ReceivedLength, 0, len);
    }
    void receive_header() override {}
    void trigger_message(int msg) override
    {
        on_core([msg]() { handle_message(msg); });
    }
    void delay_prop_msg(QString text) override
    {
        if (!text.isEmpty())
            push(EventKind::Message, MSG_LEVEL_WARNING, 0, text.toStdString());
    }
    void post_message(int level, const QString &text) override
    {
        push(EventKind::Message, level, 0, text.toStdString());
    }
};

bool SessionDataGetter::genSessionData(std::string &str)
{
    // The minimal session entry of a saved file. The full device/view
    // configuration (MainWindow::gen_config_json in PXTOOL) has not moved
    // into the core yet.
    QJsonObject root;
    root["Version"] = 3;
    if (g_core) {
        DeviceAgent *dev = g_core->session->get_device();
        root["Device"] = dev->name();
        root["DeviceMode"] = dev->get_work_mode();
        QJsonArray channels;
        for (auto *s : g_core->session->get_signals()) {
            QJsonObject ch;
            ch["index"] = s->get_index();
            ch["name"] = s->get_name();
            ch["enabled"] = s->enabled();
            ch["colour"] = static_cast<qint64>(s->get_colour());
            channels.append(ch);
        }
        root["Channels"] = channels;
    }
    str = QJsonDocument(root).toJson().toStdString();
    return true;
}

std::string decoder_instance_id(pv::model::DecodeTrace *trace)
{
    return std::to_string(reinterpret_cast<intptr_t>(trace));
}

int find_decoder(const std::string &instance_id, pv::model::DecodeTrace **out = nullptr)
{
    auto &traces = core().session->get_decode_signals();
    for (size_t i = 0; i < traces.size(); i++) {
        if (traces[i] && decoder_instance_id(traces[i]) == instance_id) {
            if (out)
                *out = traces[i];
            return static_cast<int>(i);
        }
    }
    return -1;
}

/* Starts decoding a decoder added after the capture (the capture pipeline
 * starts the ones that exist when data arrives). Deferred to the next turn
 * of the event loop, as SessionService::add_decoder does. */
void schedule_decode(const std::string &instance_id)
{
    QTimer::singleShot(0, QCoreApplication::instance(), [instance_id]() {
        if (!g_core)
            return;
        pv::SigSession *s = g_core->session.get();
        if (s->is_working() || !s->have_view_data())
            return;
        pv::model::DecodeTrace *trace = nullptr;
        const int index = find_decoder(instance_id, &trace);
        if (index < 0 || !trace->decoder()->check_required_probes())
            return;
        trace->decoder()->set_capture_end_flag(true);
        s->rst_decoder(index);
    });
}

rust::Vec<DecoderLoadRaw> load_decoder_array(QJsonArray &array)
{
    pv::StoreSession store(core().session.get());
    std::vector<pv::DecoderLoadResult> results;
    store.load_decoders(array, &results);

    rust::Vec<DecoderLoadRaw> out;
    auto &traces = core().session->get_decode_signals();
    for (auto &r : results) {
        DecoderLoadRaw raw;
        raw.saved_id = rust::String(r.saved_id.toStdString());
        raw.resolved_id = rust::String(r.resolved_id.toStdString());
        raw.missing_channels = r.missing_channels;
        raw.error = rust::String(r.error.toStdString());
        if (r.trace_index >= 0 && r.trace_index < static_cast<int>(traces.size())) {
            const std::string id = decoder_instance_id(traces[r.trace_index]);
            raw.instance_id = rust::String(id);
            schedule_decode(id);
        }
        out.push_back(std::move(raw));
    }
    return out;
}

GVariant *config_list(int key)
{
    DeviceAgent *dev = core().session->get_device();
    if (!dev->have_instance())
        return nullptr;
    return dev->get_config_list(nullptr, key);
}

void require_idle()
{
    pv::SigSession *s = core().session.get();
    if (s->is_working())
        fail(ErrorCode::CaptureInProgress, "a capture is running");
    if (core().store && core().store->is_busy())
        fail(ErrorCode::SessionBusy, "a save or export is running");
}

pv::model::Signal *find_signal(int32_t index)
{
    for (auto *s : core().session->get_signals())
        if (s && s->get_index() == index)
            return s;
    return nullptr;
}

} // namespace

// ===========================================================================
// Lifecycle
// ===========================================================================

void init_core(const CoreOptions &options)
{
    if (g_core)
        fail(ErrorCode::InvalidState, "the core is initialised already");

    auto *c = new Core();
    c->app.reset(new QCoreApplication(g_argc, g_argv));

    const std::string resource_dir(options.resource_dir);
    const std::string lib_dir(options.lib_dir);
    ds_set_user_data_dir(resource_dir.c_str());

    c->callback.reset(new SessionCallback());
    c->session.reset(new pv::SigSession());
    c->session->set_callback(c->callback.get());
    c->session->set_message_sink(c->callback.get());
    if (!c->session->init())
        fail(ErrorCode::InternalError, "libsigrok failed to initialise");
    // SigSession::init() points libsigrok at the app folder's res/; the
    // bridge knows where the resources really are.
    const std::string firmware_dir = resource_dir + "/res";
    ds_set_firmware_resource_dir(firmware_dir.c_str());

    if (srd_init(lib_dir.c_str()) != SRD_OK)
        fail(ErrorCode::InternalError, "libsigrokdecode failed to initialise");
    if (srd_decoder_load_all() != SRD_OK)
        fail(ErrorCode::InternalError, "the C decoder plugins failed to load");

    pv::model::ViewState *vs = c->session->view_state();
    vs->set_width(1000);
    vs->on_changed = []() { push(EventKind::ViewChanged); };

    g_core = c;
    if (!c->session->set_default_device()) {
        g_core = nullptr;
        fail(ErrorCode::MissingDevice, "no default device");
    }
    c->service.reset(new pv::api::SessionService(c->session.get(), c->session->get_device()));
}

int32_t exec_core()
{
    return QCoreApplication::exec();
}

void wake_core()
{
    QCoreApplication *app = QCoreApplication::instance();
    if (!app)
        return;
    QMetaObject::invokeMethod(app, []() { core_drain_jobs(); }, Qt::QueuedConnection);
}

// ===========================================================================
// Devices
// ===========================================================================

rust::Vec<DeviceEntry> device_list()
{
    rust::Vec<DeviceEntry> out;
    int count = 0;
    int active = -1;
    ds_device_base_info *array = core().session->get_device_list(count, active);
    for (int i = 0; array && i < count; i++) {
        DeviceEntry e;
        e.id = rust::String(std::to_string(static_cast<uint64_t>(array[i].handle)));
        e.name = rust::String(array[i].name);
        e.active = (i == active);
        out.push_back(std::move(e));
    }
    if (array)
        free(array);
    return out;
}

DeviceDetail current_device()
{
    DeviceDetail d;
    d.is_demo = d.is_file = d.is_hardware = false;
    d.work_mode = -1;
    DeviceAgent *dev = core().session->get_device();
    if (!dev->have_instance())
        return d;
    d.id = rust::String(std::to_string(static_cast<uint64_t>(dev->handle())));
    d.name = rust::String(dev->name().toStdString());
    d.driver = rust::String(dev->driver_name().toStdString());
    d.path = rust::String(dev->path().toStdString());
    d.is_demo = dev->is_demo();
    d.is_file = dev->is_file();
    d.is_hardware = dev->is_hardware();
    d.work_mode = static_cast<int32_t>(core().service->get_work_mode());
    return d;
}

void open_device(rust::Str id)
{
    require_idle();
    const std::string text(id);
    if (text.empty() || text.find_first_not_of("0123456789") != std::string::npos)
        fail(ErrorCode::InvalidRequest, "not a device id: " + text);
    const auto handle = static_cast<ds_device_handle>(std::strtoull(text.c_str(), nullptr, 10));
    bool listed = false;
    for (auto &e : device_list())
        listed = listed || std::string(e.id) == text;
    if (!listed)
        fail(ErrorCode::MissingDevice, "no device has the id " + text);
    if (!core().session->set_device(handle))
        fail(ErrorCode::DeviceError, "the device could not be opened");
}

rust::Vec<DecoderLoadRaw> open_file(rust::Str path)
{
    require_idle();
    const QString file = QString::fromStdString(std::string(path));
    if (!QFileInfo(file).isFile())
        fail(ErrorCode::LoadFailed, "no such file: " + std::string(path));
    // Not SigSession::set_file(): it activates the default device after
    // adding the file's, and the default prefers the demo device.
    std::vector<std::string> before;
    for (auto &e : device_list())
        before.push_back(std::string(e.id));
    const std::string name = file.toUtf8().toStdString();
    if (ds_device_from_file(name.c_str()) != SR_OK)
        fail(ErrorCode::LoadFailed, "the file could not be opened: " + std::string(path));
    ds_device_handle handle = NULL_HANDLE;
    for (auto &e : device_list()) {
        const std::string id(e.id);
        if (std::find(before.begin(), before.end(), id) == before.end())
            handle = static_cast<ds_device_handle>(std::strtoull(id.c_str(), nullptr, 10));
    }
    if (handle == NULL_HANDLE || !core().session->set_device(handle))
        fail(ErrorCode::LoadFailed, "the file could not be opened: " + std::string(path));

    rust::Vec<DecoderLoadRaw> results;
    DeviceAgent *dev = core().session->get_device();
    if (dev->get_work_mode() == LOGIC) {
        ZipReader reader(name.c_str());
        ZipInnerFileData *data = reader.HaveArchive() ? reader.GetInnterFileData("decoders") : nullptr;
        if (data) {
            QJsonParseError err;
            QJsonDocument doc = QJsonDocument::fromJson(
                QByteArray(data->data(), data->size()), &err);
            reader.ReleaseInnerFileData(data);
            if (err.error == QJsonParseError::NoError && doc.isArray()) {
                QJsonArray array = doc.array();
                results = load_decoder_array(array);
            }
        }
    }
    // A file is read like an instant capture (PXTOOL did the same).
    if (!core().session->start_capture(true))
        fail(ErrorCode::LoadFailed, "the file's data could not be read");
    return results;
}

// ===========================================================================
// Capture
// ===========================================================================

CaptureRaw capture_status()
{
    const pv::api::CaptureStatus st = core().service->get_capture_status();
    pv::SigSession *s = core().session.get();
    CaptureRaw r;
    r.state = static_cast<int32_t>(st.state);
    r.progress = st.progress;
    r.triggered = st.triggered;
    r.instant = st.is_instant;
    r.have_data = st.have_view_data;
    r.decoding = false;
    for (auto *t : s->get_decode_signals())
        r.decoding = r.decoding || (t && t->decoder()->IsRunning());
    const int64_t n = s->have_view_data() ? s->get_ring_sample_count() : 0;
    r.samples = n > 0 ? static_cast<uint64_t>(n) : 0;
    r.sample_rate = s->cur_snap_samplerate();
    r.received_bytes = core().received_bytes.load();
    return r;
}

void start_capture(bool instant)
{
    require_idle();
    if (!core().session->start_capture(instant))
        fail(ErrorCode::DeviceError, "the capture could not start");
}

void stop_capture()
{
    pv::SigSession *s = core().session.get();
    if (!s->is_working())
        fail(ErrorCode::CaptureNotStarted, "no capture is running");
    // Not SessionService::stop_capture, which sleeps on this thread until
    // the device stops; the pump sees the end through the session events.
    if (!s->stop_capture())
        fail(ErrorCode::DeviceError, "the capture could not stop");
}

SampleConfigRaw sample_config()
{
    const pv::api::SampleConfig cfg = core().service->get_sample_config();
    SampleConfigRaw r;
    r.sample_rate = cfg.sample_rate;
    r.sample_limit = cfg.sample_limit;
    r.collect_mode = static_cast<int32_t>(cfg.collect_mode);
    r.work_mode = static_cast<int32_t>(core().service->get_work_mode());

    auto modes = core().service->get_supported_work_modes();
    if (modes.ok())
        for (auto m : modes.value())
            r.work_modes.push_back(static_cast<int32_t>(m));

    if (GVariant *list = config_list(SR_CONF_SAMPLERATE)) {
        if (GVariant *rates = g_variant_lookup_value(list, "samplerates", G_VARIANT_TYPE("at"))) {
            gsize n = 0;
            auto *values = static_cast<const uint64_t *>(
                g_variant_get_fixed_array(rates, &n, sizeof(uint64_t)));
            for (gsize i = 0; i < n; i++)
                r.sample_rates.push_back(values[i]);
            g_variant_unref(rates);
        }
        g_variant_unref(list);
    }

    DeviceAgent *dev = core().session->get_device();
    if (dev->have_instance() && dev->is_demo()) {
        r.pattern = rust::String(dev->get_demo_operation_mode().toStdString());
        if (GVariant *list = config_list(SR_CONF_PATTERN_MODE)) {
            if (g_variant_is_of_type(list, G_VARIANT_TYPE("as"))) {
                gsize n = 0;
                const gchar **names = g_variant_get_strv(list, &n);
                for (gsize i = 0; i < n; i++)
                    r.patterns.push_back(rust::String(names[i]));
                g_free(names);
            }
            g_variant_unref(list);
        }
    }
    return r;
}

void set_sample_rate(uint64_t rate)
{
    require_idle();
    check(core().service->set_sample_rate(rate));
    core().session->on_load_config_end();
}

void set_sample_limit(uint64_t limit)
{
    require_idle();
    check(core().service->set_sample_limit(limit));
    core().session->on_load_config_end();
}

void set_work_mode(int32_t mode)
{
    require_idle();
    if (mode < 0 || mode > 2)
        fail(ErrorCode::InvalidRequest, "unknown work mode");
    check(core().service->switch_work_mode(static_cast<pv::api::WorkMode>(mode)));
}

void set_demo_pattern(rust::Str pattern)
{
    require_idle();
    pv::SigSession *s = core().session.get();
    DeviceAgent *dev = s->get_device();
    if (!dev->have_instance() || !dev->is_demo())
        fail(ErrorCode::ConfigNotSupported, "only the demo device has patterns");
    const std::string name(pattern);
    if (!dev->set_config_string(SR_CONF_PATTERN_MODE, name.c_str()))
        fail(ErrorCode::ConfigInvalid, "the demo has no pattern " + name);
    // The demo frees and recreates its channels (PXTOOL's
    // DSV_MSG_DEMO_OPERATION_MODE_CHNAGED handling).
    dev->update();
    s->clear_view_data();
    s->init_signals();
    s->on_load_config_end();
    s->notify_signals_changed();
}

// ===========================================================================
// Traces
// ===========================================================================

rust::Vec<TraceRaw> traces()
{
    rust::Vec<TraceRaw> out;
    DeviceAgent *dev = core().session->get_device();
    if (!dev->have_instance())
        return out;
    for (GSList *l = dev->get_channels(); l; l = l->next) {
        auto *ch = static_cast<sr_channel *>(l->data);
        if (!ch)
            continue;
        TraceRaw t;
        t.index = ch->index;
        t.kind = ch->type;
        t.enabled = ch->enabled;
        t.name = rust::String(ch->name ? ch->name : "");
        t.color = 0;
        if (auto *s = find_signal(ch->index)) {
            t.name = rust::String(s->get_name().toStdString());
            t.color = s->get_colour();
        }
        out.push_back(std::move(t));
    }
    return out;
}

void set_trace_name(int32_t index, rust::Str name)
{
    const QString text = QString::fromStdString(std::string(name));
    auto *s = find_signal(index);
    if (s) {
        core().session->set_trace_name(s, text);
    } else {
        check(core().service->set_channel_name(static_cast<int16_t>(index), std::string(name)));
    }
    core().session->notify_signals_changed();
}

void set_trace_enabled(int32_t index, bool enabled)
{
    require_idle();
    check(core().service->set_channel_enabled(static_cast<int16_t>(index), enabled));
    // SigSession::OnMessage reloads the signal list.
    core().session->broadcast_msg(DSV_MSG_DEVICE_OPTIONS_UPDATED);
    core().session->notify_signals_changed();
}

void set_trace_color(int32_t index, uint32_t color)
{
    auto *s = find_signal(index);
    if (!s)
        fail(ErrorCode::ChannelNotFound, "no enabled channel has the index " + std::to_string(index));
    s->set_colour(color);
    core().session->notify_signals_changed();
}

// ===========================================================================
// View state
// ===========================================================================

ViewRaw view_state()
{
    pv::model::ViewState *vs = core().session->view_state();
    ViewRaw r;
    r.width = vs->width();
    r.scale = vs->scale();
    r.offset = vs->offset();
    r.samples_per_pixel = vs->samples_per_pixel();
    r.offset_samples = vs->offset_samples();
    r.max_scale = vs->max_scale();
    r.trig_index = vs->trig_index();
    for (auto &c : vs->cursors()) {
        CursorRaw cr;
        cr.key = c.key;
        cr.sample = c.index;
        r.cursors.push_back(cr);
    }
    int channel = 0;
    uint64_t sample = 0;
    r.measure_valid = vs->measure_point(channel, sample);
    r.measure_channel = channel;
    r.measure_sample = sample;
    return r;
}

void set_view_width(int32_t width)
{
    core().session->view_state()->set_width(width < 1 ? 1 : width);
}

void view_zoom(double steps, int32_t anchor)
{
    pv::model::ViewState *vs = core().session->view_state();
    if (anchor < 0)
        vs->zoom(steps);
    else
        vs->zoom(steps, anchor);
}

void view_fit()
{
    core().session->view_state()->zoom_fit();
}

void view_show_region(uint64_t start, uint64_t end)
{
    if (end <= start)
        fail(ErrorCode::InvalidRequest, "the region ends before it starts");
    core().session->view_state()->show_region(start, end, false);
}

void view_set_scale_offset(double scale, int64_t offset)
{
    if (!(scale > 0))
        fail(ErrorCode::InvalidRequest, "the scale must be positive");
    core().session->view_state()->set_scale_offset(scale, offset);
}

uint64_t add_cursor(uint64_t sample)
{
    return core().session->view_state()->add_cursor(sample);
}

void move_cursor(uint64_t key, uint64_t sample)
{
    if (!core().session->view_state()->set_cursor_index(key, sample))
        fail(ErrorCode::InvalidRequest, "no cursor has the key " + std::to_string(key));
}

void remove_cursor(uint64_t key)
{
    if (!core().session->view_state()->del_cursor(key))
        fail(ErrorCode::InvalidRequest, "no cursor has the key " + std::to_string(key));
}

void clear_cursors()
{
    core().session->view_state()->clear_cursors();
}

void set_measure_point(int32_t channel, uint64_t sample)
{
    if (!find_signal(channel))
        fail(ErrorCode::ChannelNotFound, "no enabled channel has the index " + std::to_string(channel));
    core().session->view_state()->set_measure_point(channel, sample);
}

void clear_measure_point()
{
    core().session->view_state()->clear_measure_point();
}

rust::Vec<MeasurementRaw> measurements()
{
    rust::Vec<MeasurementRaw> out;
    for (auto &m : core().service->get_measurements()) {
        MeasurementRaw r;
        r.kind = m.type;
        r.value = m.value;
        r.unit = rust::String(m.unit);
        r.valid = m.valid;
        out.push_back(std::move(r));
    }
    return out;
}

// ===========================================================================
// Decoders
// ===========================================================================

rust::Vec<DecoderDescRaw> available_decoders()
{
    rust::Vec<DecoderDescRaw> out;
    for (auto &d : core().service->get_available_decoders()) {
        DecoderDescRaw r;
        r.id = rust::String(d.id);
        r.name = rust::String(d.name);
        r.long_name = rust::String(d.long_name);
        for (auto &c : d.channel_info) {
            DecoderChannelRaw ch;
            ch.id = rust::String(c.id);
            ch.name = rust::String(c.name);
            ch.desc = rust::String(c.desc);
            ch.optional = c.is_optional;
            r.channels.push_back(std::move(ch));
        }
        auto opts = core().service->get_decoder_options(d.id);
        r.options_json = rust::String(opts.ok() ? opts.value().dump() : std::string("{}"));
        out.push_back(std::move(r));
    }
    return out;
}

rust::String add_decoder(rust::Str id, rust::Vec<KeyValue> options,
                         rust::Vec<ChannelBinding> channels, rust::Str label)
{
    if (core().session->is_working())
        fail(ErrorCode::CaptureInProgress, "a capture is running");
    std::map<std::string, std::string> opts;
    for (auto &kv : options)
        opts[std::string(kv.key)] = std::string(kv.value);
    std::map<std::string, int16_t> map;
    for (auto &b : channels)
        map[std::string(b.channel)] = static_cast<int16_t>(b.index);
    const std::string instance = check(core().service->add_decoder(
        std::string(id), opts, map, std::string(label), false, ""));
    schedule_decode(instance);
    return rust::String(instance);
}

void remove_decoder(rust::Str instance_id)
{
    check(core().service->remove_decoder(std::string(instance_id)));
}

rust::Vec<DecoderRaw> decoders()
{
    rust::Vec<DecoderRaw> out;
    for (auto *trace : core().session->get_decode_signals()) {
        if (!trace)
            continue;
        pv::data::DecoderStack *stack = trace->decoder();
        DecoderRaw r;
        r.instance_id = rust::String(decoder_instance_id(trace));
        const char *root = stack->get_root_decoder_id();
        r.decoder_id = rust::String(root ? root : "");
        r.name = rust::String(trace->get_name().toStdString());
        r.running = stack->IsRunning();
        r.progress = stack->get_progress();
        r.error = rust::String(stack->error_message().toStdString());
        r.missing_channels = !stack->check_required_probes();
        const int rows = stack->list_rows_size();
        for (int i = 0; i < rows; i++) {
            RowRaw row;
            row.index = i;
            QString title;
            stack->list_row_title(i, title);
            row.title = rust::String(title.toStdString());
            row.count = stack->list_annotation_size(static_cast<uint16_t>(i));
            r.rows.push_back(std::move(row));
        }
        out.push_back(std::move(r));
    }
    return out;
}

AnnotationPageRaw annotations(rust::Str instance_id, int32_t row,
                              uint64_t start, uint64_t end,
                              uint64_t offset, uint32_t limit)
{
    pv::model::DecodeTrace *trace = nullptr;
    if (find_decoder(std::string(instance_id), &trace) < 0)
        fail(ErrorCode::DecoderNotFound, "no decoder has the id " + std::string(instance_id));
    pv::data::DecoderStack *stack = trace->decoder();
    const int rows = stack->list_rows_size();
    if (row >= rows)
        fail(ErrorCode::InvalidRequest, "the decoder has no row " + std::to_string(row));

    AnnotationPageRaw page;
    page.total = 0;
    const bool whole = start == 0 && end == UINT64_MAX;
    for (int r = (row < 0 ? 0 : row); r < (row < 0 ? rows : row + 1); r++) {
        const uint64_t n = stack->list_annotation_size(static_cast<uint16_t>(r));
        uint64_t col = 0;
        if (whole) {
            // Skip whole rows (and the start of a row) without reading them.
            if (page.total + n <= offset) {
                page.total += n;
                continue;
            }
            if (page.total < offset) {
                col = offset - page.total;
                page.total = offset;
            }
        }
        for (; col < n; col++) {
            pv::data::decode::Annotation ann;
            if (!stack->list_annotation(&ann, static_cast<uint16_t>(r), col))
                continue;
            if (ann.start_sample() > end || ann.end_sample() < start)
                continue;
            if (page.total >= offset && page.items.size() < limit) {
                AnnotationRaw a;
                a.row = r;
                a.start = ann.start_sample();
                a.end = ann.end_sample();
                a.ann_class = ann.type();
                for (auto &text : ann.annotations())
                    a.texts.push_back(rust::String(text.toStdString()));
                page.items.push_back(std::move(a));
            }
            page.total++;
            if (whole && page.items.size() >= limit) {
                // The rest of the row only counts.
                page.total += n - col - 1;
                break;
            }
        }
    }
    return page;
}

rust::Vec<DecoderLoadRaw> load_decoders(rust::Str json)
{
    if (core().session->is_working())
        fail(ErrorCode::CaptureInProgress, "a capture is running");
    QJsonParseError err;
    QJsonDocument doc = QJsonDocument::fromJson(
        QByteArray(json.data(), static_cast<int>(json.size())), &err);
    if (err.error != QJsonParseError::NoError || !doc.isArray())
        fail(ErrorCode::InvalidRequest, "the decoder list is not a JSON array");
    if (core().session->get_device()->get_work_mode() != LOGIC)
        fail(ErrorCode::InvalidState, "decoders run in logic mode only");
    QJsonArray array = doc.array();
    return load_decoder_array(array);
}

// ===========================================================================
// Files
// ===========================================================================

rust::Vec<ExportFormatRaw> export_formats()
{
    rust::Vec<ExportFormatRaw> out;
    for (auto &f : pv::data::exportFormats()) {
        ExportFormatRaw r;
        r.id = rust::String(f.id.toStdString());
        r.description = rust::String(f.description.toStdString());
        for (auto &e : f.extensions)
            r.extensions.push_back(rust::String(e.toStdString()));
        r.logic = f.supportsLogic || f.acceptsAnyData;
        r.analog = f.supportsAnalog || f.acceptsAnyData;
        out.push_back(std::move(r));
    }
    return out;
}

void store_start(bool save, rust::Str path, rust::Str format)
{
    require_idle();
    if (!core().session->have_view_data())
        fail(ErrorCode::NoData, "there is no captured data");
    if (path.size() == 0)
        fail(ErrorCode::InvalidRequest, "no file name");

    auto store = std::make_unique<pv::StoreSession>(core().session.get());
    store->_sessionDataGetter = &core().data_getter;
    if (!save && format.size() > 0)
        store->setSelectedOutputFormatId(QString::fromStdString(std::string(format)));
    store->setOutputFileName(QString::fromStdString(std::string(path)));
    const bool ok = save ? store->save_start() : store->export_start();
    if (!ok) {
        const std::string error = store->error().toStdString();
        fail(save ? ErrorCode::SaveFailed : ErrorCode::ExportFailed,
             error.empty() ? std::string("the file could not be written") : error);
    }
    core().store = std::move(store);
    core().store_is_save = save;
}

void store_wait()
{
    if (g_core && g_core->store)
        g_core->store->wait();
}

StoreProgressRaw store_progress()
{
    StoreProgressRaw p;
    p.busy = false;
    p.written = p.total = 0;
    if (core().store) {
        p.busy = core().store->is_busy();
        core().store->get_progress(&p.written, &p.total);
    }
    return p;
}

void store_finish()
{
    std::unique_ptr<pv::StoreSession> store = std::move(core().store);
    if (!store)
        return;
    store->wait();
    const std::string error = store->error().toStdString();
    if (!error.empty())
        fail(core().store_is_save ? ErrorCode::SaveFailed : ErrorCode::ExportFailed, error);
}

} // namespace pxbridge
