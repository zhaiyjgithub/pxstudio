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

#include <cstdint>
#include "bridge.h"
#include "pxstudio-core/src/ffi.rs.h"

#include <algorithm>
#include <atomic>
#include <cmath>
#include <cctype>
#include <cstdlib>
#include <cstring>
#include <map>
#include <memory>
#include <mutex>
#include <set>
#include <functional>
#include <limits>
#include <shared_mutex>
#include <stdexcept>
#include <string>
#include <thread>
#include <utility>
#include <vector>


#include <glib.h>
#include <libsigrok.h>
#include <libsigrokdecode.h>

#include "pv/ZipMaker.h"
#include "pv/log.h"
#include "pv/util/eventloop.h"
#include "pv/util/json.h"
#include "pv/util/paths.h"
#include "pv/util/settings.h"
#include "pv/util/strutil.h"
#include "pv/util/value.h"
#include "pv/config/appconfig.h"
#include "pv/sigsession.h"
#include "pv/storesession.h"
#include "pv/deviceagent.h"
#include "pv/api/session_service.h"
#include "pv/data/decoderstack.h"
#include "pv/data/decode/annotation.h"
#include "pv/data/decode/decoder.h"
#include "pv/data/decode/decoderstatus.h"
#include "pv/data/logicsnapshot.h"
#include "pv/data/analogsnapshot.h"
#include "pv/data/dsosnapshot.h"
#include "pv/data/mathstack.h"
#include "pv/data/spectrumstack.h"
#include "pv/data/formatcapability.h"
#include "pv/data/inputimporter.h"
#include "pv/data/iooptions.h"
#include "pv/model/decodetrace.h"
#include "pv/model/analogsignal.h"
#include "pv/model/dial.h"
#include "pv/model/dsosignal.h"
#include "pv/model/lissajoustrace.h"
#include "pv/model/mathtrace.h"
#include "pv/model/spectrumtrace.h"
#include "pv/model/signal.h"
#include "pv/model/viewstate.h"
#include "pv/model/measure.h"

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

/* Runs f on the core thread: at once when already there, else queued. */
void on_core(std::function<void()> f)
{
    pv::util::EventLoop *loop = pv::util::EventLoop::instance();
    if (!loop)
        return;
    loop->invoke(std::move(f));
}

/* The render lock (design 4.1): the core thread holds it exclusively while
 * it dispatches any event (Rust's jobs, timers, queued calls, decode-done),
 * so trace, decoder and view-data structures only change while it is held.
 * The render_* queries take it shared with try_to_lock: when the core is
 * busy they answer "busy" at once and the renderer keeps its last frame, so
 * the render thread never waits for the core and the core waits for at most
 * one query. Capture threads never take it (they take the session's
 * view_data_lock() for first payloads, and the snapshots' own mutexes). */
std::shared_mutex g_render_lock;
std::thread::id g_core_thread;
std::atomic<bool> g_ready{false};
thread_local int t_dispatch_depth = 0;

/* The core loop's dispatch hook: every task and timer callback runs under the
 * render lock. */
void dispatch_under_render_lock(const pv::util::EventLoop::Task &fn)
{
    if (std::this_thread::get_id() != g_core_thread) {
        fn();
        return;
    }

    // Nested loops (process_events, run_until) dispatch inside a dispatch:
    // lock once.
    if (t_dispatch_depth++ == 0)
        g_render_lock.lock();
    struct Unlock {
        ~Unlock() {
            if (--t_dispatch_depth == 0)
                g_render_lock.unlock();
        }
    } unlock;
    fn();
}

class SessionCallback;
struct Slot;
struct TriggerSlotState;

/* The active session's parts, reached through the old `core().session->`
 * spelling; activating another session re-points them. */
template <typename T>
struct ActiveRef {
    T *ptr = nullptr;
    T *operator->() const { return ptr; }
    T *get() const { return ptr; }
    T &operator*() const { return *ptr; }
};

/* The slot id events are for: callbacks on other threads compare against it. */
std::atomic<int> g_active_id{-1};

// Defined once Slot is: the callbacks reach their own session by id.
pv::SigSession *slot_session(int id);
void slot_message(int id, int msg);
// Defined after load_decoder_array below.
void load_demo_decoders();
double step_timebase(int dir);

class SessionDataGetter : public ISessionDataGetter
{
public:
    bool genSessionData(std::string &str) override;
};

struct Core
{
    std::unique_ptr<pv::util::EventLoop> loop;
    std::vector<std::unique_ptr<Slot>> tabs;
    Slot *active = nullptr;
    int next_slot_id = 0;
    ActiveRef<pv::SigSession> session;
    ActiveRef<SessionCallback> callback;
    ActiveRef<pv::api::SessionService> service;
    std::unique_ptr<pv::StoreSession> store;
    SessionDataGetter data_getter;
    bool store_is_save = false;
    std::atomic<uint64_t> received_bytes{0};
};

Core *g_core = nullptr;
// The firmware folder (`<resources>/res`): shipped default profiles are there.
std::string g_firmware_dir;
// The resource folder (`core/resources`): the demo's pattern files are in `demo/`.
std::string g_resource_dir;
char g_arg0[] = "pxstudio-core";

Core &core()
{
    if (!g_core)
        fail(ErrorCode::InternalError, "the core is not initialised");
    return *g_core;
}

/* Session callbacks fire on libsigrok's and the decoders' threads as well
 * as on the core thread. They never touch NSH: they queue core-side work
 * (what the Qt MainWindow used to do) and push events to Rust. */
class SessionCallback : public ISessionCallback, public IMessageSink
{
public:
    explicit SessionCallback(int slot_id) : id(slot_id) {}

    /* Events of a session in the background reach no one: the UI shows the
     * active session only. */
    bool live() const { return g_active_id.load() == id; }

    void session_error() override
    {
        const int slot = id;
        on_core([slot]() {
            if (!g_core)
                return;
            pv::SigSession *s = slot_session(slot);
            if (!s)
                return;
            const int err = static_cast<int>(s->get_error());
            if (s->is_working())
                s->stop_capture();
            if (g_active_id.load() != slot)
                return;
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
    void data_updated() override { if (live()) push(EventKind::DataUpdated); }
    void update_capture() override { if (live()) push(EventKind::DataUpdated); }
    void cur_snap_samplerate_changed() override { if (live()) push(EventKind::DataUpdated); }
    void signals_changed() override { if (live()) push(EventKind::SignalsChanged); }
    void receive_trigger(uint64_t pos) override
    {
        const int slot = id;
        on_core([slot, pos]() {
            if (pv::SigSession *s = slot_session(slot))
                s->view_state()->set_trig_index(static_cast<int64_t>(pos));
        });
        if (!live())
            return;
        push(EventKind::TriggerReceived, 0, pos);
    }
    void frame_ended() override { if (live()) push(EventKind::FrameEnded); }
    void frame_began() override { if (live()) push(EventKind::FrameBegan); }
    void show_region(uint64_t start, uint64_t end, bool keep) override
    {
        const int slot = id;
        on_core([slot, start, end, keep]() {
            if (pv::SigSession *s = slot_session(slot))
                s->view_state()->show_region(start, end, keep);
        });
    }
    void show_wait_trigger() override { if (live()) push(EventKind::DataUpdated); }
    void repeat_hold(int percent) override
    {
        if (!live())
            return;
        push(EventKind::RepeatHold, 0, percent < 0 ? 0 : static_cast<uint64_t>(percent));
    }
    void decode_done() override { if (live()) push(EventKind::DecodeDone); }
    void receive_data_len(uint64_t len) override
    {
        if (!live())
            return;
        if (g_core)
            g_core->received_bytes = len;
        push(EventKind::ReceivedLength, 0, len);
    }
    void receive_header() override {}
    void trigger_message(int msg) override
    {
        const int slot = id;
        on_core([slot, msg]() { slot_message(slot, msg); });
    }
    void delay_prop_msg(const std::string &text) override
    {
        if (!text.empty())
            push(EventKind::Message, MSG_LEVEL_WARNING, 0, text);
    }
    void post_message(int level, const std::string &text) override
    {
        push(EventKind::Message, level, 0, text);
    }

private:
    int id;
};

/* One session of the app: PXTOOL's tab (MainWindow's SessionItem). The
 * active one is what every `core().session` call reaches. A session in the
 * background keeps its data, decoders and settings; its capture is stopped. */
struct Slot
{
    int id = 0;
    std::unique_ptr<pv::SigSession> session;
    std::unique_ptr<SessionCallback> callback;
    // Destroyed first: it listens to the session.
    std::unique_ptr<pv::api::SessionService> service;
    // The bridge-side trigger copy while the session is in the background.
    std::shared_ptr<TriggerSlotState> trigger;
    // Captures started in this session (DSV_MSG_START_COLLECT_WORK_PREV).
    uint64_t captures = 0;
    // Channel index -> the name the user typed (or a file gave) for it, and
    // the name the driver had before; both only for typed channels.
    std::map<int, std::string> typed_names;
    std::map<int, std::string> driver_names;
};

Slot *find_slot(int id)
{
    if (!g_core)
        return nullptr;
    for (auto &s : g_core->tabs)
        if (s->id == id)
            return s.get();
    return nullptr;
}

pv::SigSession *slot_session(int id)
{
    Slot *s = find_slot(id);
    return s ? s->session.get() : nullptr;
}

/* Drops the typed names of `slot` before its device is closed, giving the
 * driver its own channel names back: a driver that outlives the switch
 * (the device opened again later) does not keep them. */
void reset_channel_names(Slot &slot)
{
    DeviceAgent *dev = slot.session->get_device();
    if (dev->have_instance()) {
        for (GSList *l = dev->get_channels(); l; l = l->next) {
            auto *ch = static_cast<sr_channel *>(l->data);
            if (!ch)
                continue;
            auto typed = slot.typed_names.find(ch->index);
            auto driver = slot.driver_names.find(ch->index);
            if (typed != slot.typed_names.end() && driver != slot.driver_names.end() && ch->name &&
                typed->second == ch->name)
                dev->set_channel_name(ch->index, driver->second.c_str());
        }
    }
    slot.typed_names.clear();
    slot.driver_names.clear();
}
void slot_message(int id, int msg)
{
    Slot *slot = find_slot(id);
    if (!slot)
        return;
    pv::SigSession *session = slot->session.get();
    session->broadcast_msg(msg);

    const bool live = slot == g_core->active;
    pv::model::ViewState *vs = session->view_state();
    DeviceAgent *dev = session->get_device();
    switch (msg) {
    case DSV_MSG_START_COLLECT_WORK_PREV:
        slot->captures++;
        if (live)
            g_core->received_bytes = 0;
        vs->capture_init();
        break;
    case DSV_MSG_CURRENT_DEVICE_CHANGED:
        // Typed channel names never carry over to another device.
        slot->typed_names.clear();
        slot->driver_names.clear();
        if (dev->have_instance() && dev->get_work_mode() == LOGIC && !dev->is_file())
            vs->auto_set_max_scale();
        // PXTOOL's MainWindow loads the demo pattern's decoders here
        // (load_demo_decoder_config); set_device removed the old ones.
        if (live && dev->have_instance() && dev->is_demo())
            load_demo_decoders();
        break;
    case DSV_MSG_DEVICE_MODE_CHANGED:
        if (dev->have_instance() && dev->get_work_mode() == LOGIC && !dev->is_file())
            vs->auto_set_max_scale();
        break;
    default:
        break;
    }
    if (live)
        push(EventKind::CoreMessage, msg);
    else
        push(EventKind::SessionsChanged);
}

pv::api::SessionService *new_service(pv::SigSession *session)
{
    return new pv::api::SessionService(session, session->get_device());
}

/* A new empty session: no device yet, never reused ids. */
Slot *add_slot(Core &c)
{
    auto slot = std::make_unique<Slot>();
    slot->id = c.next_slot_id++;
    slot->callback.reset(new SessionCallback(slot->id));
    slot->session.reset(new pv::SigSession());
    slot->session->set_callback(slot->callback.get());
    slot->session->set_message_sink(slot->callback.get());
    slot->service.reset(new_service(slot->session.get()));

    const int id = slot->id;
    pv::model::ViewState *vs = slot->session->view_state();
    vs->set_width(1000);
    // The oscilloscope zooms by stepping the time per division.
    vs->hori_knob = [](int dir) { return step_timebase(dir); };
    // Every change, whoever makes it, reaches the renderer's mirror at once
    // (core_view_published), then the pump through the event.
    vs->on_changed = [id]() {
        if (g_active_id.load() != id)
            return;
        core_view_published(view_state());
        push(EventKind::ViewChanged);
    };
    Slot *raw = slot.get();
    c.tabs.push_back(std::move(slot));
    return raw;
}

/* Makes `slot` the one `core().session`, `.service` and `.callback` reach. */
void point_at(Core &c, Slot *slot)
{
    c.active = slot;
    c.session.ptr = slot->session.get();
    c.callback.ptr = slot->callback.get();
    c.service.ptr = slot->service.get();
    g_active_id = slot->id;
}

// Defined in the trigger section below.
void trigger_slot_save(Slot &slot);
void trigger_slot_load(Slot &slot);
pv::util::Json trigger_to_json();
bool trigger_from_json(const pv::util::Json &session);
void trigger_file_opened();
void trigger_device_opened();

// Defined in the session configuration section below.
void gen_config_json(pv::util::Json &root);
void remove_all_decoders();

bool SessionDataGetter::genSessionData(std::string &str)
{
    // The session entry of a saved file is the .dsc configuration.
    pv::util::Json root = pv::util::Json::object();
    gen_config_json(root);
    str = pv::util::dump_indented(root);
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

/* The options a decoder runs with (committed values, else the defaults), as
 * a JSON object: ints and doubles as numbers, "b" options as booleans, enum
 * values as their `get_decoder_options` representation. */
std::string decoder_options_json(pv::data::decode::Decoder *root)
{
    pv::util::Json out = pv::util::Json::object();
    const srd_decoder *dec = root->decoder();
    for (const GSList *o = dec->options; o; o = o->next) {
        const auto *opt = static_cast<const srd_decoder_option *>(o->data);
        if (!opt || !opt->id)
            continue;
        GVariant *v = root->get_option(opt->id);
        if (!v)
            continue;
        pv::util::Json value; // null when the type is none of these, as the Qt value was
        if (g_variant_is_of_type(v, G_VARIANT_TYPE("s"))) {
            value = std::string(g_variant_get_string(v, nullptr));
        } else if (g_variant_is_of_type(v, G_VARIANT_TYPE("d"))) {
            value = g_variant_get_double(v);
        } else if (g_variant_is_of_type(v, G_VARIANT_TYPE("b"))) {
            const bool b = g_variant_get_boolean(v);
            value = opt->values ? pv::util::Json(std::string(b ? "True" : "False")) : pv::util::Json(b);
        } else if (g_variant_is_of_type(v, G_VARIANT_TYPE("x"))) {
            value = static_cast<double>(g_variant_get_int64(v));
        } else if (g_variant_is_of_type(v, G_VARIANT_TYPE("t"))) {
            value = static_cast<double>(g_variant_get_uint64(v));
        } else if (g_variant_is_of_type(v, G_VARIANT_TYPE("y"))) {
            value = static_cast<int>(g_variant_get_byte(v));
        } else if (g_variant_is_of_type(v, G_VARIANT_TYPE("n"))) {
            value = static_cast<int>(g_variant_get_int16(v));
        } else if (g_variant_is_of_type(v, G_VARIANT_TYPE("q"))) {
            value = static_cast<int>(g_variant_get_uint16(v));
        } else if (g_variant_is_of_type(v, G_VARIANT_TYPE("i"))) {
            value = static_cast<int>(g_variant_get_int32(v));
        } else if (g_variant_is_of_type(v, G_VARIANT_TYPE("u"))) {
            value = static_cast<double>(g_variant_get_uint32(v));
        }
        g_variant_unref(v);
        out[std::string(opt->id)] = value;
    }
    return pv::util::dump_compact(out);
}

/* Starts decoding a decoder added after the capture (the capture pipeline
 * starts the ones that exist when data arrives). Deferred to the next turn
 * of the event loop, as SessionService::add_decoder does. */
void schedule_decode(const std::string &instance_id)
{
    pv::util::defer([instance_id]() {
        if (!g_core)
            return;
        pv::SigSession *s = g_core->session.get();
        if (s->is_working() || !s->have_view_data())
            return;
        pv::model::DecodeTrace *trace = nullptr;
        const int index = find_decoder(instance_id, &trace);
        if (index < 0 || !trace->decoder()->check_required_probes())
            return;
        // The whole capture, and a decode that runs even when the settings
        // were committed already (a restored decoder's are).
        trace->frame_ended();
        trace->decoder()->set_capture_end_flag(true);
        s->rst_decoder(index);
    });
}

rust::Vec<DecoderLoadRaw> load_decoder_array(const pv::util::Json &array)
{
    pv::StoreSession store(core().session.get());
    std::vector<pv::DecoderLoadResult> results;
    store.load_decoders(array, &results);

    rust::Vec<DecoderLoadRaw> out;
    auto &traces = core().session->get_decode_signals();
    for (auto &r : results) {
        DecoderLoadRaw raw;
        raw.saved_id = rust::String(r.saved_id);
        raw.resolved_id = rust::String(r.resolved_id);
        raw.missing_channels = r.missing_channels;
        raw.error = rust::String(r.error);
        if (r.trace_index >= 0 && r.trace_index < static_cast<int>(traces.size())) {
            const std::string id = decoder_instance_id(traces[r.trace_index]);
            raw.instance_id = rust::String(id);
            schedule_decode(id);
        }
        out.push_back(std::move(raw));
    }
    return out;
}

/* PXTOOL's MainWindow::load_demo_decoder_config: the demo pattern file's
 * `decoders` entry, and the view order its `session` entry gives the
 * channels (load_channel_view_indexs). Logic mode only, not for "random". */
void load_demo_decoders()
{
    pv::SigSession *s = core().session.get();
    DeviceAgent *dev = s->get_device();
    if (!dev->have_instance() || !dev->is_demo() || dev->get_work_mode() != LOGIC)
        return;
    const std::string pattern = dev->get_demo_operation_mode();
    if (pattern.empty() || pattern == "random")
        return;
    const std::string file = g_resource_dir + "/demo/logic/" + pattern + ".demo";
    ZipReader reader(file.c_str());
    if (!reader.HaveArchive())
        return;

    if (ZipInnerFileData *data = reader.GetInnterFileData("decoders")) {
        pv::util::Json doc;
        const bool parsed = pv::util::parse(std::string(data->data(), data->size()), doc);
        reader.ReleaseInnerFileData(data);
        if (parsed && doc.is_array())
            load_decoder_array(doc);
    }

    if (ZipInnerFileData *data = reader.GetInnterFileData("session")) {
        pv::util::Json doc;
        const bool parsed = pv::util::parse(std::string(data->data(), data->size()), doc);
        reader.ReleaseInnerFileData(data);
        if (parsed && doc.is_object() && pv::util::json_contains(doc, "channel")) {
            std::vector<int> view_indexes;
            for (const pv::util::Json &value :
                 pv::util::json_array(pv::util::json_member(doc, "channel"))) {
                const pv::util::Json &ch = pv::util::json_object(value);
                if (pv::util::json_contains(ch, "view_index"))
                    view_indexes.push_back(pv::util::json_int(pv::util::json_member(ch, "view_index")));
            }
            auto &signals = s->get_signals();
            const size_t n = std::min(view_indexes.size(), signals.size());
            for (size_t i = 0; i < n; i++)
                if (signals[i])
                    signals[i]->set_view_index(view_indexes[i]);
        }
    }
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

/* The time per division an oscilloscope offers (ns), longest first:
 * PXTOOL's 1-2-5 ladder from SR_CONF_MAX_TIMEBASE down to MIN_TIMEBASE. */
std::vector<uint64_t> timebase_list(DeviceAgent *dev)
{
    std::vector<uint64_t> list;
    if (!dev->have_instance() || dev->get_work_mode() != DSO)
        return list;
    uint64_t max = 0;
    uint64_t min = SR_NS(10);
    dev->get_config_uint64(SR_CONF_MAX_TIMEBASE, max);
    dev->get_config_uint64(SR_CONF_MIN_TIMEBASE, min);
    if (max == 0 || min == 0 || min > max)
        return list;
    for (uint64_t decade = 1; decade <= max; decade *= 10)
        for (uint64_t m : {1, 2, 5}) {
            const uint64_t t = m * decade;
            if (t >= min && t <= max)
                list.push_back(t);
        }
    list.push_back(max);
    list.push_back(min);
    std::sort(list.begin(), list.end(), std::greater<uint64_t>());
    list.erase(std::unique(list.begin(), list.end()), list.end());
    return list;
}
/* PXTOOL's SamplingBar::commit_hori_res: the sample rate follows the time
 * per division (the sample limit spread over the ten divisions, capped by
 * the device's DSO rate shared across the enabled channels), then the
 * timebase itself. Without data the new rate is applied at once. */
bool commit_timebase(uint64_t ns)
{
    pv::SigSession *s = core().session.get();
    DeviceAgent *dev = s->get_device();
    const uint64_t limit = dev->get_sample_limit();
    uint64_t max_rate = std::numeric_limits<uint64_t>::max();
    if (dev->supports_config(SR_CONF_MAX_DSO_SAMPLERATE) &&
        !dev->get_config_uint64(SR_CONF_MAX_DSO_SAMPLERATE, max_rate))
        return false;
    uint64_t rate = (uint64_t)(limit * (double)SR_SEC(1) / ((double)ns * DS_CONF_DSO_HDIVS));
    const int channels = s->get_ch_num(SR_CHANNEL_DSO) ? s->get_ch_num(SR_CHANNEL_DSO) : 1;
    if (max_rate != std::numeric_limits<uint64_t>::max())
        rate = std::min(rate, max_rate / channels);
    if (rate == 0)
        rate = 1;
    if (!dev->set_config_uint64(SR_CONF_SAMPLERATE, rate))
        return false;
    if (!dev->set_config_uint64(SR_CONF_TIMEBASE, ns))
        return false;
    if (!s->have_view_data())
        s->apply_samplerate();
    s->broadcast_msg(DSV_MSG_DEVICE_DURATION_UPDATED);
    return true;
}
/* ViewState::hori_knob: dir > 0 is a longer time per division, dir < 0 a
 * shorter one. The new timebase in ns, or -1 at the end of the list. */
double step_timebase(int dir)
{
    DeviceAgent *dev = core().session->get_device();
    const std::vector<uint64_t> list = timebase_list(dev);
    if (list.empty() || dir == 0)
        return -1;
    const uint64_t now = dev->get_time_base();
    size_t at = 0;
    for (size_t i = 0; i < list.size(); i++)
        if (list[i] >= now)
            at = i; // the nearest entry not shorter than the current one
    if (dir > 0) {
        if (at == 0)
            return -1;
        at--;
    } else {
        if (at + 1 >= list.size())
            return -1;
        at++;
    }
    if (!commit_timebase(list[at]))
        return -1;
    // The sample rate and time per division changed: the app's sampleConfig follows.
    push(EventKind::CoreMessage, DSV_MSG_DEVICE_DURATION_UPDATED);
    return (double)list[at];
}

} // namespace

// ===========================================================================
// Lifecycle
// ===========================================================================

namespace {
/* The core reads a few of PXTOOL's application options (AppConfig, which
 * PXTOOL loads from its settings file; PXStudio keeps its own and does not
 * load that file). They start at PXTOOL's defaults, and the app sets the
 * three it keeps with set_display_options. */
void init_app_options()
{
    AppOptions &o = AppConfig::Instance().appOptions;
    o = AppOptions();
    o.version = APP_CONFIG_VERSION;
    o.quickScroll = true;
    o.warnofMultiTrig = true;
    o.originalData = false;
    o.ableSaveLog = false;
    o.appendLogMode = false;
    o.logLevel = 3;
    o.transDecoderDlg = true;
    o.trigPosDisplayInMid = true;
    o.displayProfileInBar = false;
    o.swapBackBufferAlways = false;
    o.autoScrollLatestData = true;
    o.fontSize = 9.0f;
    o.triggersVisible = true;
    o.signalHeightMultiple = 0;
}

/* An xlog receiver (any thread, with xlog's lock held): the line goes to Rust,
 * which only queues it. */
void core_log_receiver(int level, const char *domain, const char *msg, int length)
{
    static const uint8_t none[1] = {0};
    const uint8_t *d = domain ? reinterpret_cast<const uint8_t *>(domain) : none;
    const uint8_t *m = msg ? reinterpret_cast<const uint8_t *>(msg) : none;
    core_line(level, rust::Slice<const uint8_t>(d, domain ? std::strlen(domain) : 0),
                  rust::Slice<const uint8_t>(m, (msg && length > 0) ? static_cast<size_t>(length) : 0));
}
} // namespace

void init_core(const CoreOptions &options)
{
    if (g_core)
        fail(ErrorCode::InvalidState, "the core is initialised already");

    auto *c = new Core();
    g_core_thread = std::this_thread::get_id();
    // What the old QCoreApplication knew: the application name (the settings file, the
    // user data folder) and the folder the app's own files are beside.
    pv::util::set_application_name(g_arg0);
    pv::util::set_executable_dir(std::string(options.resource_dir));
    // The core's own log: no console receiver; every line goes to Rust, which
    // writes the log file (src/log). libsigrok logs through this same context
    // (SigSession::init gives it dsv_log_context()), so one receiver gets both.
    init_app_options();
    dsv_log_init();
    if (xlog_context *log = dsv_log_context())
    {
        xlog_remove_receiver_by_index(log, 0);
        xlog_add_receiver_ex(log, core_log_receiver, nullptr);
    }
    c->loop.reset(new pv::util::EventLoop());
    c->loop->set_dispatch_hook(dispatch_under_render_lock);
    pv::util::EventLoop::set_instance(c->loop.get());

    const std::string resource_dir(options.resource_dir);
    const std::string lib_dir(options.lib_dir);
    ds_set_user_data_dir(resource_dir.c_str());

    Slot *first = add_slot(*c);
    point_at(*c, first);
    c->session->set_as_current();
    if (!c->session->init())
        fail(ErrorCode::InternalError, "libsigrok failed to initialise");
    // SigSession::init() points libsigrok at the app folder's res/; the
    // bridge knows where the resources really are.
    const std::string firmware_dir = resource_dir + "/res";
    g_firmware_dir = firmware_dir;
    g_resource_dir = resource_dir;
    ds_set_firmware_resource_dir(firmware_dir.c_str());

    if (srd_init(lib_dir.c_str()) != SRD_OK)
        fail(ErrorCode::InternalError, "libsigrokdecode failed to initialise");
    if (srd_decoder_load_all() != SRD_OK)
        fail(ErrorCode::InternalError, "the C decoder plugins failed to load");

    g_core = c;
    if (!c->session->set_default_device()) {
        g_core = nullptr;
        fail(ErrorCode::MissingDevice, "no default device");
    }
    core_view_published(view_state());
    g_ready = true;
}

int32_t exec_core()
{
    if (pv::util::EventLoop *loop = pv::util::EventLoop::instance())
        loop->run();
    return 0;
}

void wake_core()
{
    pv::util::EventLoop *loop = pv::util::EventLoop::instance();
    if (!loop)
        return;
    loop->post([]() { core_drain_jobs(); });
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
    d.name = rust::String(dev->name());
    d.driver = rust::String(dev->driver_name());
    d.path = rust::String(dev->path());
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
    // A device is open in one tab only; the demo runs in every tab.
    for (auto &slot : core().tabs) {
        if (slot.get() == core().active)
            continue;
        DeviceAgent *other = slot->session->get_device();
        if (other->have_instance() && other->handle() == handle && !other->is_demo())
            fail(ErrorCode::DeviceError, "the device is open in another tab");
    }
    if (core().active)
        reset_channel_names(*core().active);
    if (!core().session->set_device(handle))
        fail(ErrorCode::DeviceError, "the device could not be opened");
    trigger_device_opened();
}

rust::Vec<DecoderLoadRaw> open_file(rust::Str path)
{
    require_idle();
    const std::string file = std::string(path);
    if (!pv::util::is_regular_file(file))
        fail(ErrorCode::LoadFailed, "no such file: " + std::string(path));
    const std::string name = file;
    if (!core().session->set_file(file))
        fail(ErrorCode::LoadFailed, "the file could not be opened: " + std::string(path));

    // The trigger saved with the file is shown, not armed. A file without one
    // (an older .dsl) leaves the defaults.
    trigger_file_opened();
    {
        ZipReader reader(name.c_str());
        ZipInnerFileData *data = reader.HaveArchive() ? reader.GetInnterFileData("session") : nullptr;
        if (data) {
                        pv::util::Json doc;
            const bool parsed = pv::util::parse(std::string(data->data(), data->size()), doc);
            reader.ReleaseInnerFileData(data);
            if (parsed && doc.is_object())
                trigger_from_json(doc);
        }
    }
    push(EventKind::TriggerChanged);

    rust::Vec<DecoderLoadRaw> results;
    DeviceAgent *dev = core().session->get_device();
    if (dev->get_work_mode() == LOGIC) {
        ZipReader reader(name.c_str());
        ZipInnerFileData *data = reader.HaveArchive() ? reader.GetInnterFileData("decoders") : nullptr;
        if (data) {
                        pv::util::Json doc;
            const bool parsed = pv::util::parse(std::string(data->data(), data->size()), doc);
            reader.ReleaseInnerFileData(data);
            if (parsed && doc.is_array()) {
                results = load_decoder_array(doc);
            }
        }
    }
    // A file is read like an instant capture (PXTOOL did the same).
    if (!core().session->start_capture(true))
        fail(ErrorCode::LoadFailed, "the file's data could not be read");
    return results;
}

// ===========================================================================
// Sessions
// ===========================================================================

namespace {
SessionRaw slot_raw(Slot &slot)
{
    SessionRaw r;
    r.id = slot.id;
    DeviceAgent *dev = slot.session->get_device();
    const bool present = dev->have_instance();
    const bool file = present && dev->is_file();
    r.kind = rust::String(file ? "file" : "device");
    const std::string name = present ? dev->name() : std::string();
    r.device_name = rust::String(name);
    r.path = rust::String(file ? dev->path() : std::string());
    // PXTOOL names an imported file's tab by its base name (no extension).
    std::string title = file && dev->driver_name() != "input" ? pv::util::file_name(dev->path()) : name;
    if (title.empty())
        title = name;
    r.title = rust::String(title);
    r.active = &slot == core().active;
    r.running = slot.session->is_working();
    r.have_data = slot.session->have_view_data();
    return r;
}

void refuse_when_storing()
{
    if (core().store && core().store->is_busy())
        fail(ErrorCode::SessionBusy, "a save or export is running");
}

/* PXTOOL's switch_to_session: the outgoing session stops its capture and
 * keeps its channel settings, the target takes libsigrok's one active
 * device (a session in the background holds no device open). */
void activate_slot(Slot *target)
{
    Core &c = core();
    if (target == c.active)
        return;
    refuse_when_storing();
    Slot *old = c.active;
    if (old) {
        if (old->session->is_working())
            old->session->stop_capture();
        old->session->save_channel_enabled_states();
        trigger_slot_save(*old);
    }
    point_at(c, target);
    pv::SigSession *session = target->session.get();
    session->set_as_current();
    DeviceAgent *dev = session->get_device();
    if (dev->have_instance() && !dev->is_custom_device() && dev->handle() != NULL_HANDLE) {
        struct ds_device_full_info info;
        const bool held = ds_get_actived_device_info(&info) == SR_OK && info.handle == dev->handle();
        if (!held && ds_active_device(dev->handle()) == SR_OK) {
            // Opening a device recreates its channels: the signals follow.
            dev->update();
            session->restore_channel_enabled_states();
            session->refresh_signal_probes();
        }
    }
    trigger_slot_load(*target);
    core_view_published(view_state());
}

/* Stops and destroys a session that is not the active one. A file's device
 * stays in libsigrok's list, as after open_file: ds_remove_device cannot be
 * trusted with it (the session driver's dev_destroy returns no value, so the
 * removal can fail with the device freed and still listed). */
void destroy_slot(Slot *slot)
{
    Core &c = core();
    // Close() stops the decoders and the capture, and clears the global the
    // library's callbacks use: the active session takes it back below.
    slot->session->Close();
    c.session->set_as_current();
    for (auto it = c.tabs.begin(); it != c.tabs.end(); ++it) {
        if (it->get() == slot) {
            c.tabs.erase(it);
            break;
        }
    }
}
} // namespace

rust::Vec<SessionRaw> session_list()
{
    rust::Vec<SessionRaw> out;
    for (auto &slot : core().tabs)
        out.push_back(slot_raw(*slot));
    return out;
}

SessionCreateRaw session_create(rust::Str path)
{
    Core &c = core();
    refuse_when_storing();
    if (c.session->is_working())
        c.session->stop_capture();
    Slot *previous = c.active;
    Slot *slot = add_slot(c);
    c.session->set_as_current();
    SessionCreateRaw out;
    out.id = slot->id;
    try {
        activate_slot(slot);
        if (path.empty()) {
            if (!slot->session->set_default_device())
                fail(ErrorCode::MissingDevice, "no default device");
        } else {
            out.decoders = open_file(path);
        }
    } catch (...) {
        if (c.active != previous)
            activate_slot(previous);
        destroy_slot(slot);
        throw;
    }
    push(EventKind::SessionsChanged);
    return out;
}

void session_activate(int32_t id)
{
    Slot *slot = find_slot(id);
    if (!slot)
        fail(ErrorCode::InvalidRequest, "no session has the id " + std::to_string(id));
    activate_slot(slot);
    push(EventKind::SessionsChanged);
}

void session_close(int32_t id)
{
    Core &c = core();
    Slot *slot = find_slot(id);
    if (!slot)
        fail(ErrorCode::InvalidRequest, "no session has the id " + std::to_string(id));
    if (c.tabs.size() <= 1)
        fail(ErrorCode::InvalidRequest, "the last session cannot be closed");
    refuse_when_storing();
    if (slot == c.active) {
        // The neighbour on the right, else the one on the left.
        size_t at = 0;
        while (c.tabs[at].get() != slot)
            at++;
        activate_slot(c.tabs[at + 1 < c.tabs.size() ? at + 1 : at - 1].get());
    }
    destroy_slot(slot);
    push(EventKind::SessionsChanged);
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
    r.captures = core().active->captures;
    // Where the trigger is (PXTOOL's "Waiting for Trigger!", "Trig'd",
    // "Auto"): only while a triggered capture runs.
    r.trigger_phase = 0;
    DeviceAgent *dev = s->get_device();
    if (s->is_working() && !st.is_instant && dev->have_instance()) {
        const bool fired = st.triggered || s->is_triged();
        if (dev->get_work_mode() == LOGIC && ds_trigger_get_en()) {
            r.trigger_phase = fired ? 2 : 1;
        } else if (dev->get_work_mode() == DSO) {
            const int source = dso_trigger().source;
            r.trigger_phase = source == DSO_TRIGGER_AUTO ? 3 : fired ? 2 : 1;
        }
    }
    return r;
}

void prepare_logic_trigger_for_start(bool instant);

void start_capture(bool instant)
{
    require_idle();
    prepare_logic_trigger_for_start(instant);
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

/* The most samples one capture can hold (PXTOOL's SamplingBar
 * update_sample_count_selector). 0 when the device does not say. */
static uint64_t hardware_depth(DeviceAgent *dev)
{
    uint64_t depth = 0;
    if (dev->supports_config(SR_CONF_HW_DEPTH) && dev->get_config_uint64(SR_CONF_HW_DEPTH, depth))
        return depth;
    return 0;
}

static bool rle_supported(DeviceAgent *dev)
{
    bool rle = false;
    return dev->get_work_mode() == LOGIC && dev->supports_config(SR_CONF_RLE_SUPPORT) &&
           dev->get_config_bool(SR_CONF_RLE_SUPPORT, rle) && rle;
}

/* PXTOOL's SamplingBar::LogicMaxSWDepth64 and AnalogMaxSWDepth. */
static const uint64_t kLogicMaxSwDepth = 16ull * 1000 * 1000 * 1000;
static const uint64_t kAnalogMaxSwDepth = 100ull * 1000 * 1000;

/* The sample counts a capture can be set to: PXTOOL's 1-2-5 ladder, counted
 * in samples (not durations), each aligned up to 1024 samples, ascending. */
static std::vector<uint64_t> sample_depth_list(DeviceAgent *dev)
{
    std::vector<uint64_t> list;
    if (!dev->have_instance())
        return list;
    const int mode = dev->get_work_mode();
    uint64_t hw = hardware_depth(dev);
    if (hw == 0)
        hw = dev->get_sample_limit();
    uint64_t max = hw;
    if (mode == LOGIC) {
        if (rle_supported(dev))
            max = std::min(hw * 1024, kLogicMaxSwDepth);
    } else if (mode == DSO) {
        uint64_t dso = 0;
        if (dev->supports_config(SR_CONF_MAX_DSO_SAMPLELIMITS) &&
            dev->get_config_uint64(SR_CONF_MAX_DSO_SAMPLELIMITS, dso) && dso > 0)
            max = dso;
    } else {
        max = std::min(hw, kAnalogMaxSwDepth);
    }
    if (max < 1024)
        return list;

    const uint64_t align = 1023;
    for (uint64_t decade = 1; decade <= max; decade *= 10) {
        for (uint64_t m : {1, 2, 5}) {
            const uint64_t n = std::min(((m * decade) + align) & ~align, max);
            if (n >= 1024 && n <= max)
                list.push_back(n);
        }
    }
    list.push_back(max);
    std::sort(list.begin(), list.end());
    list.erase(std::unique(list.begin(), list.end()), list.end());
    return list;
}

SampleConfigRaw sample_config()
{
    const pv::api::SampleConfig cfg = core().service->get_sample_config();
    SampleConfigRaw r;
    r.sample_rate = cfg.sample_rate;
    r.sample_limit = cfg.sample_limit;
    r.collect_mode = static_cast<int32_t>(cfg.collect_mode);
    r.work_mode = static_cast<int32_t>(core().service->get_work_mode());
    r.repeat_interval = cfg.repeat_interval;
    {
        DeviceAgent *d = core().session->get_device();
        r.repeat_fixed = d->have_instance() && (d->is_demo() || d->is_stream_mode());
    }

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
    for (uint64_t n : sample_depth_list(dev))
        r.sample_depths.push_back(n);
    r.hardware_depth = dev->have_instance() ? hardware_depth(dev) : 0;
    for (uint64_t t : timebase_list(dev))
        r.timebases.push_back(t);
    r.timebase_ns = r.timebases.empty() ? 0 : dev->get_time_base();
    if (dev->have_instance() && dev->is_demo()) {
        r.pattern = rust::String(dev->get_demo_operation_mode());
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
    // Past the hardware depth the device records run-length encoded
    // (PXTOOL's commit_settings); devices without RLE skip this.
    DeviceAgent *dev = core().session->get_device();
    if (rle_supported(dev) && dev->supports_config(SR_CONF_RLE))
        dev->set_config_bool(SR_CONF_RLE, limit > hardware_depth(dev));
    core().session->on_load_config_end();
}

void set_timebase(uint64_t ns)
{
    pv::SigSession *s = core().session.get();
    DeviceAgent *dev = s->get_device();
    if (!dev->have_instance() || dev->get_work_mode() != DSO)
        fail(ErrorCode::InvalidState, "the time per division is an oscilloscope setting");
    if (s->is_running_status() && s->is_instant())
        fail(ErrorCode::CaptureInProgress, "an instant capture is running");
    const std::vector<uint64_t> list = timebase_list(dev);
    if (std::find(list.begin(), list.end(), ns) == list.end())
        fail(ErrorCode::InvalidRequest, "the device has no such time per division");
    if (!commit_timebase(ns))
        fail(ErrorCode::ConfigInvalid, "the device refused the time per division");
    // PXTOOL's View::timebase_changed.
    s->view_state()->update_scale_offset();
    push(EventKind::ViewChanged);
    push(EventKind::CoreMessage, DSV_MSG_DEVICE_DURATION_UPDATED);
}
void set_work_mode(int32_t mode)
{
    require_idle();
    if (mode < 0 || mode > 2)
        fail(ErrorCode::InvalidRequest, "unknown work mode");
    check(core().service->switch_work_mode(static_cast<pv::api::WorkMode>(mode)));
    // PXTOOL's DSV_MSG_DEVICE_MODE_CHANGED handling for the demo: the
    // decoders go in every mode; back in logic the pattern's are loaded.
    DeviceAgent *dev = core().session->get_device();
    if (dev->have_instance() && dev->is_demo()) {
        remove_all_decoders();
        if (dev->get_work_mode() == LOGIC && dev->get_demo_operation_mode() != "random") {
            dev->update();
            load_demo_decoders();
        }
    }
}

namespace {
void apply_demo_pattern(const std::string &name);
} // namespace
void set_collect_mode(int32_t mode)
{
    require_idle();
    if (mode < 0 || mode > 2)
        fail(ErrorCode::InvalidRequest, "unknown collect mode");
    // PXTOOL fixes the repeat interval at 0.1 s for the demo and stream mode
    // (samplingbar.cpp on_collect_mode); other devices ask for it.
    DeviceAgent *dev = core().session->get_device();
    const bool changed = core().session->get_collect_mode() != mode;
    if (mode == static_cast<int32_t>(pv::api::CollectMode::Repeat) && dev->have_instance()
        && (dev->is_demo() || dev->is_stream_mode()))
        check(core().service->set_repeat_interval(0.1));
    check(core().service->set_collect_mode(static_cast<pv::api::CollectMode>(mode)));
    core().session->on_load_config_end();
    // PXTOOL's SamplingBar::on_mode_changed (samplingbar.cpp:1518-1555): a
    // new collect mode on the demo sets its pattern, Single `protocol`,
    // Repeat and Loop `random`, and broadcasts
    // DSV_MSG_DEMO_OPERATION_MODE_CHNAGED. Its combo is shown in logic mode
    // only and fires only for another mode.
    if (changed && dev->have_instance() && dev->is_demo() && dev->get_work_mode() == LOGIC)
        apply_demo_pattern(mode == static_cast<int32_t>(pv::api::CollectMode::Single) ? "protocol" : "random");
}

void set_repeat_interval(double seconds)
{
    require_idle();
    if (!std::isfinite(seconds) || seconds < 0.1 - 1e-9 || seconds > 10.0 + 1e-9)
        fail(ErrorCode::InvalidRequest, "the repeat interval is 0.1 to 10 seconds");
    check(core().service->set_repeat_interval(std::round(seconds * 10.0) / 10.0));
}
namespace {
/* Sets the demo's pattern and rebuilds its channels; decoders are left alone
 * (a loaded configuration brings its own, as PXTOOL's load_config_from_json). */
void switch_demo_pattern(const std::string &name)
{
    pv::SigSession *s = core().session.get();
    DeviceAgent *dev = s->get_device();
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

/* A pattern chosen in the Device panel or by the collect mode, then PXTOOL's
 * DSV_MSG_DEMO_OPERATION_MODE_CHNAGED / DSV_MSG_END_DEVICE_OPTIONS handling
 * (mainwindow.cpp:3868-3907). */
void apply_demo_pattern(const std::string &name)
{
    DeviceAgent *dev = core().session->get_device();
    const std::string before = dev->get_demo_operation_mode();
    // PXTOOL's DSV_MSG_DEMO_OPERATION_MODE_CHNAGED does nothing for the
    // pattern it has: the channels, the data and the decoders stay.
    if (name == before)
        return;
    switch_demo_pattern(name);
    // PXTOOL: only a pattern that differs from the last one swaps the
    // decoders; a protocol pattern collects once and brings its decoders.
    if (dev->get_work_mode() == LOGIC && dev->get_demo_operation_mode() != before) {
        remove_all_decoders();
        if (dev->get_demo_operation_mode() != "random") {
            check(core().service->set_collect_mode(pv::api::CollectMode::Single));
            load_demo_decoders();
        }
    }
}
} // namespace

void set_demo_pattern(rust::Str pattern)
{
    require_idle();
    DeviceAgent *dev = core().session->get_device();
    if (!dev->have_instance() || !dev->is_demo())
        fail(ErrorCode::ConfigNotSupported, "only the demo device has patterns");
    apply_demo_pattern(std::string(pattern));
}

// ===========================================================================
// Traces
// ===========================================================================

/* The name a decoder gives a channel it reads: `<protocol> <channel>` of the
 * oldest decoder that uses it (stacked decoders use no channels). */
std::map<int, std::string> decoder_channel_names()
{
    std::map<int, std::string> out;
    for (auto *trace : core().session->get_decode_signals()) {
        pv::data::DecoderStack *stack = trace ? trace->decoder() : nullptr;
        if (!stack || stack->stack().empty())
            continue;
        pv::data::decode::Decoder *dec = stack->stack().front();
        const srd_decoder *desc = dec->decoder();
        // The implementation tag the core appends ("I²C(C)") is not part of the protocol.
        std::string protocol = desc->name ? desc->name : "";
        for (const char *tag : {"(C)", "(Py)"}) {
            const size_t at = protocol.find(tag);
            if (at != std::string::npos)
                protocol.erase(at, strlen(tag));
        }
        while (!protocol.empty() && protocol.back() == ' ')
            protocol.pop_back();
        for (const GSList *l : {desc->channels, desc->opt_channels}) {
            for (const GSList *c = l; c; c = c->next) {
                const auto *ch = static_cast<const srd_channel *>(c->data);
                const int index = ch ? dec->binded_probe_index(ch) : -1;
                if (index >= 0 && ch->name && !out.count(index))
                    out[index] = protocol + " " + ch->name;
            }
        }
    }
    return out;
}
sr_channel *find_channel(int32_t index)
{
    DeviceAgent *dev = core().session->get_device();
    if (!dev->have_instance())
        return nullptr;
    for (GSList *l = dev->get_channels(); l; l = l->next) {
        auto *ch = static_cast<sr_channel *>(l->data);
        if (ch && ch->index == index)
            return ch;
    }
    return nullptr;
}
bool channel_typed(int32_t index)
{
    return core().active && core().active->typed_names.count(index);
}
/* The channel's name without a decoder: the typed one, else the driver's. */
std::string channel_base_name(int32_t index)
{
    if (core().active) {
        auto it = core().active->typed_names.find(index);
        if (it != core().active->typed_names.end())
            return it->second;
    }
    const sr_channel *ch = find_channel(index);
    return ch && ch->name ? ch->name : "";
}
rust::Vec<TraceRaw> traces()
{
    rust::Vec<TraceRaw> out;
    DeviceAgent *dev = core().session->get_device();
    if (!dev->have_instance())
        return out;
    const std::map<int, std::string> auto_names = decoder_channel_names();
    for (GSList *l = dev->get_channels(); l; l = l->next) {
        auto *ch = static_cast<sr_channel *>(l->data);
        if (!ch)
            continue;
        TraceRaw t;
        t.index = ch->index;
        t.kind = ch->type;
        t.enabled = ch->enabled;
        t.custom = channel_typed(ch->index);
        t.base_name = rust::String(channel_base_name(ch->index));
        auto automatic = auto_names.find(ch->index);
        t.name = (!t.custom && automatic != auto_names.end()) ? rust::String(automatic->second) : t.base_name;
        t.color = 0;
        if (auto *s = find_signal(ch->index))
            t.color = s->get_colour();
        out.push_back(std::move(t));
    }
    return out;
}
/* Sets the name the user types for a channel; an empty name (or the
 * driver's own) goes back to the driver's name and the automatic one. */
void set_trace_name(int32_t index, rust::Str name)
{
    Slot *slot = core().active;
    sr_channel *ch = find_channel(index);
    std::string text = pv::util::trim(std::string(name));
    if (slot && ch) {
        auto known = slot->driver_names.find(index);
        const std::string driver = known != slot->driver_names.end() ? known->second : std::string(ch->name ? ch->name : "");
        if (text.empty() || text == driver) {
            slot->typed_names.erase(index);
            slot->driver_names.erase(index);
            text = driver;
        } else {
            slot->driver_names.emplace(index, driver);
            slot->typed_names[index] = text;
        }
    }
    auto *s = find_signal(index);
    if (s) {
        core().session->set_trace_name(s, text);
    } else {
        check(core().service->set_channel_name(static_cast<int16_t>(index), text));
    }
    core().session->notify_signals_changed();
}
void set_trace_enabled(int32_t index, bool enabled)
{
    require_idle();
    check(core().service->set_channel_enabled(static_cast<int16_t>(index), enabled));
    // Math and the XY plot cannot run on a channel that is off: they go off with their source
    // (a signal reload that rebuilds the channels removes it as well).
    if (!enabled) {
        pv::model::MathTrace *math = core().session->get_math_trace();
        if (math && math->enabled() && (math->src1() == index || math->src2() == index)) {
            math->set_enable(false);
            push(EventKind::FunctionsChanged);
        }
        pv::model::LissajousTrace *xy = core().session->get_lissajous_trace();
        if (xy && xy->enabled() && (xy->xIndex() == index || xy->yIndex() == index)) {
            xy->set_enable(false);
            push(EventKind::FunctionsChanged);
        }
        for (auto *fft : core().session->get_spectrum_traces()) {
            if (fft->enabled() && fft->get_index() == index) {
                fft->set_enable(false);
                push(EventKind::FunctionsChanged);
            }
        }
    }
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
// Channel configuration (oscilloscope and data-acquisition channels)
// ===========================================================================

namespace {
/* Probe attenuation steps. The drivers give no list (PXTOOL lets the user
 * pick the factor freely), so the 1-2-5 ladder from 1x to 1000x is offered
 * and any entry of it is accepted. */
const uint64_t kProbeFactors[] = {1, 2, 5, 10, 20, 50, 100, 200, 500, 1000};

pv::model::DsoSignal *as_dso(pv::model::Signal *s) { return dynamic_cast<pv::model::DsoSignal *>(s); }
pv::model::AnalogSignal *as_analog(pv::model::Signal *s) { return dynamic_cast<pv::model::AnalogSignal *>(s); }

/* The volts/div steps (mV) the driver offers, ascending. */
std::vector<uint64_t> probe_vdivs()
{
    std::vector<uint64_t> out;
    if (GVariant *list = config_list(SR_CONF_PROBE_VDIV)) {
        if (GVariant *v = g_variant_lookup_value(list, "vdivs", G_VARIANT_TYPE("at"))) {
            gsize n = 0;
            auto *values = static_cast<const uint64_t *>(g_variant_get_fixed_array(v, &n, sizeof(uint64_t)));
            for (gsize i = 0; i < n; i++)
                out.push_back(values[i]);
            g_variant_unref(v);
        }
        g_variant_unref(list);
    }
    return out;
}

/* The couplings the driver offers (SR_DC_COUPLING 0, SR_AC_COUPLING 1, SR_GND_COUPLING 2). */
std::vector<int32_t> probe_couplings()
{
    std::vector<int32_t> out;
    if (GVariant *list = config_list(SR_CONF_PROBE_COUPLING)) {
        if (GVariant *v = g_variant_lookup_value(list, "coupling", G_VARIANT_TYPE("ay"))) {
            gsize n = 0;
            auto *values = static_cast<const uint8_t *>(g_variant_get_fixed_array(v, &n, sizeof(uint8_t)));
            for (gsize i = 0; i < n; i++)
                out.push_back(values[i]);
            g_variant_unref(v);
        }
        g_variant_unref(list);
    }
    return out;
}
} // namespace

rust::Vec<ChannelConfigRaw> channel_configs()
{
    rust::Vec<ChannelConfigRaw> out;
    pv::SigSession *session = core().session.get();
    DeviceAgent *dev = session->get_device();
    if (!dev->have_instance() || dev->get_work_mode() == LOGIC)
        return out;
    const std::vector<uint64_t> vdivs = probe_vdivs();
    const std::vector<int32_t> couplings = probe_couplings();
    for (auto *s : session->get_signals()) {
        auto *dso = as_dso(s);
        auto *analog = as_analog(s);
        if (!dso && !analog)
            continue;
        ChannelConfigRaw c;
        c.index = s->get_index();
        c.kind = dso ? SR_CHANNEL_DSO : SR_CHANNEL_ANALOG;
        c.enabled = s->enabled();
        if (dso) {
            c.vdiv = dso->get_vDialValue();
            c.offset = dso->get_zero_offset();
            c.offset_min = static_cast<int32_t>(dso->get_ref_min());
            c.offset_max = static_cast<int32_t>(dso->get_ref_max());
            c.coupling = dso->get_acCoupling();
            c.factor = dso->get_factor();
            c.auto_set = dso->auto_running();
        } else {
            c.vdiv = analog->get_vdiv();
            c.offset = analog->get_zero_offset();
            c.offset_min = static_cast<int32_t>(analog->get_ref_min());
            c.offset_max = static_cast<int32_t>(analog->get_ref_max());
            c.coupling = analog->get_acCoupling();
            c.factor = analog->get_factor();
        }
        for (uint64_t v : vdivs)
            c.vdivs.push_back(v);
        for (int32_t m : couplings)
            c.couplings.push_back(m);
        for (uint64_t f : kProbeFactors)
            c.factors.push_back(f);
        out.push_back(std::move(c));
    }
    return out;
}

void set_channel_config(int32_t index, bool has_vdiv, uint64_t vdiv, bool has_offset, int32_t offset,
                        bool has_coupling, int32_t coupling, bool has_factor, uint64_t factor)
{
    pv::SigSession *session = core().session.get();
    DeviceAgent *dev = session->get_device();
    if (!dev->have_instance())
        fail(ErrorCode::MissingDevice, "no device");
    if (dev->get_work_mode() == LOGIC)
        fail(ErrorCode::InvalidState, "channel settings apply in oscilloscope or data acquisition mode");
    if (session->is_running_status() && session->is_instant())
        fail(ErrorCode::CaptureInProgress, "an instant capture is running");
    if (core().store && core().store->is_busy())
        fail(ErrorCode::SessionBusy, "a save or export is running");

    pv::model::Signal *s = find_signal(index);
    auto *dso = s ? as_dso(s) : nullptr;
    auto *analog = s ? as_analog(s) : nullptr;
    if (!dso && !analog)
        fail(ErrorCode::ChannelNotFound, "no oscilloscope or analog channel has the index " + std::to_string(index));
    if (!(has_vdiv || has_offset || has_coupling || has_factor))
        return;
    if (!s->enabled())
        fail(ErrorCode::InvalidState, "channel " + std::to_string(index) + " is off");

    // Everything is checked before anything is applied.
    if (has_vdiv) {
        const std::vector<uint64_t> list = probe_vdivs();
        if (std::find(list.begin(), list.end(), vdiv) == list.end())
            fail(ErrorCode::InvalidRequest, "the device has no such volts per division");
    }
    if (has_offset) {
        const double lo = dso ? dso->get_ref_min() : analog->get_ref_min();
        const double hi = dso ? dso->get_ref_max() : analog->get_ref_max();
        if (offset < lo || offset > hi)
            fail(ErrorCode::InvalidRequest, "the offset must be " + std::to_string(static_cast<int>(lo)) + " to " +
                                                std::to_string(static_cast<int>(hi)));
    }
    if (has_coupling) {
        const std::vector<int32_t> list = probe_couplings();
        if (std::find(list.begin(), list.end(), coupling) == list.end())
            fail(ErrorCode::InvalidRequest, "the device has no such coupling");
    }
    if (has_factor && std::find(std::begin(kProbeFactors), std::end(kProbeFactors), factor) == std::end(kProbeFactors))
        fail(ErrorCode::InvalidRequest, "unknown probe factor");

    const sr_channel *ch = s->probe();
    if (has_vdiv) {
        const bool ok = dso ? dso->set_vdiv(vdiv) : dev->set_config_uint64(SR_CONF_PROBE_VDIV, vdiv, ch, NULL);
        if (!ok)
            fail(ErrorCode::ConfigInvalid, "the device refused the volts per division");
    }
    if (has_offset) {
        if (dso)
            dso->set_zero_offset(offset);
        else
            analog->set_zero_offset(offset);
    }
    if (has_coupling) {
        if (dso)
            dso->set_acCoupling(static_cast<uint8_t>(coupling));
        else if (!dev->set_config_byte(SR_CONF_PROBE_COUPLING, coupling, ch, NULL))
            fail(ErrorCode::ConfigInvalid, "the device refused the coupling");
    }
    if (has_factor) {
        if (dso)
            dso->set_factor(factor);
        else if (!dev->set_config_uint64(SR_CONF_PROBE_FACTOR, factor, ch, NULL))
            fail(ErrorCode::ConfigInvalid, "the device refused the probe factor");
    }
    push(EventKind::ProbesChanged);
}

// ===========================================================================
// Functions: math, FFT and Lissajous (oscilloscope mode)
// ===========================================================================
namespace {

/* Enabled oscilloscope channels, in signal order. */
std::vector<pv::model::DsoSignal *> enabled_dso()
{
    std::vector<pv::model::DsoSignal *> out;
    for (auto *s : core().session->get_signals())
        if (auto *dso = as_dso(s))
            if (dso->enabled())
                out.push_back(dso);
    return out;
}

pv::model::DsoSignal *dso_by_index(int32_t index)
{
    for (auto *s : core().session->get_signals())
        if (s && s->get_index() == index)
            return as_dso(s);
    return nullptr;
}

/* The volts-per-division steps a math of `type` on two channels offers, as
 * the dial would (value times the dial's factor, in thousandths of the
 * unit), and the step it starts at. */
struct MathDial
{
    std::vector<uint64_t> values;
    uint64_t factor = 1;
    uint64_t initial = 0;
};

MathDial math_dial(pv::model::DsoSignal *a, pv::model::DsoSignal *b, int type)
{
    MathDial out;
    pv::data::MathStack stack(core().session.get(), a, b, static_cast<pv::data::MathStack::MathType>(type));
    std::unique_ptr<pv::model::Dial> dial(stack.get_vDial());
    out.factor = std::max<uint64_t>(1, stack.default_factor());
    for (uint64_t i = 0; i < dial->get_count(); i++)
        out.values.push_back(dial->get_value(i) * out.factor);
    out.initial = stack.default_vDialValue() * out.factor;
    return out;
}

/* The FFT's options as the dialog of PXTOOL lists them. */
constexpr int kFftWindows = 5;

/* SR_CONF_MAX_DSO_SAMPLELIMITS / 2, or 0 when the device has none. */
uint64_t fft_sample_limit()
{
    DeviceAgent *dev = core().session->get_device();
    uint64_t limit = 0;
    // Like PXTOOL's dialog: ask the device, whether or not it lists the key.
    if (!dev->get_config_uint64(SR_CONF_MAX_DSO_SAMPLELIMITS, limit))
        return 0;
    return limit / 2;
}

std::vector<uint64_t> fft_lengths(uint64_t limit)
{
    std::vector<uint64_t> out;
    for (uint64_t l : pv::model::SpectrumTrace::get_length_support()) {
        if (l >= limit)
            break;
        out.push_back(l);
    }
    return out;
}

/* The intervals a length allows: powers of two up to limit / length. */
std::vector<int32_t> fft_intervals(uint64_t limit, uint64_t length)
{
    std::vector<int32_t> out;
    if (length == 0)
        return out;
    const uint64_t max = limit / length;
    for (uint64_t i = 1; i <= max && i <= (1u << 30); i *= 2)
        out.push_back(static_cast<int32_t>(i));
    return out;
}

pv::model::SpectrumTrace *fft_trace(int32_t index)
{
    for (auto *t : core().session->get_spectrum_traces())
        if (t && t->get_index() == index)
            return t;
    return nullptr;
}

pv::model::SpectrumTrace *fft_enabled_trace()
{
    for (auto *t : core().session->get_spectrum_traces())
        if (t && t->enabled())
            return t;
    return nullptr;
}

/* The trace the FFT options belong to: the enabled one, else the first
 * enabled oscilloscope channel's. */
pv::model::SpectrumTrace *fft_current(const std::vector<pv::model::DsoSignal *> &dsos)
{
    if (auto *t = fft_enabled_trace())
        return t;
    for (auto *d : dsos)
        if (auto *t = fft_trace(d->get_index()))
            return t;
    return nullptr;
}

void fft_defaults(FftStateRaw &f)
{
    f.available = false;
    f.enabled = false;
    f.source = -1;
    f.length = 0;
    f.interval = 1;
    f.window = 0;
    f.dc_ignored = true;
    f.y_mode = 0;
    f.dbv_range = 100;
    f.scale = 1;
    f.offset = 0;
    f.bin_hz = 0;
    f.nyquist_hz = 0;
    for (int r : pv::model::SpectrumTrace::get_dbv_ranges())
        f.dbv_ranges.push_back(r);
}

void fft_state(FftStateRaw &f, const std::vector<pv::model::DsoSignal *> &dsos)
{
    for (auto *d : dsos)
        f.sources.push_back(d->get_index());
    const uint64_t limit = fft_sample_limit();
    const auto lengths = fft_lengths(limit);
    for (uint64_t l : lengths)
        f.lengths.push_back(l);
    pv::model::SpectrumTrace *t = fft_current(dsos);
    if (!t || lengths.empty())
        return;
    f.available = true;
    pv::data::SpectrumStack *stack = t->get_spectrum_stack();
    f.enabled = t->enabled();
    f.source = t->get_index();
    // A stack that was never set up has the length PXTOOL's dialog starts at.
    f.length = stack->get_sample_num() ? stack->get_sample_num() : lengths.back();
    for (int32_t i : fft_intervals(limit, f.length))
        f.intervals.push_back(i);
    f.interval = stack->get_sample_interval();
    f.window = stack->get_windows_index();
    f.dc_ignored = stack->dc_ignored();
    f.y_mode = t->view_mode();
    f.dbv_range = t->dbv_range();
    f.scale = t->get_scale();
    f.offset = t->get_offset();
    const double rate = static_cast<double>(core().session->cur_snap_samplerate());
    f.bin_hz = rate / (static_cast<double>(f.length) * f.interval);
    f.nyquist_hz = f.bin_hz * static_cast<double>(f.length) / 2.0;
}

void xy_defaults(XyStateRaw &x)
{
    x.available = false;
    x.enabled = false;
    x.x = -1;
    x.y = -1;
    x.percent = 100;
    x.percent_min = 100;
}

void xy_state(XyStateRaw &x, const std::vector<pv::model::DsoSignal *> &dsos)
{
    pv::SigSession *session = core().session.get();
    for (auto *d : dsos)
        x.sources.push_back(d->get_index());
    x.available = dsos.size() >= 2;
    if (!x.available)
        return;
    x.percent_min = pv::model::lissajous_percent_min(session->cur_samplelimits());
    pv::model::LissajousTrace *t = session->get_lissajous_trace();
    if (t) {
        x.enabled = t->enabled();
        x.x = t->xIndex();
        x.y = t->yIndex();
        x.percent = pv::model::lissajous_clamp_percent(t->percent(), x.percent_min);
    } else {
        x.x = dsos[0]->get_index();
        x.y = dsos[1]->get_index();
        // PXTOOL's slider starts at its minimum.
        x.percent = x.percent_min;
    }
}

} // namespace

FunctionStateRaw functions_state()
{
    FunctionStateRaw r;
    MathStateRaw &m = r.math;
    m.available = false;
    m.enabled = false;
    m.op = 0;
    m.source1 = -1;
    m.source2 = -1;
    m.vdiv = 0;
    m.unit = rust::String("V");
    m.zero = 0.5;
    pv::SigSession *session = core().session.get();
    DeviceAgent *dev = session->get_device();
    fft_defaults(r.fft);
    xy_defaults(r.xy);
    if (!dev->have_instance() || dev->get_work_mode() != DSO)
        return r;
    const auto dsos = enabled_dso();
    fft_state(r.fft, dsos);
    xy_state(r.xy, dsos);
    for (auto *d : dsos)
        m.sources.push_back(d->get_index());
    m.available = dsos.size() >= 2;
    if (!m.available)
        return r;
    pv::model::MathTrace *trace = session->get_math_trace();
    if (trace) {
        m.enabled = trace->enabled();
        m.op = static_cast<int32_t>(trace->get_math_stack()->get_type());
        m.source1 = trace->src1();
        m.source2 = trace->src2();
        m.vdiv = trace->get_vDialValue() * trace->get_vDialfactor();
        // Zero is reported from the bottom of the lane, PXTOOL keeps it from the top.
        m.zero = 1.0 - trace->get_zero_ratio();
        m.unit = rust::String(trace->get_math_stack()->get_unit(1));
        const uint64_t factor = std::max<uint64_t>(1, trace->get_vDialfactor());
        auto *dial = trace->get_vDial();
        for (uint64_t i = 0; i < dial->get_count(); i++)
            m.vdivs.push_back(dial->get_value(i) * factor);
    } else {
        pv::data::MathStack stack(session, dsos[0], dsos[1], pv::data::MathStack::MATH_ADD);
        const MathDial dial = math_dial(dsos[0], dsos[1], 0);
        m.source1 = dsos[0]->get_index();
        m.source2 = dsos[1]->get_index();
        m.vdiv = dial.initial;
        m.unit = rust::String(stack.get_unit(1));
        for (uint64_t v : dial.values)
            m.vdivs.push_back(v);
    }
    return r;
}

void set_math(bool has_enabled, bool enabled, bool has_op, int32_t op, bool has_sources, int32_t source1,
              int32_t source2, bool has_vdiv, uint64_t vdiv, bool has_zero, double zero)
{
    pv::SigSession *session = core().session.get();
    DeviceAgent *dev = session->get_device();
    if (!dev->have_instance())
        fail(ErrorCode::MissingDevice, "no device");
    if (dev->get_work_mode() != DSO)
        fail(ErrorCode::InvalidState, "math applies in oscilloscope mode");
    if (core().store && core().store->is_busy())
        fail(ErrorCode::SessionBusy, "a save or export is running");
    if (!(has_enabled || has_op || has_sources || has_vdiv || has_zero))
        return;
    const auto dsos = enabled_dso();
    if (dsos.size() < 2)
        fail(ErrorCode::InvalidState, "math needs two enabled oscilloscope channels");
    pv::model::MathTrace *trace = session->get_math_trace();
    // The state the patch leads to.
    const bool was_enabled = trace && trace->enabled();
    int type = trace ? static_cast<int>(trace->get_math_stack()->get_type()) : 0;
    int32_t s1 = trace ? trace->src1() : dsos[0]->get_index();
    int32_t s2 = trace ? trace->src2() : dsos[1]->get_index();
    if (has_op) {
        if (op < pv::data::MathStack::MATH_ADD || op > pv::data::MathStack::MATH_DIV)
            fail(ErrorCode::InvalidRequest, "unknown math operation");
        type = op;
    }
    if (has_sources) {
        s1 = source1;
        s2 = source2;
    }
    pv::model::DsoSignal *a = dso_by_index(s1);
    pv::model::DsoSignal *b = dso_by_index(s2);
    if (has_sources) {
        for (int32_t s : {s1, s2}) {
            pv::model::DsoSignal *d = dso_by_index(s);
            if (!d)
                fail(ErrorCode::ChannelNotFound, "no oscilloscope channel has the index " + std::to_string(s));
            if (!d->enabled())
                fail(ErrorCode::InvalidState, "channel " + std::to_string(s) + " is off");
        }
    }
    const bool now_enabled = has_enabled ? enabled : was_enabled;
    if ((has_vdiv || has_zero) && !now_enabled)
        fail(ErrorCode::InvalidState, "math is off");
    if (has_zero && !(zero >= 0.0 && zero <= 1.0))
        fail(ErrorCode::InvalidRequest, "the zero line must be from 0 to 1");
    const bool structure = !trace || type != static_cast<int>(trace->get_math_stack()->get_type()) ||
                           s1 != trace->src1() || s2 != trace->src2();
    const bool rebuild = structure || (now_enabled && !was_enabled);
    if (has_vdiv) {
        const MathDial dial = math_dial(a, b, type);
        if (std::find(dial.values.begin(), dial.values.end(), vdiv) == dial.values.end())
            fail(ErrorCode::InvalidRequest, "math has no such volts per division");
    }
    // Everything is checked; apply. The render lock is held (this runs on the
    // core thread), so no query reads the trace while it is replaced.
    uint64_t keep_sel = 0;
    double keep_zero = 0.5;
    if (!structure) {
        keep_sel = trace->get_vDialSel();
        keep_zero = trace->get_zero_ratio();
    }
    if (rebuild) {
        session->math_rebuild(now_enabled, a, b, static_cast<pv::data::MathStack::MathType>(type));
        trace = session->get_math_trace();
        if (!structure) {
            // Switching math back on keeps its scale and zero line.
            trace->get_vDial()->set_sel(keep_sel);
            trace->set_zero_vrate(keep_zero);
        }
    } else if (was_enabled && !now_enabled) {
        trace->set_enable(false);
    }
    if (has_vdiv) {
        const uint64_t factor = std::max<uint64_t>(1, trace->get_vDialfactor());
        trace->get_vDial()->set_value(vdiv / factor);
    }
    if (has_zero)
        trace->set_zero_vrate(1.0 - zero);
    push(EventKind::FunctionsChanged);
}

void set_fft(bool has_enabled, bool enabled, bool has_source, int32_t source, bool has_length, uint64_t length,
             bool has_interval, int32_t interval, bool has_window, int32_t window, bool has_dc, bool dc_ignored,
             bool has_y_mode, int32_t y_mode, bool has_dbv, int32_t dbv_range)
{
    pv::SigSession *session = core().session.get();
    DeviceAgent *dev = session->get_device();
    if (!dev->have_instance())
        fail(ErrorCode::MissingDevice, "no device");
    if (dev->get_work_mode() != DSO)
        fail(ErrorCode::InvalidState, "the FFT applies in oscilloscope mode");
    if (core().store && core().store->is_busy())
        fail(ErrorCode::SessionBusy, "a save or export is running");
    if (!(has_enabled || has_source || has_length || has_interval || has_window || has_dc || has_y_mode || has_dbv))
        return;
    const auto dsos = enabled_dso();
    const uint64_t limit = fft_sample_limit();
    const auto lengths = fft_lengths(limit);
    pv::model::SpectrumTrace *cur = fft_current(dsos);
    if (dsos.empty() || !cur || lengths.empty())
        fail(ErrorCode::InvalidState, "the FFT needs an enabled oscilloscope channel");
    // The state the patch leads to, every value checked before one is applied.
    int32_t src = cur->get_index();
    if (has_source) {
        pv::model::DsoSignal *d = dso_by_index(source);
        if (!d)
            fail(ErrorCode::ChannelNotFound, "no oscilloscope channel has the index " + std::to_string(source));
        if (!d->enabled())
            fail(ErrorCode::InvalidState, "channel " + std::to_string(source) + " is off");
        src = source;
    }
    pv::model::SpectrumTrace *target = fft_trace(src);
    if (!target)
        fail(ErrorCode::ChannelNotFound, "no oscilloscope channel has the index " + std::to_string(src));
    pv::data::SpectrumStack *old = cur->get_spectrum_stack();
    uint64_t len = old->get_sample_num() ? old->get_sample_num() : lengths.back();
    if (has_length) {
        if (std::find(lengths.begin(), lengths.end(), length) == lengths.end())
            fail(ErrorCode::InvalidRequest, "the FFT has no such length");
        len = length;
    }
    const auto intervals = fft_intervals(limit, len);
    int32_t iv = old->get_sample_interval();
    if (has_interval) {
        if (std::find(intervals.begin(), intervals.end(), interval) == intervals.end())
            fail(ErrorCode::InvalidRequest, "the FFT has no such sample interval for this length");
        iv = interval;
    } else {
        // A longer length leaves fewer intervals: keep the largest that fits.
        while (iv > 1 && std::find(intervals.begin(), intervals.end(), iv) == intervals.end())
            iv /= 2;
    }
    int32_t win = old->get_windows_index();
    if (has_window) {
        if (window < 0 || window >= kFftWindows)
            fail(ErrorCode::InvalidRequest, "the FFT has no such window");
        win = window;
    }
    int32_t ymode = cur->view_mode();
    if (has_y_mode) {
        if (y_mode < 0 || y_mode > 1)
            fail(ErrorCode::InvalidRequest, "the FFT has no such Y axis mode");
        ymode = y_mode;
    }
    int32_t dbv = cur->dbv_range();
    if (has_dbv) {
        const auto ranges = pv::model::SpectrumTrace::get_dbv_ranges();
        if (std::find(ranges.begin(), ranges.end(), dbv_range) == ranges.end())
            fail(ErrorCode::InvalidRequest, "the FFT has no such dBV range");
        dbv = dbv_range;
    }
    const bool dc = has_dc ? dc_ignored : old->dc_ignored();
    const bool now_enabled = has_enabled ? enabled : cur->enabled();
    // Apply (PXTOOL's accept()): one source at a time.
    const bool moved = target != cur;
    for (auto *t : session->get_spectrum_traces())
        t->set_enable(false);
    pv::data::SpectrumStack *stack = target->get_spectrum_stack();
    stack->set_dc_ignore(dc);
    stack->set_sample_num(len);
    stack->set_sample_interval(iv);
    stack->set_windows_index(win);
    target->set_view_mode(static_cast<unsigned int>(ymode));
    target->set_dbv_range(dbv);
    if (moved)
        target->init_zoom();
    else
        target->set_scale(target->get_scale());
    target->set_enable(now_enabled);
    session->spectrum_rebuild();
    if (now_enabled && session->is_stopped_status())
        stack->calc_fft();
    push(EventKind::FunctionsChanged);
}

void fft_zoom(double steps, double anchor)
{
    pv::model::SpectrumTrace *t = fft_enabled_trace();
    if (!t)
        fail(ErrorCode::InvalidState, "the FFT is off");
    t->zoom(steps, anchor);
    push(EventKind::FunctionsChanged);
}

void fft_pan(double delta)
{
    pv::model::SpectrumTrace *t = fft_enabled_trace();
    if (!t)
        fail(ErrorCode::InvalidState, "the FFT is off");
    t->pan(delta);
    push(EventKind::FunctionsChanged);
}

void fft_zoom_fit()
{
    pv::model::SpectrumTrace *t = fft_enabled_trace();
    if (!t)
        fail(ErrorCode::InvalidState, "the FFT is off");
    t->init_zoom();
    push(EventKind::FunctionsChanged);
}

void set_xy(bool has_enabled, bool enabled, bool has_x, int32_t x, bool has_y, int32_t y, bool has_percent,
            int32_t percent)
{
    pv::SigSession *session = core().session.get();
    DeviceAgent *dev = session->get_device();
    if (!dev->have_instance())
        fail(ErrorCode::MissingDevice, "no device");
    if (dev->get_work_mode() != DSO)
        fail(ErrorCode::InvalidState, "the XY plot applies in oscilloscope mode");
    if (core().store && core().store->is_busy())
        fail(ErrorCode::SessionBusy, "a save or export is running");
    if (!(has_enabled || has_x || has_y || has_percent))
        return;
    const auto dsos = enabled_dso();
    if (dsos.size() < 2)
        fail(ErrorCode::InvalidState, "the XY plot needs two enabled oscilloscope channels");
    XyStateRaw cur;
    xy_defaults(cur);
    xy_state(cur, dsos);
    // The state the patch leads to, every value checked before one is applied.
    int32_t nx = cur.x, ny = cur.y;
    for (int pass = 0; pass < 2; pass++) {
        const bool given = pass == 0 ? has_x : has_y;
        const int32_t v = pass == 0 ? x : y;
        if (!given)
            continue;
        pv::model::DsoSignal *d = dso_by_index(v);
        if (!d)
            fail(ErrorCode::ChannelNotFound, "no oscilloscope channel has the index " + std::to_string(v));
        if (!d->enabled())
            fail(ErrorCode::InvalidState, "channel " + std::to_string(v) + " is off");
        (pass == 0 ? nx : ny) = v;
    }
    int32_t np = cur.percent;
    if (has_percent) {
        if (percent < cur.percent_min || percent > 100)
            fail(ErrorCode::InvalidRequest,
                 "the percent must be from " + std::to_string(cur.percent_min) + " to 100");
        np = percent;
    }
    const bool now_enabled = has_enabled ? enabled : cur.enabled;
    pv::model::LissajousTrace *trace = session->get_lissajous_trace();
    const bool same = trace && trace->xIndex() == nx && trace->yIndex() == ny && trace->percent() == np;
    if (same) {
        trace->set_enable(now_enabled);
    } else {
        // The render lock is held (this runs on the core thread), so no query
        // reads the trace while it is replaced.
        session->lissajous_rebuild(now_enabled, nx, ny, np);
    }
    push(EventKind::FunctionsChanged);
}

/* The device's automatic measurements of each enabled oscilloscope channel
 * (DsoSignal::update_measure, once per frame): every type between
 * DSO_MS_BEGIN and DSO_MS_END, `valid` false where PXTOOL shows "--". */
rust::Vec<DsoMeasurementRaw> dso_measurements()
{
    rust::Vec<DsoMeasurementRaw> out;
    pv::SigSession *session = core().session.get();
    DeviceAgent *dev = session->get_device();
    if (!dev->have_instance() || dev->get_work_mode() != DSO)
        return out;
    for (auto *s : session->get_signals()) {
        auto *dso = as_dso(s);
        if (!dso || !dso->enabled())
            continue;
        for (int t = DSO_MS_BEGIN + 1; t < DSO_MS_END; t++) {
            double value = 0;
            DsoMeasurementRaw m;
            m.channel = s->get_index();
            m.kind = t;
            m.valid = dso->measure_value(static_cast<DSO_MEASURE_TYPE>(t), value) && std::isfinite(value);
            m.value = m.valid ? value : 0;
            out.push_back(m);
        }
    }
    return out;
}

/* PXTOOL's "Auto" button: while the scope runs, steps the volts per division, the time per division and the
 * trigger level toward a steady display (DsoSignal::auto_step, after each frame, until it settles or 10 s). */
void dso_auto_set(int32_t channel)
{
    pv::SigSession *session = core().session.get();
    DeviceAgent *dev = session->get_device();
    if (!dev->have_instance() || dev->get_work_mode() != DSO)
        fail(ErrorCode::InvalidState, "auto set applies in oscilloscope mode");
    if (!session->is_running_status())
        fail(ErrorCode::CaptureNotStarted, "auto set needs a running capture");
    if (session->is_instant())
        fail(ErrorCode::CaptureInProgress, "an instant capture is running");
    auto *dso = as_dso(find_signal(channel));
    if (!dso)
        fail(ErrorCode::ChannelNotFound, "no oscilloscope channel has the index " + std::to_string(channel));
    if (!dso->enabled())
        fail(ErrorCode::InvalidState, "channel " + std::to_string(channel) + " is off");
    dso->auto_start();
    push(EventKind::ProbesChanged);
    push(EventKind::TriggerChanged);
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

/* The edges of logic channel `channel` between two samples, in either order
 * (PXTOOL's LogicSignal::edges, the Measure dock's edge rows). An edge is
 * counted at the sample where the new level starts, after the earlier
 * sample and up to the later one. */
EdgeCountRaw count_edges(int32_t channel, uint64_t start, uint64_t end)
{
    require_idle();
    pv::model::Signal *s = find_signal(channel);
    if (!s || s->signal_type() != SR_CHANNEL_LOGIC)
        fail(ErrorCode::ChannelNotFound, "no enabled logic channel has the index " + std::to_string(channel));
    pv::data::LogicSnapshot *logic = core().session->get_view_logic_snapshot();
    const pv::model::EdgeCount c = pv::model::count_edges(logic, channel, start, end);
    EdgeCountRaw r;
    r.valid = c.valid;
    r.rising = c.rising;
    r.falling = c.falling;
    return r;
}
/* The pulse of logic channel `channel` around `sample`, for the waveform's
 * hover readout (PXTOOL Viewport::measure, LogicSignal::measure). Unlike the
 * measure point it keeps no state; invalid while a capture, a save or an
 * export runs, or off the data. */
PulseRaw pulse_at(int32_t channel, uint64_t sample)
{
    PulseRaw r;
    r.valid = false;
    r.period_valid = false;
    r.start = r.mid = r.end = 0;
    r.width = r.period = r.frequency = r.duty = 0;
    pv::SigSession *s = core().session.get();
    if (!s || s->is_working() || (core().store && core().store->is_busy()))
        return r;
    pv::model::Signal *sig = find_signal(channel);
    if (!sig || sig->signal_type() != SR_CHANNEL_LOGIC)
        return r;
    const pv::model::LogicPulse p = pv::model::measure_logic_pulse(s->get_view_logic_snapshot(), channel, sample);
    if (!p.valid)
        return r;
    r.valid = true;
    r.period_valid = p.period_valid;
    r.start = p.start;
    r.mid = p.mid;
    r.end = p.period_valid ? p.end : 0;
    r.width = p.width_seconds();
    r.period = p.period_valid ? p.period_seconds() : 0;
    r.frequency = p.period_valid ? p.frequency_hz() : 0;
    r.duty = p.period_valid ? p.duty_percent() : 0;
    return r;
}
/* The most runs or points one call returns. */
constexpr uint64_t kMaxRuns = 1000000;
/* The runs of logic channel `channel` in [start, end] (design §8): the level
 * at `start`, then each edge after it with the level it starts. At most
 * `max_runs` (1M) come back; `more` and `next_sample` say where the next call
 * continues. The traversal is count_edges': LogicSnapshot::get_nxt_edge, which
 * walks the snapshot's block tree and skips runs of equal samples. */
LogicRunsRaw logic_runs(int32_t channel, uint64_t start, uint64_t end, uint64_t max_runs)
{
    require_idle();
    if (max_runs == 0 || max_runs > kMaxRuns)
        fail(ErrorCode::InvalidRequest, "max_runs is 1 to " + std::to_string(kMaxRuns));
    pv::model::Signal *s = find_signal(channel);
    if (!s || s->signal_type() != SR_CHANNEL_LOGIC)
        fail(ErrorCode::ChannelNotFound, "no enabled logic channel has the index " + std::to_string(channel));
    std::shared_lock<std::shared_mutex> view(core().session->view_data_lock());
    pv::data::LogicSnapshot *logic = core().session->get_view_logic_snapshot();
    const uint64_t n = logic ? logic->get_ring_sample_count() : 0;
    if (!logic || logic->empty() || n == 0 || !logic->has_data(channel))
        fail(ErrorCode::NoData, "there is no captured data on channel " + std::to_string(channel));
    if (start > end || end >= n)
        fail(ErrorCode::InvalidRequest, "the range must lie inside the capture: samples 0 to " + std::to_string(n - 1));
    const pv::model::LogicRuns found = pv::model::logic_runs(logic, channel, start, end, max_runs);
    LogicRunsRaw r;
    r.sample_count = n;
    r.samplerate = logic->samplerate() > 0 ? logic->samplerate() : static_cast<double>(core().session->cur_snap_samplerate());
    r.more = found.more;
    r.next_sample = found.next_sample;
    r.runs.reserve(found.runs.size());
    for (const auto &run : found.runs) {
        LogicRunRaw o;
        o.sample = run.sample;
        o.level = run.level;
        r.runs.push_back(o);
    }
    return r;
}
/* An analog or oscilloscope channel over [start, end] in blocks of `step`
 * samples (the smallest step that makes at most `max_points` blocks): the
 * lowest, highest and mean value of each. Oscilloscope values are mV; an
 * analog channel's are its own unit. With step 1 the points are the samples. */
AnalogBlockRaw analog_block(int32_t channel, uint64_t start, uint64_t end, uint64_t max_points)
{
    require_idle();
    if (max_points == 0 || max_points > kMaxRuns)
        fail(ErrorCode::InvalidRequest, "max_points is 1 to " + std::to_string(kMaxRuns));
    pv::model::Signal *s = find_signal(channel);
    const int type = s ? s->signal_type() : -1;
    if (type != SR_CHANNEL_DSO && type != SR_CHANNEL_ANALOG)
        fail(ErrorCode::ChannelNotFound, "no enabled analog or oscilloscope channel has the index " + std::to_string(channel));
    pv::SigSession *session = core().session.get();
    std::shared_lock<std::shared_mutex> view(session->view_data_lock());
    uint64_t n = 0;
    std::function<double(uint64_t)> value;
    AnalogBlockRaw r;
    r.kind = 0;
    if (type == SR_CHANNEL_DSO) {
        auto *dso = as_dso(s);
        auto *snap = static_cast<pv::data::DsoSnapshot *>(session->get_snapshot(SR_CHANNEL_DSO));
        if (!dso || !snap || snap->empty() || !snap->has_data(channel) || snap->get_sample_count() == 0)
            fail(ErrorCode::NoData, "there is no captured data on channel " + std::to_string(channel));
        n = snap->get_sample_count();
        const uint8_t *data = snap->get_samples(0, static_cast<int64_t>(n - 1), static_cast<uint16_t>(channel));
        const int hw_offset = dso->get_hw_offset();
        value = [dso, data, hw_offset](uint64_t i) { return dso->code_to_mv(data[i], hw_offset); };
        r.kind = 1;
        r.samplerate = snap->samplerate();
    } else {
        auto *snap = static_cast<pv::data::AnalogSnapshot *>(session->get_snapshot(SR_CHANNEL_ANALOG));
        if (!snap || snap->empty() || !snap->has_data(channel) || snap->get_sample_count() == 0)
            fail(ErrorCode::NoData, "there is no captured data on channel " + std::to_string(channel));
        n = snap->get_sample_count();
        const int order = snap->get_ch_order(channel);
        if (order < 0)
            fail(ErrorCode::NoData, "there is no captured data on channel " + std::to_string(channel));
        value = [snap, order](uint64_t i) { return snap->sample_as_double(order, i); };
        r.kind = 2;
        r.samplerate = snap->samplerate();
    }
    if (r.samplerate <= 0)
        r.samplerate = static_cast<double>(session->cur_snap_samplerate());
    if (start > end || end >= n)
        fail(ErrorCode::InvalidRequest, "the range must lie inside the capture: samples 0 to " + std::to_string(n - 1));
    const uint64_t length = end - start + 1;
    r.sample_count = n;
    r.step = (length + max_points - 1) / max_points;
    const uint64_t points = (length + r.step - 1) / r.step;
    r.min.reserve(points);
    r.max.reserve(points);
    r.avg.reserve(points);
    for (uint64_t p = 0; p < points; p++) {
        const uint64_t a = start + p * r.step;
        const uint64_t b = std::min(end, a + r.step - 1);
        double lo = INFINITY, hi = -INFINITY, sum = 0;
        for (uint64_t i = a; i <= b; i++) {
            const double v = value(i);
            lo = std::min(lo, v);
            hi = std::max(hi, v);
            sum += v;
        }
        r.min.push_back(lo);
        r.max.push_back(hi);
        r.avg.push_back(sum / static_cast<double>(b - a + 1));
    }
    return r;
}
// ===========================================================================
// Log
// ===========================================================================

/* The level the core logs at (xlog: 0 none, 1 error, 2 warning, 3 info, 4 debug,
 * 5 detail). The log file and its settings are Rust's (src/log). */
void set_log_level(int32_t level)
{
    if (level < 0 || level > 5)
        fail(ErrorCode::InvalidRequest, "the log level is 0 to 5 (none, error, warning, info, debug, detail), not " + std::to_string(level));
    dsv_log_level(level);
}

// ===========================================================================
// Display options
// ===========================================================================

/* The three PXTOOL display options the core acts on (the Display options
 * dialog, applicationpardlg.cpp): follow the newest logic data while it
 * streams, centre the view on the trigger when it arrives, and keep the
 * data of an aborted repeat capture. */
DisplayOptionsRaw display_options()
{
    const AppOptions &o = AppConfig::Instance().appOptions;
    DisplayOptionsRaw r;
    r.auto_scroll = o.autoScrollLatestData;
    r.trig_pos_middle = o.trigPosDisplayInMid;
    r.used_abort_data = o.swapBackBufferAlways;
    return r;
}

void set_display_options(bool auto_scroll, bool trig_pos_middle, bool used_abort_data)
{
    AppOptions &o = AppConfig::Instance().appOptions;
    o.autoScrollLatestData = auto_scroll;
    o.trigPosDisplayInMid = trig_pos_middle;
    o.swapBackBufferAlways = used_abort_data;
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
        if (const srd_decoder *desc = srd_decoder_get_by_id(d.id.c_str())) {
            for (const GSList *l = desc->inputs; l; l = l->next)
                r.inputs.push_back(rust::String(static_cast<const char *>(l->data)));
            for (const GSList *l = desc->outputs; l; l = l->next)
                r.outputs.push_back(rust::String(static_cast<const char *>(l->data)));
        }
        auto opts = core().service->get_decoder_options(d.id);
        r.options_json = rust::String(opts.ok() ? opts.value().dump() : std::string("{}"));
        out.push_back(std::move(r));
    }
    return out;
}

namespace {

/* DecoderDataFormat's values (dsvdef.h) by number. */
const char *const kFormatNames[5] = {"hex", "dec", "oct", "bin", "ascii"};

/* An option's value from its text, typed as the decoder declares it (as
 * SessionService does for a decoder's own options). */
GVariant *option_variant(const srd_decoder_option *opt, const std::string &text)
{
    if (opt->values) {
        bool known = false;
        for (const GSList *v = opt->values; v; v = v->next) {
            auto *value = static_cast<GVariant *>(v->data);
            if (!value)
                continue;
            gchar *printed = g_variant_print(value, false);
            std::string shown = printed ? printed : "";
            g_free(printed);
            if (shown.size() >= 2 && shown.front() == '\'' && shown.back() == '\'')
                shown = shown.substr(1, shown.size() - 2);
            if (shown == text) {
                known = true;
                break;
            }
        }
        if (!known)
            fail(ErrorCode::InvalidRequest, "`" + text + "` is not a value of option " + opt->id);
    }
    try {
        if (opt->def && g_variant_is_of_type(opt->def, G_VARIANT_TYPE("d")))
            return g_variant_new_double(std::stod(text));
        if (opt->def && g_variant_is_of_type(opt->def, G_VARIANT_TYPE("x")))
            return g_variant_new_int64(std::stoll(text));
        if (opt->def && g_variant_is_of_type(opt->def, G_VARIANT_TYPE("b")))
            return g_variant_new_boolean(text == "True" || text == "1");
    } catch (const std::exception &) {
        fail(ErrorCode::InvalidRequest, "`" + text + "` does not fit option " + opt->id);
    }
    return g_variant_new_string(text.c_str());
}

/* Whether the annotation format changes any text: numeric annotations
 * whose text has a `{$}` for the number (or is only the number). Most C
 * decoders print the number into the text, so the format does not reach it.
 * The table is read once the decoder is done with it. */
bool annotation_format_matters(pv::data::DecoderStack *stack, DecoderStatus *status)
{
    if (!status || !status->m_bNumeric || stack->IsRunning())
        return false;
    for (int i = 0; i < status->m_resTable.GetCount(); i++) {
        const AnnotationSourceItem *item = status->m_resTable.GetItem(i);
        if (!item || !item->is_numeric)
            continue;
        if (item->src_lines.empty())
            return true;
        for (const std::string &line : item->src_lines) {
            if (pv::util::contains(line, "{$}") || pv::util::contains(line, "%s"))
                return true;
        }
    }
    return false;
}

/* Commits a changed stack and decodes the capture again over the same range
 * (what update_decoder does after a change). */
void redecode(pv::model::DecodeTrace *trace, int index)
{
    bool missing = false;
    trace->decoder()->set_options_changed(true);
    trace->apply_options(&missing);
    pv::SigSession *s = core().session.get();
    if (s->have_view_data() && !missing) {
        trace->frame_ended();
        trace->decoder()->set_capture_end_flag(true);
        s->rst_decoder(index);
    }
}

pv::model::DecodeTrace *require_decoder(const std::string &instance_id, int *index = nullptr)
{
    pv::model::DecodeTrace *trace = nullptr;
    const int i = find_decoder(instance_id, &trace);
    if (i < 0)
        fail(ErrorCode::DecoderNotFound, "no decoder has the id " + instance_id);
    if (index)
        *index = i;
    return trace;
}

/* Option `key` of a stacked layer's decoder `dec`, typed from `text`. */
GVariant *stacked_option(const srd_decoder *dec, const std::string &key, const std::string &text)
{
    const srd_decoder_option *found = nullptr;
    for (const GSList *o = dec->options; o && !found; o = o->next) {
        const auto *opt = static_cast<const srd_decoder_option *>(o->data);
        if (opt && opt->id && key == opt->id)
            found = opt;
    }
    if (!found)
        fail(ErrorCode::InvalidRequest, std::string(dec->id ? dec->id : "the decoder") + " has no option " + key);
    return option_variant(found, text);
}

/* A decoder's row on the waveform: PXTOOL's gshow rows of one stack layer
 * (DecodeTrace::paint_mid). */
struct LaneRef {
    pv::data::decode::Row row;
    int layer;
    bool shown;
};

/* Every layer's rows in stack order, each layer's in the core's row order. */
std::vector<LaneRef> decoder_lanes(pv::data::DecoderStack *stack)
{
    std::vector<LaneRef> lanes;
    const auto gshow = stack->get_rows_gshow();
    int layer = 0;
    for (auto *dec : stack->stack()) {
        for (const auto &kv : gshow) {
            if (kv.first.decoder() == dec->decoder())
                lanes.push_back(LaneRef{kv.first, layer, kv.second});
        }
        layer++;
    }
    return lanes;
}

/* Stacks decoder `id` on the decoder `parent`; the parent's instance id. */
std::string add_stacked_decoder(const std::string &id, const std::map<std::string, std::string> &options,
                                const std::string &parent)
{
    int index = -1;
    pv::model::DecodeTrace *trace = require_decoder(parent, &index);
    srd_decoder *dec = srd_decoder_get_by_id(id.c_str());
    if (!dec)
        fail(ErrorCode::DecoderNotFound, "no decoder has the id " + id);
    auto &stack = trace->decoder()->stack();
    const srd_decoder *top = stack.back()->decoder();
    bool accepts = false;
    for (const GSList *i = dec->inputs; i && !accepts; i = i->next)
        for (const GSList *o = top->outputs; o && !accepts; o = o->next)
            accepts = std::strcmp(static_cast<const char *>(i->data), static_cast<const char *>(o->data)) == 0;
    if (!accepts)
        fail(ErrorCode::InvalidRequest, std::string(dec->name ? dec->name : id) + " does not read the output of " +
                                            (top->name ? top->name : "the decoder"));
    auto *sub = new pv::data::decode::Decoder(dec);
    try {
        for (auto &kv : options)
            sub->set_option(kv.first.c_str(), stacked_option(dec, kv.first, kv.second));
    } catch (...) {
        delete sub;
        throw;
    }
    trace->decoder()->stop_decode_work();
    sub->set_decode_region(trace->decode_start(), trace->decode_end());
    trace->decoder()->add_sub_decoder(sub);
    redecode(trace, index);
    return parent;
}

} // namespace

rust::String add_decoder(rust::Str id, rust::Vec<KeyValue> options,
                         rust::Vec<ChannelBinding> channels, rust::Str label,
                         rust::Str stack_on)
{
    if (core().session->is_working())
        fail(ErrorCode::CaptureInProgress, "a capture is running");
    std::map<std::string, std::string> opts;
    if (!stack_on.empty()) {
        for (auto &kv : options)
            opts[std::string(kv.key)] = std::string(kv.value);
        return rust::String(add_stacked_decoder(std::string(id), opts, std::string(stack_on)));
    }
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

void update_decoder(rust::Str instance_id, rust::Vec<KeyValue> options,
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
    const std::string instance(instance_id);
    check(core().service->update_decoder(instance, opts, map, std::string(label)));
    pv::model::DecodeTrace *trace = nullptr;
    const int index = find_decoder(instance, &trace);
    if (index < 0)
        return;
    // Commit first: the state reports the new settings, and the required
    // channels are checked against them.
    bool missing = false;
    trace->apply_options(&missing);
    pv::SigSession *s = core().session.get();
    if (s->have_view_data() && !missing) {
        // Drop the old decode and start again over the whole capture
        // (PXTOOL's ProtocolDock::OnProtocolSetting). Without data, the next
        // capture decodes.
        trace->frame_ended();
        trace->decoder()->set_capture_end_flag(true);
        s->rst_decoder(index);
    }
}
void remove_decoder(rust::Str instance_id)
{
    check(core().service->remove_decoder(std::string(instance_id)));
}

void remove_stacked_decoder(rust::Str instance_id, uint32_t index)
{
    if (core().session->is_working())
        fail(ErrorCode::CaptureInProgress, "a capture is running");
    int slot = -1;
    pv::model::DecodeTrace *trace = require_decoder(std::string(instance_id), &slot);
    pv::data::DecoderStack *stack = trace->decoder();
    // The layers above a removed one read its output, so they go with it.
    if (static_cast<size_t>(index) + 1 >= stack->stack().size())
        fail(ErrorCode::InvalidRequest, "the decoder has no stacked layer " + std::to_string(index));
    stack->stop_decode_work();
    std::vector<pv::data::decode::Decoder *> doomed;
    size_t at = 0;
    for (auto *d : stack->stack()) {
        if (at++ > index)
            doomed.push_back(d);
    }
    for (auto it = doomed.rbegin(); it != doomed.rend(); ++it)
        stack->remove_sub_decoder(*it);
    redecode(trace, slot);
}

void update_stacked_decoder(rust::Str instance_id, uint32_t index, rust::Vec<KeyValue> options)
{
    if (core().session->is_working())
        fail(ErrorCode::CaptureInProgress, "a capture is running");
    int slot = -1;
    pv::model::DecodeTrace *trace = require_decoder(std::string(instance_id), &slot);
    pv::data::DecoderStack *stack = trace->decoder();
    if (static_cast<size_t>(index) + 1 >= stack->stack().size())
        fail(ErrorCode::InvalidRequest, "the decoder has no stacked layer " + std::to_string(index));
    pv::data::decode::Decoder *layer = *std::next(stack->stack().begin(), static_cast<long>(index) + 1);
    // Every value is checked before any is set.
    std::vector<std::pair<std::string, GVariant *>> values;
    try {
        for (auto &kv : options) {
            const std::string key(kv.key);
            values.emplace_back(key, stacked_option(layer->decoder(), key, std::string(kv.value)));
        }
    } catch (...) {
        for (auto &v : values)
            g_variant_unref(v.second);
        throw;
    }
    stack->stop_decode_work();
    for (auto &v : values)
        layer->set_option(v.first.c_str(), v.second);
    redecode(trace, slot);
}

void set_decoder_lane_shown(rust::Str instance_id, int32_t lane, bool shown)
{
    pv::data::DecoderStack *stack = require_decoder(std::string(instance_id))->decoder();
    const std::vector<LaneRef> lanes = decoder_lanes(stack);
    if (lane < 0 || static_cast<size_t>(lane) >= lanes.size())
        fail(ErrorCode::InvalidRequest, "the decoder has no lane " + std::to_string(lane));
    stack->set_rows_gshow(lanes[static_cast<size_t>(lane)].row, shown);
    push(EventKind::DataUpdated);
}

void set_decoder_layer_shown(rust::Str instance_id, uint32_t layer, bool shown)
{
    pv::data::DecoderStack *stack = require_decoder(std::string(instance_id))->decoder();
    if (static_cast<size_t>(layer) >= stack->stack().size())
        fail(ErrorCode::InvalidRequest, "the decoder has no layer " + std::to_string(layer));
    (*std::next(stack->stack().begin(), static_cast<long>(layer)))->show(shown);
    push(EventKind::DataUpdated);
}

void set_decode_range(rust::Str instance_id, bool has_range, uint64_t start, uint64_t end)
{
    pv::SigSession *s = core().session.get();
    if (s->is_working())
        fail(ErrorCode::CaptureInProgress, "a capture is running");
    int slot = -1;
    pv::model::DecodeTrace *trace = require_decoder(std::string(instance_id), &slot);
    const uint64_t data = s->have_view_data() ? static_cast<uint64_t>(s->get_ring_sample_count()) : 0;
    if (data == 0)
        fail(ErrorCode::InvalidState, "there is no capture to decode");
    const uint64_t last = data - 1;
    if (has_range) {
        if (start > end)
            fail(ErrorCode::InvalidRequest, "the range starts after it ends");
        if (end > last)
            fail(ErrorCode::InvalidRequest, "the range ends after the data (last sample " + std::to_string(last) + ")");
        if (end == 0)
            fail(ErrorCode::InvalidRequest, "the range must end after the first sample");
    } else {
        // The whole capture, as DecodeTrace::frame_ended sets it.
        start = 0;
        end = s->cur_samplelimits() > 0 ? s->cur_samplelimits() - 1 : last;
    }
    trace->decoder()->stop_decode_work();
    for (auto *dec : trace->decoder()->stack())
        dec->set_decode_region(start, end);
    // A cursor 2 of 0 means the whole capture to DecodeTrace::frame_ended.
    trace->set_cursor_range(has_range ? start : 0, has_range ? end : 0);
    redecode(trace, slot);
}

void set_annotation_format(rust::Str instance_id, rust::Str format)
{
    pv::model::DecodeTrace *trace = require_decoder(std::string(instance_id));
    const std::string name(format);
    int code = -1;
    for (int i = 0; i < 5; i++) {
        if (name == kFormatNames[i])
            code = i;
    }
    if (code < 0)
        fail(ErrorCode::InvalidRequest, "the format is hex, dec, oct, bin or ascii");
    auto *status = static_cast<DecoderStatus *>(trace->decoder()->get_key_handel());
    if (!status)
        fail(ErrorCode::InternalError, "the decoder has no status");
    status->m_format = code;
    push(EventKind::DataUpdated);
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
        r.name = rust::String(trace->get_name());
        r.running = stack->IsRunning();
        r.progress = stack->get_progress();
        r.error = rust::String(stack->error_message());
        // PXTOOL's ProtocolDock shows tr("Out of Memory"); the app words it.
        r.out_of_memory = stack->out_of_memory();
        r.missing_channels = !stack->check_required_probes();
        if (!stack->stack().empty()) {
            pv::data::decode::Decoder *dec = stack->stack().front();
            const srd_decoder *desc = dec->decoder();
            for (const GSList *l : {desc->channels, desc->opt_channels}) {
                for (const GSList *c = l; c; c = c->next) {
                    const auto *ch = static_cast<const srd_channel *>(c->data);
                    const int index = ch ? dec->binded_probe_index(ch) : -1;
                    if (index >= 0)
                        r.channels.push_back(ChannelBinding{rust::String(ch->id ? ch->id : ""), index});
                }
            }
            r.options_json = rust::String(decoder_options_json(dec));
            bool first = true;
            for (auto *layer : stack->stack()) {
                if (first) {
                    first = false;
                    continue;
                }
                StackedRaw st;
                st.decoder_id = rust::String(layer->decoder()->id ? layer->decoder()->id : "");
                st.name = rust::String(layer->decoder()->name ? layer->decoder()->name : "");
                st.options_json = rust::String(decoder_options_json(layer));
                st.shown = layer->shown();
                r.stack.push_back(std::move(st));
            }
        }
        pv::SigSession *session = core().session.get();
        const uint64_t held = session->have_view_data() ? static_cast<uint64_t>(session->get_ring_sample_count()) : 0;
        const uint64_t samples = std::min<uint64_t>(session->cur_samplelimits(), held);
        const uint64_t last = samples > 0 ? samples - 1 : 0;
        const uint64_t from = trace->decode_start();
        const uint64_t to = trace->decode_end();
        r.has_range = session->have_view_data() && (from > 0 || (to > 0 && to < last));
        r.range_start = r.has_range ? from : 0;
        r.range_end = r.has_range ? to : 0;
        auto *status = static_cast<DecoderStatus *>(stack->get_key_handel());
        const int format = status ? status->m_format : 0;
        r.format = rust::String(kFormatNames[format >= 0 && format < 5 ? format : 0]);
        r.numeric = annotation_format_matters(stack, status);
        const int rows = stack->list_rows_size();
        for (int i = 0; i < rows; i++) {
            RowRaw row;
            row.index = i;
            std::string title;
            stack->list_row_title(i, title);
            row.title = rust::String(title);
            row.count = stack->list_annotation_size(static_cast<uint16_t>(i));
            r.rows.push_back(std::move(row));
        }
        r.shown = !stack->stack().empty() && stack->stack().front()->shown();
        const std::vector<LaneRef> lanes = decoder_lanes(stack);
        for (size_t i = 0; i < lanes.size(); i++) {
            LaneRaw lane;
            lane.index = static_cast<int32_t>(i);
            lane.layer = lanes[i].layer;
            lane.title = rust::String(lanes[i].row.title());
            lane.shown = lanes[i].shown;
            lane.count = stack->row_annotation_size(lanes[i].row);
            r.lanes.push_back(std::move(lane));
        }
        out.push_back(std::move(r));
    }
    return out;
}

namespace {

AnnotationRaw annotation_raw(const pv::data::decode::Annotation &ann, int row)
{
    AnnotationRaw a;
    a.row = row;
    a.start = ann.start_sample();
    a.end = ann.end_sample();
    a.ann_class = ann.type();
    for (auto &text : ann.annotations())
        a.texts.push_back(rust::String(text));
    return a;
}

/* A decoder's annotations of every row by start sample (ties by row, then
 * by place in the row). Rows are in the order the decoder emitted them, which
 * is not the order of their starts, so the order is made once and kept while
 * the annotations are the same (the fingerprint). Core thread only. */
struct TimeEntry {
    uint64_t start, end, index;
    uint16_t row;
};

struct TimeIndex {
    std::string instance;
    std::vector<uint64_t> print;
    std::vector<TimeEntry> entries;
};

TimeIndex g_time_index;

std::vector<uint64_t> time_print(pv::data::DecoderStack *stack)
{
    std::vector<uint64_t> print;
    pv::data::decode::Annotation ann;
    for (int r = 0; r < stack->list_rows_size(); r++) {
        const uint64_t n = stack->list_annotation_size(static_cast<uint16_t>(r));
        print.push_back(n);
        for (uint64_t at : {uint64_t(0), n ? n - 1 : 0}) {
            const bool ok = n && stack->list_annotation(&ann, static_cast<uint16_t>(r), at);
            print.push_back(ok ? ann.start_sample() : 0);
            print.push_back(ok ? ann.end_sample() : 0);
        }
    }
    return print;
}

const std::vector<TimeEntry> &time_index(const std::string &instance, pv::data::DecoderStack *stack)
{
    std::vector<uint64_t> print = time_print(stack);
    if (g_time_index.instance == instance && g_time_index.print == print && !stack->IsRunning())
        return g_time_index.entries;
    g_time_index.instance = instance;
    g_time_index.print = print;
    g_time_index.entries.clear();
    pv::data::decode::Annotation ann;
    for (int r = 0; r < stack->list_rows_size(); r++) {
        const uint64_t n = stack->list_annotation_size(static_cast<uint16_t>(r));
        for (uint64_t i = 0; i < n; i++) {
            if (stack->list_annotation(&ann, static_cast<uint16_t>(r), i))
                g_time_index.entries.push_back({ann.start_sample(), ann.end_sample(), i, static_cast<uint16_t>(r)});
        }
    }
    std::sort(g_time_index.entries.begin(), g_time_index.entries.end(), [](const TimeEntry &a, const TimeEntry &b) {
        if (a.start != b.start)
            return a.start < b.start;
        if (a.row != b.row)
            return a.row < b.row;
        return a.index < b.index;
    });
    if (stack->IsRunning())
        g_time_index.instance.clear();
    return g_time_index.entries;
}
} // namespace

static AnnotationPageRaw annotations_by_row(rust::Str instance_id, int32_t row,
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
                    a.texts.push_back(rust::String(text));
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

AnnotationPageRaw annotations(rust::Str instance_id, int32_t row,
                              uint64_t start, uint64_t end,
                              uint64_t offset, uint32_t limit, bool time_order)
{
    if (!time_order)
        return annotations_by_row(instance_id, row, start, end, offset, limit);
    const std::string id(instance_id);
    pv::data::DecoderStack *stack = require_decoder(id)->decoder();
    if (row >= stack->list_rows_size())
        fail(ErrorCode::InvalidRequest, "the decoder has no row " + std::to_string(row));
    AnnotationPageRaw page;
    page.total = 0;
    pv::data::decode::Annotation ann;
    for (const TimeEntry &e : time_index(id, stack)) {
        if ((row >= 0 && e.row != row) || e.start > end || e.end < start)
            continue;
        if (page.total >= offset && page.items.size() < limit &&
            stack->list_annotation(&ann, e.row, e.index))
            page.items.push_back(annotation_raw(ann, e.row));
        page.total++;
    }
    return page;
}

AnnotationSearchRaw search_annotations(rust::Str instance_id, rust::Str keyword,
                                       int32_t row, bool case_sensitive, uint32_t limit)
{
    const std::string id(instance_id);
    pv::data::DecoderStack *stack = require_decoder(id)->decoder();
    if (keyword.empty())
        fail(ErrorCode::InvalidRequest, "the keyword is empty");
    if (row >= stack->list_rows_size())
        fail(ErrorCode::InvalidRequest, "the decoder has no row " + std::to_string(row));
    const std::string needle = std::string(keyword.data(), keyword.size());
    AnnotationSearchRaw result;
    result.count = 0;
    result.truncated = false;
    pv::data::decode::Annotation ann;
    const std::vector<TimeEntry> &entries = time_index(id, stack);
    for (size_t at = 0; at < entries.size(); at++) {
        const TimeEntry &e = entries[at];
        if (row >= 0 && e.row != row)
            continue;
        if (!stack->list_annotation(&ann, e.row, e.index))
            continue;
        bool hit = false;
        for (auto &text : ann.annotations()) {
            if (case_sensitive ? pv::util::contains(text, needle) : pv::util::icontains(text, needle)) {
                hit = true;
                break;
            }
        }
        if (!hit)
            continue;
        if (result.items.size() >= limit) {
            result.truncated = true;
            break;
        }
        result.items.push_back(annotation_raw(ann, e.row));
        // The list of one row is in row order, the list of every row by time.
        result.positions.push_back(row >= 0 ? e.index : at);
    }
    result.count = result.items.size();
    return result;
}
rust::Vec<DecoderLoadRaw> load_decoders(rust::Str json)
{
    if (core().session->is_working())
        fail(ErrorCode::CaptureInProgress, "a capture is running");
        pv::util::Json doc;
    if (!pv::util::parse(std::string(json.data(), json.size()), doc) || !doc.is_array())
        fail(ErrorCode::InvalidRequest, "the decoder list is not a JSON array");
    if (core().session->get_device()->get_work_mode() != LOGIC)
        fail(ErrorCode::InvalidState, "decoders run in logic mode only");
        return load_decoder_array(doc);
}

// ===========================================================================
// Device options (SR_CONF_DEVICE_OPTIONS as plain typed data)
// ===========================================================================
namespace {

enum class OptKind { Bool, EnumVariant, EnumList, Double, Int };

/// The keys PXTOOL's DeviceOptions binds (prop/binding/deviceoptions.cpp),
/// each with a stable id for the app. The sampling bar, the oscilloscope
/// and the trigger panel own SAMPLERATE, TIMEBASE, PROBE_* and
/// TRIGGER_SOURCE; PATTERN_MODE has the Device panel's pattern Select.
struct OptSpec {
    int key;
    const char *id;
    OptKind kind;
    double min, max, step;
    int decimals;
    const char *unit;
};

const OptSpec kOptSpecs[] = {
    {SR_CONF_CAPTURE_RATIO, "capture_ratio", OptKind::Int, 0, 100, 1, 0, "%"},
    {SR_CONF_BUFFERSIZE, "buffer_size", OptKind::EnumVariant, 0, 0, 0, 0, ""},
    {SR_CONF_MAX_HEIGHT, "max_height", OptKind::EnumVariant, 0, 0, 0, 0, ""},
    {SR_CONF_MAX_HEIGHT_VALUE, "max_height_value", OptKind::EnumVariant, 0, 0, 0, 0, ""},
    {SR_CONF_ZERO, "zero", OptKind::EnumVariant, 0, 0, 0, 0, ""},
    {SR_CONF_STREAM, "stream", OptKind::EnumVariant, 0, 0, 0, 0, ""},
    {SR_CONF_TEST, "test", OptKind::EnumVariant, 0, 0, 0, 0, ""},
    {SR_CONF_STATUS, "status", OptKind::EnumVariant, 0, 0, 0, 0, ""},
    {SR_CONF_OPERATION_MODE, "operation_mode", OptKind::EnumList, 0, 0, 0, 0, ""},
    {SR_CONF_BUFFER_OPTIONS, "buffer_options", OptKind::EnumList, 0, 0, 0, 0, ""},
    {SR_CONF_THRESHOLD, "threshold", OptKind::EnumList, 0, 0, 0, 0, ""},
    {SR_CONF_FILTER, "filter", OptKind::EnumList, 0, 0, 0, 0, ""},
    {SR_CONF_EX_TRIGGER_MATCH, "ex_trigger_match", OptKind::EnumList, 0, 0, 0, 0, ""},
    {SR_CONF_BANDWIDTH_LIMIT, "bandwidth_limit", OptKind::EnumList, 0, 0, 0, 0, ""},
    {SR_CONF_VTH, "vth", OptKind::Double, 0, 5, 0.1, 1, "V"},
    {SR_CONF_PWM0_FREQ, "pwm0_freq", OptKind::Double, 0, 1000000, 1, 1, "Hz"},
    {SR_CONF_PWM1_FREQ, "pwm1_freq", OptKind::Double, 0, 1000000, 1, 1, "Hz"},
    {SR_CONF_PWM0_DUTY, "pwm0_duty", OptKind::Double, 0, 100, 1, 1, "%"},
    {SR_CONF_PWM1_DUTY, "pwm1_duty", OptKind::Double, 0, 100, 1, 1, "%"},
    {SR_CONF_STREAM_BUFF, "stream_buff", OptKind::Double, 1, 128, 1, 0, "GB"},
    {SR_CONF_RLE, "rle", OptKind::Bool, 0, 0, 0, 0, ""},
    {SR_CONF_RLE_SUPPORT, "rle_support", OptKind::Bool, 0, 0, 0, 0, ""},
    {SR_CONF_CLOCK_TYPE, "clock_type", OptKind::Bool, 0, 0, 0, 0, ""},
    {SR_CONF_CLOCK_EDGE, "clock_edge", OptKind::Bool, 0, 0, 0, 0, ""},
    {SR_CONF_TRIGGER_OUT, "trigger_out", OptKind::Bool, 0, 0, 0, 0, ""},
    {SR_CONF_INSTANT, "instant", OptKind::Bool, 0, 0, 0, 0, ""},
    {SR_CONF_PWM0_EN, "pwm0_en", OptKind::Bool, 0, 0, 0, 0, ""},
    {SR_CONF_PWM1_EN, "pwm1_en", OptKind::Bool, 0, 0, 0, 0, ""},
};

const OptSpec *option_spec_for_key(int key)
{
    for (const auto &s : kOptSpecs)
        if (s.key == key)
            return &s;
    return nullptr;
}

/// A list entry or a current value as the text the app uses for its id:
/// strings as they are, whole numbers in decimal, anything else as
/// GVariant prints it.
std::string variant_id(GVariant *v)
{
    if (g_variant_is_of_type(v, G_VARIANT_TYPE_STRING))
        return g_variant_get_string(v, nullptr);
    if (g_variant_is_of_type(v, G_VARIANT_TYPE_BOOLEAN))
        return g_variant_get_boolean(v) ? "1" : "0";
    if (g_variant_is_of_type(v, G_VARIANT_TYPE_BYTE))
        return std::to_string(g_variant_get_byte(v));
    if (g_variant_is_of_type(v, G_VARIANT_TYPE_INT16))
        return std::to_string(g_variant_get_int16(v));
    if (g_variant_is_of_type(v, G_VARIANT_TYPE_UINT16))
        return std::to_string(g_variant_get_uint16(v));
    if (g_variant_is_of_type(v, G_VARIANT_TYPE_INT32))
        return std::to_string(g_variant_get_int32(v));
    if (g_variant_is_of_type(v, G_VARIANT_TYPE_UINT32))
        return std::to_string(g_variant_get_uint32(v));
    if (g_variant_is_of_type(v, G_VARIANT_TYPE_INT64))
        return std::to_string(g_variant_get_int64(v));
    if (g_variant_is_of_type(v, G_VARIANT_TYPE_UINT64))
        return std::to_string(g_variant_get_uint64(v));
    gchar *text = g_variant_print(v, FALSE);
    std::string s(text);
    g_free(text);
    return s;
}

/// A whole-number variant's value, false for other types.
bool variant_int(GVariant *v, int64_t &out)
{
    if (g_variant_is_of_type(v, G_VARIANT_TYPE_BYTE)) out = g_variant_get_byte(v);
    else if (g_variant_is_of_type(v, G_VARIANT_TYPE_INT16)) out = g_variant_get_int16(v);
    else if (g_variant_is_of_type(v, G_VARIANT_TYPE_UINT16)) out = g_variant_get_uint16(v);
    else if (g_variant_is_of_type(v, G_VARIANT_TYPE_INT32)) out = g_variant_get_int32(v);
    else if (g_variant_is_of_type(v, G_VARIANT_TYPE_UINT32)) out = g_variant_get_uint32(v);
    else if (g_variant_is_of_type(v, G_VARIANT_TYPE_INT64)) out = g_variant_get_int64(v);
    else if (g_variant_is_of_type(v, G_VARIANT_TYPE_UINT64)) out = static_cast<int64_t>(g_variant_get_uint64(v));
    else return false;
    return true;
}

/// The choices of an enum option: ids and labels, and for GVariant lists
/// the item itself (new reference, caller unrefs) so a set can pass it
/// back unchanged.
struct OptChoice {
    std::string id, label;
    GVariant *item = nullptr;
};

std::vector<OptChoice> option_choices(DeviceAgent *dev, const OptSpec &spec)
{
    std::vector<OptChoice> out;
    GVariant *list = dev->get_config_list(nullptr, spec.key);
    if (!list)
        return out;
    if (spec.kind == OptKind::EnumList) {
        // A pointer to an sr_list_item array that ends with id < 0.
        if (g_variant_is_of_type(list, G_VARIANT_TYPE_UINT64)) {
            auto *item = reinterpret_cast<const sr_list_item *>(g_variant_get_uint64(list));
            for (; item && item->id >= 0; ++item) {
                OptChoice c;
                c.id = std::to_string(item->id);
                c.label = item->name ? item->name : c.id;
                c.item = g_variant_ref_sink(g_variant_new_int16(static_cast<gint16>(item->id)));
                out.push_back(std::move(c));
            }
        }
    } else if (g_variant_is_container(list)) {
        GVariantIter iter;
        g_variant_iter_init(&iter, list);
        while (GVariant *v = g_variant_iter_next_value(&iter)) {
            OptChoice c;
            c.id = variant_id(v);
            c.label = c.id;
            c.item = v;
            out.push_back(std::move(c));
        }
    }
    g_variant_unref(list);
    return out;
}

void free_choices(std::vector<OptChoice> &choices)
{
    for (auto &c : choices)
        if (c.item)
            g_variant_unref(c.item);
    choices.clear();
}

/// Whether the device lists `key` in SR_CONF_DEVICE_OPTIONS.
bool device_lists_option(DeviceAgent *dev, int key)
{
    GVariant *opts = dev->get_config_list(nullptr, SR_CONF_DEVICE_OPTIONS);
    if (!opts)
        return false;
    gsize n = 0;
    const int32_t *keys = static_cast<const int32_t *>(g_variant_get_fixed_array(opts, &n, sizeof(int32_t)));
    bool found = false;
    for (gsize i = 0; i < n && !found; ++i)
        found = keys[i] == key;
    g_variant_unref(opts);
    return found;
}

} // namespace

rust::Vec<DeviceOptionRaw> list_device_options()
{
    rust::Vec<DeviceOptionRaw> out;
    DeviceAgent *dev = core().session->get_device();
    if (!dev->have_instance())
        return out;
    GVariant *opts = dev->get_config_list(nullptr, SR_CONF_DEVICE_OPTIONS);
    if (!opts)
        return out;
    gsize n = 0;
    const int32_t *keys = static_cast<const int32_t *>(g_variant_get_fixed_array(opts, &n, sizeof(int32_t)));
    std::vector<int32_t> list(keys, keys + n);
    g_variant_unref(opts);

    for (int32_t key : list) {
        const OptSpec *spec = option_spec_for_key(key);
        const sr_config_info *info = dev->get_config_info(key);
        if (!spec || !info)
            continue;
        // The bandwidth list only applies while the bandwidth limit is on.
        if (key == SR_CONF_BANDWIDTH_LIMIT) {
            bool on = false;
            dev->get_config_bool(SR_CONF_BANDWIDTH, on);
            if (!on)
                continue;
        }
        GVariant *cur = dev->get_config(key);
        if (!cur)
            continue;

        DeviceOptionRaw o;
        o.id = rust::String(spec->id);
        o.key = key;
        o.label = rust::String(info->name ? info->name : spec->id);
        o.bool_value = false;
        o.number_value = 0;
        o.has_range = false;
        o.min = o.max = o.step = 0;
        o.decimals = 0;
        o.unit = rust::String(spec->unit);
        o.locked = dev->is_file();
        bool keep = true;
        switch (spec->kind) {
        case OptKind::Bool:
            o.kind = 0;
            o.bool_value = g_variant_is_of_type(cur, G_VARIANT_TYPE_BOOLEAN) && g_variant_get_boolean(cur);
            break;
        case OptKind::EnumVariant:
        case OptKind::EnumList: {
            o.kind = 1;
            auto choices = option_choices(dev, *spec);
            for (auto &c : choices) {
                o.choice_ids.push_back(rust::String(c.id));
                o.choice_labels.push_back(rust::String(c.label));
            }
            free_choices(choices);
            o.choice_value = rust::String(variant_id(cur));
            keep = !o.choice_ids.empty();
            break;
        }
        case OptKind::Double:
        case OptKind::Int: {
            o.kind = 2;
            int64_t whole = 0;
            if (g_variant_is_of_type(cur, G_VARIANT_TYPE_DOUBLE))
                o.number_value = g_variant_get_double(cur);
            else if (variant_int(cur, whole))
                o.number_value = static_cast<double>(whole);
            else
                keep = false;
            o.has_range = true;
            o.min = spec->min;
            o.max = spec->max;
            o.step = spec->step;
            o.decimals = spec->decimals;
            break;
        }
        }
        g_variant_unref(cur);
        if (keep)
            out.push_back(std::move(o));
    }
    return out;
}

/// Sets option `id`. `given` says which value is set: 0 bool, 1 choice,
/// 2 number; it must match the option's kind.
void set_device_option(rust::Str id, int32_t given, bool bool_value, double number_value, rust::Str choice_value)
{
    require_idle();
    DeviceAgent *dev = core().session->get_device();
    if (!dev->have_instance())
        fail(ErrorCode::MissingDevice, "no device is open");
    const std::string name(id);
    const OptSpec *spec = nullptr;
    for (const auto &s : kOptSpecs)
        if (name == s.id)
            spec = &s;
    if (!spec || !device_lists_option(dev, spec->key))
        fail(ErrorCode::InvalidRequest, "the device has no option " + name);
    if (dev->is_file())
        fail(ErrorCode::ConfigNotSupported, "a file's options cannot change");

    const int expected = spec->kind == OptKind::Bool ? 0 : (spec->kind == OptKind::EnumVariant || spec->kind == OptKind::EnumList) ? 1 : 2;
    if (given != expected)
        fail(ErrorCode::InvalidRequest, "option " + name + " takes a " +
                                            (expected == 0 ? "bool" : expected == 1 ? "choice" : "number") + " value");

    GVariant *value = nullptr;
    switch (spec->kind) {
    case OptKind::Bool:
        value = g_variant_new_boolean(bool_value);
        break;
    case OptKind::EnumVariant:
    case OptKind::EnumList: {
        const std::string want(choice_value);
        auto choices = option_choices(dev, *spec);
        for (auto &c : choices)
            if (c.id == want)
                value = g_variant_ref(c.item);
        free_choices(choices);
        if (!value)
            fail(ErrorCode::InvalidRequest, "option " + name + " has no choice " + want);
        break;
    }
    case OptKind::Double:
    case OptKind::Int: {
        if (!std::isfinite(number_value) || number_value < spec->min || number_value > spec->max)
            fail(ErrorCode::InvalidRequest, "option " + name + " is " + std::to_string(static_cast<long long>(spec->min)) + " to " +
                                                std::to_string(static_cast<long long>(spec->max)));
        if (spec->kind == OptKind::Double) {
            value = g_variant_new_double(number_value);
        } else {
            // The device's own integer type (PXTOOL's Int property).
            const long long n = std::llround(number_value);
            GVariant *cur = dev->get_config(spec->key);
            const GVariantType *type = cur ? g_variant_get_type(cur) : G_VARIANT_TYPE_INT32;
            if (g_variant_type_equal(type, G_VARIANT_TYPE_BYTE)) value = g_variant_new_byte(static_cast<guchar>(n));
            else if (g_variant_type_equal(type, G_VARIANT_TYPE_INT16)) value = g_variant_new_int16(static_cast<gint16>(n));
            else if (g_variant_type_equal(type, G_VARIANT_TYPE_UINT16)) value = g_variant_new_uint16(static_cast<guint16>(n));
            else if (g_variant_type_equal(type, G_VARIANT_TYPE_UINT32)) value = g_variant_new_uint32(static_cast<guint32>(n));
            else if (g_variant_type_equal(type, G_VARIANT_TYPE_INT64)) value = g_variant_new_int64(n);
            else if (g_variant_type_equal(type, G_VARIANT_TYPE_UINT64)) value = g_variant_new_uint64(static_cast<guint64>(n));
            else value = g_variant_new_int32(static_cast<gint32>(n));
            if (cur)
                g_variant_unref(cur);
        }
        break;
    }
    }
    // set_config sinks and releases one reference; ours stays to drop.
    g_variant_ref_sink(value);
    const bool ok = dev->set_config(spec->key, value);
    g_variant_unref(value);
    if (!ok)
        fail(ErrorCode::ConfigNotSupported, "the device refused option " + name);
    // Reload the sampling list and the channels (as set_trace_enabled does).
    core().session->on_load_config_end();
    core().session->broadcast_msg(DSV_MSG_DEVICE_OPTIONS_UPDATED);
    core().session->notify_signals_changed();
}

// ===========================================================================
// Trigger
// ===========================================================================
namespace {
constexpr int kMaxPosition = DS_MAX_TRIG_PERCENT;
constexpr int kMaxStages = TriggerStages;

/* libsigrok keeps the logic trigger in a global it has no getters for; this
 * is the bridge's copy of what was last applied. */
LogicTriggerRaw g_logic;
bool g_logic_ready = false;

struct DsoCache {
    ds_device_handle device = 0;
    int32_t position = 50, source = 0, slope = 0, channel = 0, margin = 0;
    uint64_t holdoff = 0;
    // The trigger level in mV; only a saved file brings one (has_level), a
    // device reports its own.
    double level = 0;
    bool has_level = false;
} g_dso;

int logic_channel_count()
{
    DeviceAgent *dev = core().session->get_device();
    if (!dev->have_instance() || dev->get_work_mode() != LOGIC)
        return 0;
    int n = 0;
    for (GSList *l = dev->get_channels(); l; l = l->next) {
        auto *ch = static_cast<sr_channel *>(l->data);
        if (ch && ch->type == SR_CHANNEL_LOGIC)
            n++;
    }
    return std::min(n, static_cast<int>(MaxTriggerProbes));
}

LogicTriggerRaw default_logic_trigger()
{
    LogicTriggerRaw t;
    t.enabled = false;
    t.position = 1;
    t.mode = 0;
    t.simple = rust::String(std::string(MaxTriggerProbes, 'X'));
    t.serial_start = t.serial_stop = t.serial_clock = t.serial_data = t.simple;
    t.serial_channel = 0;
    t.serial_bits = 8;
    for (int i = 0; i < 1; i++) {
        TriggerStageRaw s;
        s.value0 = s.value1 = t.simple;
        s.inv0 = s.inv1 = false;
        s.logic = 1;
        s.contiguous = false;
        s.count = 1;
        t.stages.push_back(std::move(s));
    }
    return t;
}

/* A pattern as libsigrok takes it: n symbols, the highest channel first,
 * separated by spaces. */
std::string pattern_arg(const rust::String &pattern, int n, const char *what)
{
    const std::string p(pattern);
    std::string out;
    for (int j = 0; j < n; j++) {
        const int ch = n - 1 - j;
        char c = ch < static_cast<int>(p.size()) ? p[ch] : 'X';
        c = static_cast<char>(std::toupper(static_cast<unsigned char>(c)));
        if (!std::strchr("01XRFC", c))
            fail(ErrorCode::InvalidRequest,
                 std::string(what) + " has a symbol other than 0 1 X R F C");
        if (j)
            out += ' ';
        out += c;
    }
    return out;
}

bool any_condition(const rust::String &pattern, int n)
{
    const std::string p(pattern);
    for (int i = 0; i < n && i < static_cast<int>(p.size()); i++)
        if (std::toupper(static_cast<unsigned char>(p[i])) != 'X')
            return true;
    return false;
}

void apply_logic_trigger(const LogicTriggerRaw &t, int n)
{
    // Validate everything before touching libsigrok's global.
    if (t.position < 1 || t.position > static_cast<uint32_t>(kMaxPosition))
        fail(ErrorCode::InvalidRequest, "the trigger position must be 1 to " + std::to_string(kMaxPosition) + " %");
    if (t.mode < 0 || t.mode > 2)
        fail(ErrorCode::InvalidRequest, "unknown trigger mode");
    const std::string simple_ok = pattern_arg(t.simple, n, "the trigger");
    (void)simple_ok;
    const size_t stage_count = t.stages.size();
    if (t.mode == 1 && (stage_count < 1 || stage_count > static_cast<size_t>(kMaxStages)))
        fail(ErrorCode::InvalidRequest, "an advanced trigger has 1 to " + std::to_string(kMaxStages) + " stages");
    std::vector<std::pair<std::string, std::string>> values;
    for (const auto &s : t.stages) {
        if (s.count < 1 || s.count > 0x7fffffff)
            fail(ErrorCode::InvalidRequest, "a stage's count must be 1 or more");
        if (s.logic > 1)
            fail(ErrorCode::InvalidRequest, "a stage's logic is or (0) and and (1)");
        values.emplace_back(pattern_arg(s.value0, n, "a stage"), pattern_arg(s.value1, n, "a stage"));
    }
    std::string start, stop, clock, data;
    if (t.mode == 2) {
        if (t.serial_channel < 0 || t.serial_channel >= n)
            fail(ErrorCode::ChannelNotFound, "the serial trigger's data channel does not exist");
        if (t.serial_bits < 1 || t.serial_bits > 16)
            fail(ErrorCode::InvalidRequest, "the serial trigger has 1 to 16 bits");
        start = pattern_arg(t.serial_start, n, "the start flag");
        stop = pattern_arg(t.serial_stop, n, "the stop flag");
        clock = pattern_arg(t.serial_clock, n, "the clock flag");
        data = pattern_arg(t.serial_data, n, "the data value");
    }

    ds_trigger_reset();
    ds_trigger_set_pos(static_cast<uint16_t>(t.position));
    bool en = t.enabled;
    if (t.mode == 0)
        en = en && any_condition(t.simple, n);
    ds_trigger_set_en(en);
    ds_trigger_set_mode(t.mode == 0 ? SIMPLE_TRIGGER : t.mode == 1 ? ADV_TRIGGER : SERIAL_TRIGGER);
    // The simple trigger lives in libsigrok's extra stage (probe_set).
    const std::string simple(t.simple);
    for (int ch = 0; ch < n; ch++) {
        char c = ch < static_cast<int>(simple.size()) ? simple[ch] : 'X';
        c = static_cast<char>(std::toupper(static_cast<unsigned char>(c)));
        ds_trigger_probe_set(static_cast<uint16_t>(ch), static_cast<unsigned char>(c), 'X');
    }
    if (t.mode == 0)
        return;
    const uint16_t stages = t.mode == 1 ? static_cast<uint16_t>(stage_count) : 1;
    ds_trigger_set_stage(static_cast<uint16_t>(stages - 1));
    if (t.mode == 1) {
        for (size_t i = 0; i < stage_count; i++) {
            const auto &s = t.stages[i];
            std::string v0 = values[i].first, v1 = values[i].second;
            ds_trigger_stage_set_value(static_cast<uint16_t>(i), static_cast<uint16_t>(n), v0.data(), v1.data());
            ds_trigger_stage_set_logic(static_cast<uint16_t>(i), static_cast<uint16_t>(n),
                                       static_cast<unsigned char>((s.contiguous ? 2 : 0) + s.logic));
            ds_trigger_stage_set_inv(static_cast<uint16_t>(i), static_cast<uint16_t>(n), s.inv0, s.inv1);
            ds_trigger_stage_set_count(static_cast<uint16_t>(i), static_cast<uint16_t>(n), s.count, 0);
        }
        return;
    }
    // Serial: stage 0 start/stop, 1 clock, 2 data channel, 3 data value.
    std::string any(static_cast<size_t>(n) * 2 - 1, ' ');
    for (int j = 0; j < n; j++)
        any[static_cast<size_t>(j) * 2] = 'X';
    std::string chan = any;
    chan[static_cast<size_t>(n - 1 - t.serial_channel) * 2] = '0';
    ds_trigger_stage_set_value(0, static_cast<uint16_t>(n), start.data(), stop.data());
    ds_trigger_stage_set_value(1, static_cast<uint16_t>(n), clock.data(), any.data());
    ds_trigger_stage_set_value(2, static_cast<uint16_t>(n), chan.data(), any.data());
    ds_trigger_stage_set_value(STriggerDataStage, static_cast<uint16_t>(n), data.data(), any.data());
    for (uint16_t i = 0; i < stages; i++) {
        ds_trigger_stage_set_logic(i, static_cast<uint16_t>(n), 1);
        ds_trigger_stage_set_inv(i, static_cast<uint16_t>(n), 0, 0);
    }
    ds_trigger_stage_set_count(1, static_cast<uint16_t>(n), 1, 0);
    ds_trigger_stage_set_count(STriggerDataStage, static_cast<uint16_t>(n), t.serial_bits - 1, 0);
}

void ensure_logic_trigger()
{
    if (g_logic_ready)
        return;
    g_logic = default_logic_trigger();
    g_logic_ready = true;
    ds_trigger_reset();
    ds_trigger_set_pos(static_cast<uint16_t>(g_logic.position));
}

int dso_value(DeviceAgent *dev, int key, int32_t fallback)
{
    int v = 0;
    return dev->get_config_byte(key, v) ? v : fallback;
}
} // namespace

TriggerCapsRaw trigger_capabilities()
{
    TriggerCapsRaw c;
    DeviceAgent *dev = core().session->get_device();
    c.present = dev->have_instance();
    c.editable = c.present && !dev->is_file();
    const int mode = c.present ? dev->get_work_mode() : -1;
    c.logic = mode == LOGIC;
    c.dso = mode == DSO;
    c.channels = static_cast<uint32_t>(logic_channel_count());
    c.max_stages = kMaxStages;
    c.min_position = 1;
    c.max_position = kMaxPosition;
    c.stream = false;
    c.advanced = false;
    if (c.logic) {
        bool stream = false;
        if (dev->is_hardware_logic())
            dev->get_config_bool(SR_CONF_STREAM, stream);
        c.stream = stream;
        c.advanced = dev->supports_advanced_trigger() && !stream;
        uint64_t depth = 0;
        if (dev->supports_config(SR_CONF_HW_DEPTH) && dev->get_config_uint64(SR_CONF_HW_DEPTH, depth)) {
            const uint64_t limit = dev->get_sample_limit();
            if (stream)
                c.max_position = 1;
            else if (limit > 0 && depth < limit)
                c.max_position = static_cast<uint32_t>(
                    std::ceil(static_cast<double>(depth) * kMaxPosition / static_cast<double>(limit)));
        }
        if (c.max_position < 1)
            c.max_position = 1;
    } else if (c.dso) {
        c.max_position = 99;
        static const std::pair<int, const char *> keys[] = {
            {SR_CONF_HORIZ_TRIGGERPOS, "position"}, {SR_CONF_TRIGGER_SOURCE, "source"},
            {SR_CONF_TRIGGER_SLOPE, "slope"},       {SR_CONF_TRIGGER_CHANNEL, "channel"},
            {SR_CONF_TRIGGER_HOLDOFF, "holdoff"},   {SR_CONF_TRIGGER_MARGIN, "margin"}};
        for (const auto &k : keys)
            if (dev->supports_config(k.first) || dev->have_config(k.first))
                c.dso_fields.push_back(rust::String(k.second));
    }
    return c;
}

/* PXTOOL's try_commit_trigger resets the trigger for an instant capture and
 * commits it again for every other one. libsigrok reads the global when the
 * capture starts, so an instant capture starts with the trigger off and the
 * next capture puts the stored one back. */
void prepare_logic_trigger_for_start(bool instant)
{
    DeviceAgent *dev = core().session->get_device();
    if (!g_logic_ready || !dev->have_instance() || dev->get_work_mode() != LOGIC || dev->is_file())
        return;
    // Only the enable flag differs from what apply_logic_trigger left.
    bool en = g_logic.enabled;
    if (g_logic.mode == 0)
        en = en && any_condition(g_logic.simple, logic_channel_count());
    ds_trigger_set_en(!instant && en ? 1 : 0);
}

LogicTriggerRaw logic_trigger()
{
    ensure_logic_trigger();
    return g_logic;
}

void set_logic_trigger(const LogicTriggerRaw &trigger)
{
    require_idle();
    DeviceAgent *dev = core().session->get_device();
    if (!dev->have_instance())
        fail(ErrorCode::MissingDevice, "no device");
    if (dev->get_work_mode() != LOGIC)
        fail(ErrorCode::InvalidState, "the logic trigger applies in logic mode");
    if (dev->is_file())
        fail(ErrorCode::InvalidState, "a file has no trigger");
    ensure_logic_trigger();
    const TriggerCapsRaw caps = trigger_capabilities();
    if (trigger.mode != 0 && !caps.advanced)
        fail(ErrorCode::ConfigNotSupported, caps.stream ? "stream mode does not support an advanced trigger"
                                                         : "the device has no advanced trigger");
    if (trigger.position > caps.max_position)
        fail(ErrorCode::InvalidRequest,
             "the trigger position can be 1 to " + std::to_string(caps.max_position) + " % here");
    apply_logic_trigger(trigger, static_cast<int>(caps.channels));
    g_logic = trigger;
    push(EventKind::TriggerChanged);
}

DsoTriggerRaw dso_trigger()
{
    DeviceAgent *dev = core().session->get_device();
    if (dev->have_instance() && g_dso.device != dev->handle()) {
        g_dso = DsoCache();
        g_dso.device = dev->handle();
    }
    DsoTriggerRaw t;
    t.position = g_dso.position;
    t.source = g_dso.source;
    t.slope = g_dso.slope;
    t.channel = g_dso.channel;
    t.margin = g_dso.margin;
    t.holdoff = g_dso.holdoff;
    t.level = g_dso.level;
    t.level_min = t.level_max = 0;
    if (!dev->have_instance() || dev->get_work_mode() != DSO)
        return t;
    // What the device reports; what it does not, the last value set.
    t.position = dso_value(dev, SR_CONF_HORIZ_TRIGGERPOS, g_dso.position);
    t.source = dso_value(dev, SR_CONF_TRIGGER_SOURCE, g_dso.source);
    t.slope = dso_value(dev, SR_CONF_TRIGGER_SLOPE, g_dso.slope);
    t.channel = dso_value(dev, SR_CONF_TRIGGER_CHANNEL, g_dso.channel);
    t.margin = dso_value(dev, SR_CONF_TRIGGER_MARGIN, g_dso.margin);
    uint64_t holdoff = 0;
    if (dev->get_config_uint64(SR_CONF_TRIGGER_HOLDOFF, holdoff))
        t.holdoff = holdoff;
    // Reported in the ranges set_dso_trigger takes (PXTOOL's controls clamp
    // the same way): the demo starts at position 0.
    t.position = std::clamp(t.position, 1, 99);
    t.margin = std::clamp(t.margin, 0, 15);
    t.channel = std::clamp(t.channel, 0, DS_MAX_DSO_PROBES_NUM - 1);
    if (t.source < DSO_TRIGGER_AUTO || t.source > DSO_TRIGGER_CH0O1)
        t.source = DSO_TRIGGER_AUTO;
    if (t.slope != DSO_TRIGGER_FALLING)
        t.slope = DSO_TRIGGER_RISING;
    // The level belongs to the trigger channel. A file that brought one keeps it.
    if (auto *sig = as_dso(find_signal(t.channel))) {
        sig->get_trig_level_range_mv(t.level_min, t.level_max);
        if (!(dev->is_file() && g_dso.has_level))
            t.level = sig->get_trig_level_mv();
    }
    return t;
}

void set_dso_trigger(const DsoTriggerRaw &want)
{
    // An oscilloscope's trigger changes while it runs (PXTOOL's TrigBar
    // keeps the DSO trigger dock enabled then), but not in an instant
    // capture or while saving.
    pv::SigSession *s = core().session.get();
    if (s->is_working() && s->is_instant())
        fail(ErrorCode::CaptureInProgress, "a single capture is running");
    if (core().store && core().store->is_busy())
        fail(ErrorCode::SessionBusy, "a save or export is running");
    DeviceAgent *dev = s->get_device();
    if (!dev->have_instance())
        fail(ErrorCode::MissingDevice, "no device");
    if (dev->get_work_mode() != DSO)
        fail(ErrorCode::InvalidState, "the oscilloscope trigger applies in oscilloscope mode");
    if (dev->is_file())
        fail(ErrorCode::InvalidState, "a file has no trigger");
    if (want.position < 1 || want.position > 99)
        fail(ErrorCode::InvalidRequest, "the trigger position must be 1 to 99 %");
    if (want.source < DSO_TRIGGER_AUTO || want.source > DSO_TRIGGER_CH0O1)
        fail(ErrorCode::InvalidRequest, "unknown trigger source");
    if (want.slope != DSO_TRIGGER_RISING && want.slope != DSO_TRIGGER_FALLING)
        fail(ErrorCode::InvalidRequest, "unknown trigger slope");
    if (want.margin < 0 || want.margin > 15)
        fail(ErrorCode::InvalidRequest, "the noise sensitivity must be 0 to 15");
    if (want.channel < 0 || want.channel >= DS_MAX_DSO_PROBES_NUM)
        fail(ErrorCode::ChannelNotFound, "the trigger channel does not exist");
    if (want.holdoff > 1000000000ull) // 10 ns units, as the device counts
        fail(ErrorCode::InvalidRequest, "the hold off time can be up to 10 s");
    // A trigger source needs its channels on (as in PXTOOL).
    const bool b0 = dev->channel_is_enable(0), b1 = dev->channel_is_enable(1);
    if ((want.source == DSO_TRIGGER_CH0 && !b0) || (want.source == DSO_TRIGGER_CH1 && !b1) ||
        (want.source == DSO_TRIGGER_CH0A1 && (!b0 || !b1)))
        fail(ErrorCode::InvalidRequest, "disabled channels cannot be used for triggering");
    const DsoTriggerRaw now = dso_trigger();
    // The level is set only when it differs from the one read, so a client
    // that sends back what it read (also after switching the channel) leaves
    // it alone. It is checked with everything else before anything changes.
    pv::model::DsoSignal *level_signal = nullptr;
    if (!(want.level == now.level)) {
        level_signal = as_dso(find_signal(want.channel));
        if (!level_signal || !level_signal->enabled())
            fail(ErrorCode::InvalidRequest, "the trigger level needs its channel to be on");
        int value = 0;
        if (!level_signal->trig_level_value(want.level, value))
            fail(ErrorCode::InvalidRequest, "the trigger level is outside what this volts per division allows");
    }
    auto put = [&](bool changed, const std::function<bool()> &set, const char *what) {
        if (changed && !set())
            fail(ErrorCode::ConfigNotSupported, std::string("the device cannot change the trigger ") + what);
    };
    put(want.position != now.position, [&] { return dev->set_config_byte(SR_CONF_HORIZ_TRIGGERPOS, want.position); }, "position");
    put(want.source != now.source, [&] { return dev->set_config_byte(SR_CONF_TRIGGER_SOURCE, want.source); }, "source");
    put(want.slope != now.slope, [&] { return dev->set_config_byte(SR_CONF_TRIGGER_SLOPE, want.slope); }, "slope");
    put(want.channel != now.channel, [&] { return dev->set_config_byte(SR_CONF_TRIGGER_CHANNEL, want.channel); }, "channel");
    put(want.margin != now.margin, [&] { return dev->set_config_byte(SR_CONF_TRIGGER_MARGIN, want.margin); }, "noise sensitivity");
    put(want.holdoff != now.holdoff, [&] { return dev->set_config_uint64(SR_CONF_TRIGGER_HOLDOFF, want.holdoff); }, "hold off");
    if (level_signal) {
        if (!level_signal->set_trig_level_mv(want.level))
            fail(ErrorCode::ConfigNotSupported, "the device cannot change the trigger level");
        g_dso.level = want.level;
        g_dso.has_level = false;
    }
    g_dso.device = dev->handle();
    g_dso.position = want.position;
    g_dso.source = want.source;
    g_dso.slope = want.slope;
    g_dso.channel = want.channel;
    g_dso.margin = want.margin;
    g_dso.holdoff = want.holdoff;
    push(EventKind::TriggerChanged);
}

// ---------------------------------------------------------------------------
// The trigger in the session entry of a .dsl file, key "pxstudioTrigger".
// PXTOOL's own "trigger" object is shaped like its dock widgets; this one is
// the bridge's LogicTriggerRaw / DsoTriggerRaw, so PXTOOL never misreads it.
// ---------------------------------------------------------------------------
namespace {
/* The trigger shown for the open file came from it, not from a device. */
bool g_trigger_from_file = false;

bool valid_symbols(const std::string &s)
{
    if (s.size() > static_cast<int>(MaxTriggerProbes))
        return false;
        for (const char c : s)
        if (std::string("01XRFC").find(c) == std::string::npos)
            return false;
    return true;
}

pv::util::Json stage_to_json(const TriggerStageRaw &s)
{
    pv::util::Json o = pv::util::Json::object();
    o["value0"] = std::string(s.value0);
    o["value1"] = std::string(s.value1);
    o["inv0"] = s.inv0;
    o["inv1"] = s.inv1;
    o["logic"] = static_cast<int>(s.logic);
    o["contiguous"] = s.contiguous;
    o["count"] = static_cast<int64_t>(s.count);
    return o;
}

bool stage_from_json(const pv::util::Json &v, TriggerStageRaw &s)
{
    if (!v.is_object())
        return false;
    const pv::util::Json &o = v;
    const std::string v0 = pv::util::json_string(pv::util::json_member(o, "value0")), v1 = pv::util::json_string(pv::util::json_member(o, "value1"));
    const int logic = pv::util::json_int(pv::util::json_member(o, "logic"), -1);
    const double count = pv::util::json_double(pv::util::json_member(o, "count"), 0);
    if (!valid_symbols(v0) || !valid_symbols(v1) || logic < 0 || logic > 1 || count < 1 || count > 0x7fffffff)
        return false;
    s.value0 = rust::String(v0);
    s.value1 = rust::String(v1);
    s.inv0 = pv::util::json_bool(pv::util::json_member(o, "inv0"));
    s.inv1 = pv::util::json_bool(pv::util::json_member(o, "inv1"));
    s.logic = static_cast<uint8_t>(logic);
    s.contiguous = pv::util::json_bool(pv::util::json_member(o, "contiguous"));
    s.count = static_cast<uint32_t>(count);
    return true;
}

/* The same checks apply_logic_trigger makes, without touching libsigrok. */
bool logic_from_json(const pv::util::Json &o, LogicTriggerRaw &t)
{
    t = default_logic_trigger();
    const int position = pv::util::json_int(pv::util::json_member(o, "position"), 0), mode = pv::util::json_int(pv::util::json_member(o, "mode"), -1);
    const int channel = pv::util::json_int(pv::util::json_member(o, "serialChannel"), -1), bits = pv::util::json_int(pv::util::json_member(o, "serialBits"), 0);
    if (position < 1 || position > kMaxPosition || mode < 0 || mode > 2)
        return false;
    if (channel < 0 || channel >= static_cast<int>(MaxTriggerProbes) || bits < 1 || bits > 16)
        return false;
    const std::string simple = pv::util::json_string(pv::util::json_member(o, "simple")), start = pv::util::json_string(pv::util::json_member(o, "serialStart")),
                  stop = pv::util::json_string(pv::util::json_member(o, "serialStop")), clock = pv::util::json_string(pv::util::json_member(o, "serialClock")),
                  data = pv::util::json_string(pv::util::json_member(o, "serialData"));
    for (const std::string &p : {simple, start, stop, clock, data})
        if (!valid_symbols(p))
            return false;
    const pv::util::Json stages = pv::util::json_array(pv::util::json_member(o, "stages"));
    if (stages.empty() || stages.size() > kMaxStages)
        return false;
    std::vector<TriggerStageRaw> parsed;
    for (const pv::util::Json &v : stages) {
        TriggerStageRaw s;
        if (!stage_from_json(v, s))
            return false;
        parsed.push_back(std::move(s));
    }
    t.enabled = pv::util::json_bool(pv::util::json_member(o, "enabled"));
    t.position = static_cast<uint32_t>(position);
    t.mode = mode;
    t.simple = rust::String(simple);
    t.stages.clear();
    for (auto &s : parsed)
        t.stages.push_back(std::move(s));
    t.serial_start = rust::String(start);
    t.serial_stop = rust::String(stop);
    t.serial_clock = rust::String(clock);
    t.serial_data = rust::String(data);
    t.serial_channel = channel;
    t.serial_bits = static_cast<uint32_t>(bits);
    return true;
}

bool dso_from_json(const pv::util::Json &o, DsoCache &c)
{
    const int position = pv::util::json_int(pv::util::json_member(o, "position"), 0), source = pv::util::json_int(pv::util::json_member(o, "source"), -1), slope = pv::util::json_int(pv::util::json_member(o, "slope"), -1);
    const int channel = pv::util::json_int(pv::util::json_member(o, "channel"), -1), margin = pv::util::json_int(pv::util::json_member(o, "margin"), -1);
    const double holdoff = pv::util::json_double(pv::util::json_member(o, "holdoff"), -1);
    if (position < 1 || position > 99 || source < DSO_TRIGGER_AUTO || source > DSO_TRIGGER_CH0O1)
        return false;
    if ((slope != DSO_TRIGGER_RISING && slope != DSO_TRIGGER_FALLING) || margin < 0 || margin > 15)
        return false;
    if (channel < 0 || channel >= DS_MAX_DSO_PROBES_NUM || holdoff < 0 || holdoff > 1000000000.0)
        return false;
    c.position = position;
    c.source = source;
    c.slope = slope;
    c.channel = channel;
    c.margin = margin;
    c.holdoff = static_cast<uint64_t>(holdoff);
    // A file saved before the level existed has none: the device's stays.
    if (pv::util::json_member(o, "level").is_number()) {
        c.level = pv::util::json_double(pv::util::json_member(o, "level"));
        c.has_level = std::isfinite(c.level);
    }
    return true;
}
} // namespace

namespace {
pv::util::Json trigger_to_json()
{
    DeviceAgent *dev = core().session->get_device();
    if (!dev->have_instance())
        return pv::util::Json::object();
    // A file that carries no trigger has nothing to write back.
    if (dev->is_file() && !g_trigger_from_file)
        return pv::util::Json::object();
    const int mode = dev->get_work_mode();
    pv::util::Json root = pv::util::Json::object();
    root["version"] = 1;
    if (mode == LOGIC) {
        const LogicTriggerRaw t = g_logic_ready ? g_logic : default_logic_trigger();
        pv::util::Json o = pv::util::Json::object();
        o["enabled"] = t.enabled;
        o["position"] = static_cast<int64_t>(t.position);
        o["mode"] = t.mode;
        o["simple"] = std::string(t.simple);
        pv::util::Json stages = pv::util::Json::array();
        for (const auto &s : t.stages)
            stages.push_back(stage_to_json(s));
        o["stages"] = stages;
        o["serialStart"] = std::string(t.serial_start);
        o["serialStop"] = std::string(t.serial_stop);
        o["serialClock"] = std::string(t.serial_clock);
        o["serialData"] = std::string(t.serial_data);
        o["serialChannel"] = t.serial_channel;
        o["serialBits"] = static_cast<int64_t>(t.serial_bits);
        root["logic"] = o;
    } else if (mode == DSO) {
        const DsoTriggerRaw t = dso_trigger();
        pv::util::Json o = pv::util::Json::object();
        o["position"] = t.position;
        o["source"] = t.source;
        o["slope"] = t.slope;
        o["channel"] = t.channel;
        o["margin"] = t.margin;
        o["holdoff"] = static_cast<double>(t.holdoff);
        o["level"] = t.level;
        root["dso"] = o;
    } else {
        return pv::util::Json::object();
    }
    return root;
}

/* A file was just opened: forget the device's trigger (an older file has none
 * and shows the defaults), then let trigger_from_json fill in the saved one. */
void trigger_file_opened()
{
    g_logic = default_logic_trigger();
    g_logic_ready = true;
    ds_trigger_reset();
    ds_trigger_set_pos(static_cast<uint16_t>(g_logic.position));
    g_dso = DsoCache();
    g_dso.device = core().session->get_device()->handle();
    g_trigger_from_file = true;
}

/* Restores what trigger_to_json wrote. Nothing is armed: a file has no
 * trigger hardware, so only the bridge's copy changes. An object that fails
 * the checks leaves the defaults. */
bool trigger_from_json(const pv::util::Json &session)
{
    const pv::util::Json root = pv::util::json_object(pv::util::json_member(session, "pxstudioTrigger"));
    if (pv::util::json_int(pv::util::json_member(root, "version"), 0) != 1)
        return false;
    bool ok = false;
    if (pv::util::json_member(root, "logic").is_object()) {
        LogicTriggerRaw t;
        if (logic_from_json(pv::util::json_object(pv::util::json_member(root, "logic")), t)) {
            g_logic = t;
            ok = true;
        }
    }
    if (pv::util::json_member(root, "dso").is_object()) {
        DsoCache c;
        c.device = g_dso.device;
        if (dso_from_json(pv::util::json_object(pv::util::json_member(root, "dso")), c)) {
            g_dso = c;
            ok = true;
        }
    }
    return ok;
}

/* The trigger the bridge keeps for a session that is in the background. */
struct TriggerSlotState {
    LogicTriggerRaw logic;
    bool logic_ready = false;
    DsoCache dso;
    bool from_file = false;
};

void trigger_slot_save(Slot &slot)
{
    auto state = std::make_shared<TriggerSlotState>();
    state->logic = g_logic;
    state->logic_ready = g_logic_ready;
    state->dso = g_dso;
    state->from_file = g_trigger_from_file;
    slot.trigger = std::move(state);
}

/* The session became the active one: its trigger replaces the bridge's copy,
 * and a live logic device gets it back in libsigrok's global. */
void trigger_slot_load(Slot &slot)
{
    TriggerSlotState state;
    if (slot.trigger)
        state = *slot.trigger;
    g_logic = state.logic;
    g_logic_ready = state.logic_ready;
    g_dso = state.dso;
    g_trigger_from_file = state.from_file;
    ds_trigger_reset();
    ds_trigger_set_pos(1);
    DeviceAgent *dev = core().session->get_device();
    if (g_logic_ready && dev->have_instance() && dev->get_work_mode() == LOGIC && !dev->is_file()) {
        try {
            apply_logic_trigger(g_logic, logic_channel_count());
        } catch (const std::exception &) {
            // The stored trigger does not fit the device any more: the defaults.
            g_logic_ready = false;
        }
    }
}

/* Another device was opened: a trigger that came from a file goes. */
void trigger_device_opened()
{
    if (!g_trigger_from_file)
        return;
    g_trigger_from_file = false;
    g_logic_ready = false;
    g_dso = DsoCache();
    push(EventKind::TriggerChanged);
}
} // namespace

// ===========================================================================
// Session configuration (.dsc), PXTOOL's gen_config_json / load_config_from_json
// ===========================================================================
namespace {
const char *kDefaultColour = "default";

/* QString::toUInt() / toDouble() without the ok flag: 0 when the text is not a number. */
unsigned to_uint_or_zero(const std::string &text)
{
    unsigned v = 0;
    return pv::util::to_uint(text, v) ? v : 0;
}
double to_double_or_zero(const std::string &text)
{
    double v = 0;
    return pv::util::to_double(text, v) ? v : 0.0;
}
std::string colour_text(uint32_t rgba)
{
    if (rgba == 0)
        return std::string(kDefaultColour);
    return "#" + pv::util::uint_to_string((rgba >> 8) & 0xffffff, 16, 6, '0');
}

/* "#rrggbb" or "#rrggbbaa"; anything else (PXTOOL's "default") is no colour. */
bool colour_from_text(const std::string &text, uint32_t &rgba)
{
        if (text.empty() || text[0] != '#' || (text.size() != 7 && text.size() != 9))
        return false;
    unsigned value = 0;
    if (!pv::util::to_uint(text.substr(1), value, 16))
        return false;
    rgba = text.size() == 7 ? ((value << 8) | 0xff) : value;
    return true;
}

std::string error_text(const std::exception &e)
{
    const std::string s = e.what();
    const size_t at = s.find('\x1f');
    return at == std::string::npos ? s : s.substr(at + 1);
}

void skip(ConfigLoadRaw &r, const std::string &section, const std::string &reason)
{
    ConfigSkipRaw s;
    s.section = rust::String(section);
    s.reason = rust::String(reason);
    r.skipped.push_back(std::move(s));
}

void applied(ConfigLoadRaw &r, const char *section)
{
    r.applied.push_back(rust::String(section));
}

/* The device's SR_CONF_DEVICE_SESSIONS keys. */
std::vector<int> session_option_keys(DeviceAgent *dev)
{
    std::vector<int> keys;
    GVariant *opts = dev->get_config_list(nullptr, SR_CONF_DEVICE_SESSIONS);
    if (!opts)
        return keys;
    gsize n = 0;
    const int32_t *list = static_cast<const int32_t *>(g_variant_get_fixed_array(opts, &n, sizeof(int32_t)));
    for (gsize i = 0; i < n; i++)
        keys.push_back(list[i]);
    g_variant_unref(opts);
    return keys;
}

/* What gen_config_json writes, with PXTOOL's keys. Channels come from the
 * device (a disabled channel has no signal), the trigger is the bridge's own
 * object (see trigger_to_json), decoders are StoreSession's. */
void gen_config_json(pv::util::Json &root)
{
    root["Version"] = 3;
    if (!g_core)
        return;
    pv::SigSession *session = g_core->session.get();
    DeviceAgent *dev = session->get_device();
    if (!dev->have_instance())
        return;
    const int mode = dev->get_work_mode();
    root["Device"] = dev->driver_name();
    root["DeviceMode"] = mode;
    root["Title"] = std::string("PXStudio");
    if (dev->is_hardware() && mode == LOGIC)
        root["CollectMode"] = session->get_collect_mode();

    for (int key : session_option_keys(dev)) {
        const struct sr_config_info *info = dev->get_config_info(key);
        if (!info || !info->name)
            continue;
        GVariant *v = dev->get_config(info->key);
        if (!v)
            continue;
        int64_t n = 0;
        switch (info->datatype) {
        case SR_T_BOOL:
            if (g_variant_is_of_type(v, G_VARIANT_TYPE_BOOLEAN))
                root[info->name] = static_cast<bool>(g_variant_get_boolean(v));
            break;
        case SR_T_UINT64:
            if (g_variant_is_of_type(v, G_VARIANT_TYPE_UINT64))
                root[info->name] = pv::util::uint_to_string(g_variant_get_uint64(v));
            break;
        case SR_T_UINT8:
            if (g_variant_is_of_type(v, G_VARIANT_TYPE_BYTE))
                root[info->name] = static_cast<int>(g_variant_get_byte(v));
            break;
        case SR_T_INT16:
        case SR_T_LIST:
            if (variant_int(v, n))
                root[info->name] = static_cast<int64_t>(n);
            break;
        case SR_T_FLOAT:
            if (g_variant_is_of_type(v, G_VARIANT_TYPE_DOUBLE))
                root[info->name] = pv::util::number(g_variant_get_double(v));
            break;
        case SR_T_CHAR:
            if (g_variant_is_of_type(v, G_VARIANT_TYPE_STRING))
                root[info->name] = std::string(g_variant_get_string(v, nullptr));
            break;
        default:
            break;
        }
        g_variant_unref(v);
    }

    pv::util::Json channels = pv::util::Json::array();
    for (GSList *l = dev->get_channels(); l; l = l->next) {
        auto *ch = static_cast<sr_channel *>(l->data);
        if (!ch)
            continue;
        pv::util::Json o = pv::util::Json::object();
        o["index"] = ch->index;
        o["type"] = ch->type;
        o["enabled"] = static_cast<bool>(ch->enabled);
        pv::model::Signal *s = find_signal(ch->index);
        o["name"] = channel_base_name(ch->index);
        o["colour"] = colour_text(s ? s->get_colour() : 0);
        if (s)
            o["view_index"] = s->get_view_index();
        if (auto *dso = as_dso(s)) {
            o["vdiv"] = static_cast<int64_t>(dso->get_vDialValue());
            o["vfactor"] = static_cast<int64_t>(dso->get_factor());
            o["coupling"] = dso->get_acCoupling();
            o["zeroPos"] = dso->get_zero_ratio();
        } else if (auto *analog = as_analog(s)) {
            o["vdiv"] = static_cast<int64_t>(analog->get_vdiv());
            o["vfactor"] = static_cast<int64_t>(analog->get_factor());
            o["coupling"] = analog->get_acCoupling();
            o["zeroPos"] = analog->get_zero_ratio();
        }
        channels.push_back(o);
    }
    root["channel"] = channels;

    // Our own object, not PXTOOL's UI-shaped "trigger" (see trigger_to_json).
    const pv::util::Json trigger = trigger_to_json();
    if (!trigger.empty())
        root["pxstudioTrigger"] = trigger;

    pv::util::Json decoders = pv::util::Json::array();
    pv::StoreSession store(session);
    store.gen_decoders_json(decoders);
    root["decoder"] = decoders;
}

pv::util::Json parse_config(const std::string &data)
{
    pv::util::Json doc;
    if (!pv::util::parse(data, doc) || !doc.is_object())
        fail(ErrorCode::InvalidRequest, "not a session configuration file (invalid JSON)");
    return doc;
}

std::string read_config_file(const std::string &file)
{
    if (!pv::util::file_exists(file))
        fail(ErrorCode::LoadFailed, "no such file: " + file);
    std::string data;
    if (!pv::util::read_file(file, data))
        fail(ErrorCode::LoadFailed, "the file could not be read: " + file);
    return data;
}

void remove_all_decoders()
{
    std::vector<std::string> ids;
    for (auto *t : core().session->get_decode_signals())
        if (t)
            ids.push_back(decoder_instance_id(t));
    for (const auto &id : ids)
        check(core().service->remove_decoder(id));
}

/* Checks what load_config_from_json checks, before anything changes. */
void validate_config(const pv::util::Json &root)
{
    if (!pv::util::json_contains(root, "Version"))
        fail(ErrorCode::InvalidRequest, "the configuration has no version");
    if (pv::util::json_int(pv::util::json_member(root, "Version"), 0) < 2)
        fail(ErrorCode::InvalidRequest, "the configuration version is too old");
    DeviceAgent *dev = core().session->get_device();
    if (!dev->have_instance())
        fail(ErrorCode::MissingDevice, "no device is open");
    const int mode = dev->get_work_mode();
    if (pv::util::json_int(pv::util::json_member(root, "DeviceMode"), -1) != mode)
        fail(ErrorCode::InvalidState, "the configuration is for another device mode");
    if (!dev->is_file() && pv::util::json_string(pv::util::json_member(root, "Device")) != dev->driver_name())
        fail(ErrorCode::InvalidState, "the configuration is for another device (" + pv::util::json_string(pv::util::json_member(root, "Device")) + ")");
}

void apply_device_options(const pv::util::Json &root, ConfigLoadRaw &r)
{
    DeviceAgent *dev = core().session->get_device();
    std::vector<const struct sr_config_info *> infos;
    for (int key : session_option_keys(dev)) {
        const struct sr_config_info *info = dev->get_config_info(key);
        if (info && info->name && pv::util::json_contains(root, info->name))
            infos.push_back(info);
    }
    if (infos.empty())
        return;
    if (dev->is_file()) {
        skip(r, "deviceOptions", "a file's options cannot change");
        return;
    }
    // The demo's pattern decides the channels and the sample rates: first.
    std::stable_partition(infos.begin(), infos.end(),
                          [](const struct sr_config_info *i) { return i->key == SR_CONF_PATTERN_MODE; });
    bool any = false;
    for (const auto *info : infos) {
        const pv::util::Json &jv = pv::util::json_member(root, info->name);
        const std::string name = info->name;
        GVariant *value = nullptr;
        bool bad = false;
        auto text = [&]() { return jv.is_string() ? pv::util::json_string(jv) : pv::util::number(pv::util::json_double(jv), 'f', 0); };
        switch (info->datatype) {
        case SR_T_BOOL:
            value = g_variant_new_boolean(jv.is_boolean() ? pv::util::json_bool(jv) : pv::util::json_int(jv) != 0);
            break;
        case SR_T_UINT64:
        {
                        uint64_t n = 0;
            const bool ok = pv::util::to_uint64(text(), n);
            bad = !ok;
            value = g_variant_new_uint64(n);
            break;
        }
        case SR_T_UINT8:
            value = g_variant_new_byte(static_cast<guchar>(jv.is_string() ? static_cast<unsigned>(to_uint_or_zero(pv::util::json_string(jv))) : static_cast<unsigned>(pv::util::json_int(jv))));
            break;
        case SR_T_INT16:
            value = g_variant_new_int16(static_cast<gint16>(pv::util::json_int(jv)));
            break;
        case SR_T_FLOAT:
            value = g_variant_new_double(jv.is_string() ? to_double_or_zero(pv::util::json_string(jv)) : pv::util::json_double(jv));
            break;
        case SR_T_CHAR:
            value = g_variant_new_string(pv::util::json_string(jv).c_str());
            break;
        case SR_T_LIST:
            if (pv::util::json_int(pv::util::json_member(root, "Version")) > 2)
                value = g_variant_new_int16(static_cast<gint16>(pv::util::json_int(jv)));
            else
                bad = true;
            break;
        default:
            bad = true;
            break;
        }
        if (bad || !value) {
            if (value)
                g_variant_unref(g_variant_ref_sink(value));
            skip(r, "deviceOptions", name + ": the value cannot be read");
            continue;
        }
        g_variant_ref_sink(value);
        try {
            if (info->key == SR_CONF_LIMIT_SAMPLES) {
                set_sample_limit(g_variant_get_uint64(value));
                any = true;
            } else if (info->key == SR_CONF_PATTERN_MODE && dev->is_demo()) {
                const std::string pattern = pv::util::json_string(jv);
                switch_demo_pattern(pattern);
                any = true;
            } else if (dev->set_config(info->key, value)) {
                // set_config sinks and releases one reference; ours stays to drop.
                any = true;
            } else {
                skip(r, "deviceOptions", name + ": the device refused the value");
            }
        } catch (const std::exception &e) {
            skip(r, "deviceOptions", name + ": " + error_text(e));
        }
        g_variant_unref(value);
    }
    if (any) {
        core().session->on_load_config_end();
        core().session->broadcast_msg(DSV_MSG_DEVICE_OPTIONS_UPDATED);
        core().session->notify_signals_changed();
        applied(r, "deviceOptions");
    }
}

void apply_channels(const pv::util::Json &root, ConfigLoadRaw &r)
{
    DeviceAgent *dev = core().session->get_device();
    if (!pv::util::json_contains(root, "channel"))
        return;
    const pv::util::Json array = pv::util::json_array(pv::util::json_member(root, "channel"));
    struct Want {
        int index, type;
        pv::util::Json obj = pv::util::Json::object();
    };
    std::vector<Want> wants;
    std::set<int> device_indexes;
    for (GSList *l = dev->get_channels(); l; l = l->next)
        if (auto *ch = static_cast<sr_channel *>(l->data))
            device_indexes.insert(ch->index);
    for (const pv::util::Json &v : array) {
        const pv::util::Json &o = pv::util::json_object(v);
        const int index = pv::util::json_int(pv::util::json_member(o, "index"), -1);
        if (!device_indexes.count(index)) {
            skip(r, "channels", "channel " + std::to_string(index) + ": the device has no such channel");
            continue;
        }
        wants.push_back({index, pv::util::json_int(pv::util::json_member(o, "type"), -1), o});
    }
    auto find_want = [&](int index, int type) -> const Want * {
        for (const auto &w : wants)
            if (w.index == index && w.type == type)
                return &w;
        return nullptr;
    };
    // PXTOOL switches off every channel the file does not list.
    std::vector<std::pair<int, bool>> enables;
    for (GSList *l = dev->get_channels(); l; l = l->next) {
        auto *ch = static_cast<sr_channel *>(l->data);
        if (!ch)
            continue;
        const Want *w = find_want(ch->index, ch->type);
        const bool want = w && pv::util::json_bool(pv::util::json_member(w->obj, "enabled"));
        if (static_cast<bool>(ch->enabled) != want)
            enables.push_back({ch->index, want});
    }
    for (const auto &e : enables) {
        try {
            set_trace_enabled(e.first, e.second);
        } catch (const std::exception &ex) {
            skip(r, "channels", "channel " + std::to_string(e.first) + ": " + error_text(ex));
        }
    }
    for (const auto &w : wants) {
        pv::model::Signal *s = find_signal(w.index);
        const std::string name = pv::util::trim(pv::util::json_string(pv::util::json_member(w.obj, "name")));
        try {
            // A name that differs from the driver's is a typed one; an empty
            // name or the driver's own clears it.
            if (name != channel_base_name(w.index) && !(name.empty() && !channel_typed(w.index)))
                set_trace_name(w.index, rust::Str(name));
            s = find_signal(w.index);
            if (!s)
                continue;
            uint32_t rgba = 0;
            if (colour_from_text(pv::util::json_string(pv::util::json_member(w.obj, "colour")), rgba) && rgba != s->get_colour())
                set_trace_color(w.index, rgba);
            if (pv::util::json_contains(w.obj, "view_index") && dev->get_work_mode() == LOGIC)
                s->set_view_index(pv::util::json_int(pv::util::json_member(w.obj, "view_index")));
            if ((as_dso(s) || as_analog(s)) && s->enabled()) {
                const bool vdiv = pv::util::json_contains(w.obj, "vdiv"), coupling = pv::util::json_contains(w.obj, "coupling"),
                           factor = pv::util::json_contains(w.obj, "vfactor");
                set_channel_config(w.index, vdiv, static_cast<uint64_t>(pv::util::json_double(pv::util::json_member(w.obj, "vdiv"))), false, 0, coupling,
                                   pv::util::json_int(pv::util::json_member(w.obj, "coupling")), factor,
                                   static_cast<uint64_t>(pv::util::json_double(pv::util::json_member(w.obj, "vfactor"))));
                if (pv::util::json_contains(w.obj, "zeroPos")) {
                    const double z = pv::util::json_double(pv::util::json_member(w.obj, "zeroPos"));
                    if (z >= 0 && z <= 1) {
                        if (auto *dso = as_dso(s))
                            dso->set_zero_ratio(z);
                        else if (auto *analog = as_analog(s))
                            analog->set_zero_ratio(z);
                    }
                }
            }
        } catch (const std::exception &ex) {
            skip(r, "channels", "channel " + std::to_string(w.index) + ": " + error_text(ex));
        }
    }
    core().session->notify_signals_changed();
    push(EventKind::ProbesChanged);
    applied(r, "channels");
}

void apply_trigger(const pv::util::Json &root, ConfigLoadRaw &r)
{
    DeviceAgent *dev = core().session->get_device();
    const pv::util::Json trigger = pv::util::json_object(pv::util::json_member(root, "pxstudioTrigger"));
    if (trigger.empty()) {
        // PXTOOL's own "trigger" object is shaped like its dock widgets.
        if (pv::util::json_contains(root, "trigger"))
            skip(r, "trigger", "the trigger of a PXTOOL file is not read");
        return;
    }
    if (dev->is_file()) {
        skip(r, "trigger", "a file has no trigger");
        return;
    }
    if (pv::util::json_int(pv::util::json_member(trigger, "version"), 0) != 1) {
        skip(r, "trigger", "unknown trigger version");
        return;
    }
    try {
        if (dev->get_work_mode() == LOGIC && pv::util::json_member(trigger, "logic").is_object()) {
            LogicTriggerRaw t;
            if (!logic_from_json(pv::util::json_object(pv::util::json_member(trigger, "logic")), t)) {
                skip(r, "trigger", "the logic trigger is not valid");
                return;
            }
            set_logic_trigger(t);
            applied(r, "trigger");
        } else if (dev->get_work_mode() == DSO && pv::util::json_member(trigger, "dso").is_object()) {
            DsoCache c;
            if (!dso_from_json(pv::util::json_object(pv::util::json_member(trigger, "dso")), c)) {
                skip(r, "trigger", "the oscilloscope trigger is not valid");
                return;
            }
            DsoTriggerRaw t = dso_trigger();
            t.position = c.position;
            t.source = c.source;
            t.slope = c.slope;
            t.channel = c.channel;
            t.margin = c.margin;
            t.holdoff = c.holdoff;
            if (c.has_level)
                t.level = c.level;
            set_dso_trigger(t);
            applied(r, "trigger");
        } else {
            skip(r, "trigger", "the file's trigger is for another mode");
        }
    } catch (const std::exception &e) {
        skip(r, "trigger", error_text(e));
    }
}

void finish_config(ConfigLoadRaw &r)
{
    push(EventKind::SignalsChanged);
    push(EventKind::TriggerChanged);
    push(EventKind::ProbesChanged);
    push(EventKind::FunctionsChanged);
}

/* load_config_from_json: collect mode, device options, channels, trigger,
 * decoders. Decoders already on the session go first (PXTOOL's
 * del_all_protocol), once the file has passed its checks. */
ConfigLoadRaw apply_config(const pv::util::Json &root)
{
    validate_config(root);
    ConfigLoadRaw r;
    DeviceAgent *dev = core().session->get_device();
    remove_all_decoders();
    if (pv::util::json_contains(root, "CollectMode") && dev->is_hardware() && dev->get_work_mode() == LOGIC) {
        try {
            set_collect_mode(pv::util::json_int(pv::util::json_member(root, "CollectMode")));
            applied(r, "collectMode");
        } catch (const std::exception &e) {
            skip(r, "collectMode", error_text(e));
        }
    }
    apply_device_options(root, r);
    apply_channels(root, r);
    apply_trigger(root, r);
    if (pv::util::json_contains(root, "decoder")) {
        pv::util::Json array = pv::util::json_array(pv::util::json_member(root, "decoder"));
        if (!array.empty()) {
            if (dev->get_work_mode() != LOGIC) {
                skip(r, "decoders", "decoders run in logic mode only");
            } else {
                r.decoders = load_decoder_array(array);
                applied(r, "decoders");
            }
        }
    }
    finish_config(r);
    return r;
}
} // namespace

void store_config(rust::Str path)
{
    const std::string file = std::string(path);
    if (file.empty())
        fail(ErrorCode::InvalidRequest, "the file name is empty");
    if (!core().session->get_device()->have_instance())
        fail(ErrorCode::MissingDevice, "no device is open");
    pv::util::Json root = pv::util::Json::object();
    gen_config_json(root);
        if (!pv::util::write_file(file, pv::util::dump_indented(root)))
        fail(ErrorCode::SaveFailed, "the file could not be written: " + file);
}

ConfigLoadRaw load_config(rust::Str path)
{
    require_idle();
    const std::string file = std::string(path);
    if (file.empty())
        fail(ErrorCode::InvalidRequest, "the file name is empty");
    return apply_config(parse_config(read_config_file(file)));
}

/* PXTOOL's Default loads the driver's shipped `<driver><mode>.def.dsc`. A
 * device without one (the demo) gets the same effect by hand: decoders go,
 * channels come back on under their index, the logic trigger is the default. */
ConfigLoadRaw default_config()
{
    require_idle();
    DeviceAgent *dev = core().session->get_device();
    if (!dev->have_instance())
        fail(ErrorCode::MissingDevice, "no device is open");
    const std::string def = std::string(g_firmware_dir) + "/" + dev->driver_name() +
                        pv::util::int_to_string(dev->get_work_mode()) + ".def.dsc";
    if (pv::util::is_regular_file(def))
        return apply_config(parse_config(read_config_file(def)));

    ConfigLoadRaw r;
    remove_all_decoders();
    std::vector<int> indexes;
    for (GSList *l = dev->get_channels(); l; l = l->next)
        if (auto *ch = static_cast<sr_channel *>(l->data))
            indexes.push_back(ch->index);
    // The device options stay: without a shipped profile there are no
    // defaults to read back (the confirmation does not promise them).
    for (int index : indexes) {
        try {
            if (!dev->is_file())
                set_trace_enabled(index, true);
            if (channel_typed(index))
                set_trace_name(index, rust::Str(""));
        } catch (const std::exception &e) {
            skip(r, "channels", "channel " + std::to_string(index) + ": " + error_text(e));
        }
    }
    applied(r, "channels");
    if (!dev->is_file() && dev->get_work_mode() == LOGIC) {
        try {
            set_logic_trigger(default_logic_trigger());
            applied(r, "trigger");
        } catch (const std::exception &e) {
            skip(r, "trigger", error_text(e));
        }
    } else if (!dev->is_file()) {
        skip(r, "trigger", "no default trigger for this mode");
    }
    finish_config(r);
    return r;
}

// ===========================================================================
// Files
// ===========================================================================

namespace {
/* PXTOOL asks for options of these formats only (formatRequiresOptions); the
 * others' options (csv "type", srzip "filename") the core sets itself. */
bool format_has_user_options(const std::string &id)
{
    return id == "analog" || id == "ascii" || id == "bits" || id == "hex" || id == "wav";
}
/* The decimal text of an integer GVariant, or its string. */
std::string variant_text(GVariant *v)
{
    switch (*g_variant_get_type_string(v)) {
    case 'y': return std::to_string(g_variant_get_byte(v));
    case 'n': return std::to_string(g_variant_get_int16(v));
    case 'q': return std::to_string(g_variant_get_uint16(v));
    case 'i': return std::to_string(g_variant_get_int32(v));
    case 'u': return std::to_string(g_variant_get_uint32(v));
    case 'x': return std::to_string(g_variant_get_int64(v));
    case 't': return std::to_string(g_variant_get_uint64(v));
    case 's': return std::string(g_variant_get_string(v, nullptr));
    default: return std::string();
    }
}
/* `o` as the UI edits it; false for a type it cannot edit. An output module
 * keeps its numbers numbers; an input module's options are edited as
 * PXTOOL's InputOutputOptionsDlg does: any listed values are a choice, and a
 * 64-bit integer is decimal text (a double cannot hold 2^64-1). */
bool option_raw(const sr_option *o, bool input, ExportOptionRaw &r)
{
    { // same indentation as the loop body this was lifted from
        if (!o->id || !o->def)
            return false;
        r.id = rust::String(o->id);
        r.name = rust::String(o->name ? o->name : o->id);
        r.description = rust::String(o->desc ? o->desc : "");
        r.kind = 3;
        r.bool_default = false;
        r.number_default = 0;
        const char t = *g_variant_get_type_string(o->def);
        if (input && o->values && t != 'b') {
            r.kind = 1;
            r.text_default = rust::String(variant_text(o->def));
            for (const GSList *v = o->values; v; v = v->next)
                r.choice_ids.push_back(rust::String(variant_text(static_cast<GVariant *>(v->data))));
            return true;
        }
        if (t == 'b') {
            r.kind = 0;
            r.bool_default = g_variant_get_boolean(o->def) != FALSE;
        } else if (t == 's') {
            r.text_default = rust::String(g_variant_get_string(o->def, nullptr));
            if (o->values) {
                r.kind = 1;
                for (const GSList *v = o->values; v; v = v->next)
                    r.choice_ids.push_back(rust::String(
                        g_variant_get_string(static_cast<GVariant *>(v->data), nullptr)));
            }
        } else if (t == 'd') {
            r.kind = 2;
            r.number_default = g_variant_get_double(o->def);
        } else if (input && (t == 'x' || t == 't')) {
            r.text_default = rust::String(variant_text(o->def));
        } else {
            r.kind = 2;
            switch (t) {
            case 'y': r.number_default = g_variant_get_byte(o->def); break;
            case 'n': r.number_default = g_variant_get_int16(o->def); break;
            case 'q': r.number_default = g_variant_get_uint16(o->def); break;
            case 'i': r.number_default = g_variant_get_int32(o->def); break;
            case 'u': r.number_default = g_variant_get_uint32(o->def); break;
            case 'x': r.number_default = static_cast<double>(g_variant_get_int64(o->def)); break;
            case 't': r.number_default = static_cast<double>(g_variant_get_uint64(o->def)); break;
            default: return false;
            }
        }
    }
    return true;
}
rust::Vec<ExportOptionRaw> format_options(const std::string &id)
{
    rust::Vec<ExportOptionRaw> out;
    if (!format_has_user_options(id))
        return out;
    std::string key = id;
    const sr_output_module *module = sr_output_find(key.data());
    const sr_option **options = module ? sr_output_options_get(module) : nullptr;
    for (int i = 0; options && options[i]; i++) {
        ExportOptionRaw r;
        if (!option_raw(options[i], false, r))
            continue;
        out.push_back(std::move(r));
    }
    if (options)
        sr_output_options_free(options);
    return out;
}
/* `v` as the value the option's type takes, or a refusal. */
pv::util::Value export_option_value(const std::string &id, const char *type, const ExportOptionValueRaw &v)
{
    const std::string name = "option " + id;
    auto integral = [&](double lo, double hi) {
        if (v.kind != 2 || !std::isfinite(v.number_value) || v.number_value != std::floor(v.number_value)
            || v.number_value < lo || v.number_value > hi)
            fail(ErrorCode::InvalidRequest, name + " takes a whole number in range");
        return v.number_value;
    };
    switch (*type) {
    case 'b':
        if (v.kind != 0)
            fail(ErrorCode::InvalidRequest, name + " takes on or off");
        return pv::util::Value(static_cast<bool>(v.bool_value));
    case 's':
        if (v.kind != 3)
            fail(ErrorCode::InvalidRequest, name + " takes text");
        return pv::util::Value(std::string(v.text_value).c_str());
    case 'd':
        if (v.kind != 2 || !std::isfinite(v.number_value))
            fail(ErrorCode::InvalidRequest, name + " takes a number");
        return pv::util::Value(static_cast<double>(v.number_value));
    case 'y': return pv::util::Value(static_cast<uint8_t>(integral(0, 255)));
    case 'n': return pv::util::Value(static_cast<int16_t>(integral(-32768, 32767)));
    case 'q': return pv::util::Value(static_cast<uint16_t>(integral(0, 65535)));
    case 'i': return pv::util::Value(static_cast<int32_t>(integral(-2147483648.0, 2147483647.0)));
    case 'u': return pv::util::Value(static_cast<uint32_t>(integral(0, 4294967295.0)));
    case 'x': return pv::util::Value(static_cast<int64_t>(integral(-9007199254740992.0, 9007199254740992.0)));
    case 't': return pv::util::Value(static_cast<uint64_t>(integral(0, 9007199254740992.0)));
    default:
        fail(ErrorCode::InvalidRequest, name + " has a type that cannot be set");
    }
    return pv::util::Value();
}
} // namespace
rust::Vec<ExportFormatRaw> export_formats()
{
    rust::Vec<ExportFormatRaw> out;
    for (auto &f : pv::data::exportFormats()) {
        ExportFormatRaw r;
        r.id = rust::String(f.id);
        r.description = rust::String(f.description);
        for (auto &e : f.extensions)
            r.extensions.push_back(rust::String(e));
        r.logic = f.supportsLogic || f.acceptsAnyData;
        r.analog = f.supportsAnalog || f.acceptsAnyData;
        r.options = format_options(f.id);
        out.push_back(std::move(r));
    }
    return out;
}
// ===========================================================================
// Import (libsigrok input modules)
// ===========================================================================
namespace {
struct InputOptionsDeleter {
    void operator()(const sr_option **o) const { sr_input_options_free(o); }
};
using InputOptions = std::unique_ptr<const sr_option *, InputOptionsDeleter>;
InputOptions input_options(const sr_input_module *module)
{
    return InputOptions(sr_input_options_get(module));
}
const sr_input_module *find_input(const std::string &format)
{
    if (format.empty())
        fail(ErrorCode::LoadFailed, "import:emptyFormat");
    const sr_input_module *module = sr_input_find(format.c_str());
    if (!module)
        fail(ErrorCode::LoadFailed, "import:unsupportedFormat");
    return module;
}
/* PXTOOL's isStrictDecimal: digits only (a leading '-' when signed), no
 * blanks, in range. */
bool strict_decimal(const std::string &text, bool is_signed, uint64_t &magnitude, bool &negative)
{
    size_t at = 0;
    negative = false;
    if (is_signed && !text.empty() && text[0] == '-') {
        negative = true;
        at = 1;
    }
    if (at >= text.size())
        return false;
    uint64_t value = 0;
    for (; at < text.size(); at++) {
        const char c = text[at];
        if (c < '0' || c > '9')
            return false;
        const uint64_t digit = static_cast<uint64_t>(c - '0');
        if (value > (UINT64_MAX - digit) / 10)
            return false;
        value = value * 10 + digit;
    }
    magnitude = value;
    return true;
}
/* Decimal text as the integer type `t`, or a refusal. */
pv::util::Value integer_text(const std::string &name, char t, const std::string &text)
{
    uint64_t m = 0;
    bool negative = false;
    const bool is_signed = t == 'n' || t == 'i' || t == 'x';
    if (!strict_decimal(text, is_signed, m, negative))
        fail(ErrorCode::InvalidRequest, name + " takes a decimal whole number");
    auto in = [&](uint64_t max_positive, uint64_t max_negative) {
        if ((negative && m > max_negative) || (!negative && m > max_positive))
            fail(ErrorCode::InvalidRequest, name + " takes a whole number in range");
    };
    switch (t) {
    case 'y': in(UINT8_MAX, 0); return pv::util::Value(static_cast<uint8_t>(m));
    case 'q': in(UINT16_MAX, 0); return pv::util::Value(static_cast<uint16_t>(m));
    case 'u': in(UINT32_MAX, 0); return pv::util::Value(static_cast<uint32_t>(m));
    case 't': return pv::util::Value(static_cast<uint64_t>(m));
    case 'n': in(32767, 32768); return pv::util::Value(static_cast<int16_t>(negative ? -static_cast<int64_t>(m) : static_cast<int64_t>(m)));
    case 'i': in(2147483647ULL, 2147483648ULL); return pv::util::Value(static_cast<int32_t>(negative ? -static_cast<int64_t>(m) : static_cast<int64_t>(m)));
    case 'x':
        in(static_cast<uint64_t>(INT64_MAX), static_cast<uint64_t>(INT64_MAX) + 1);
        return pv::util::Value(negative ? static_cast<int64_t>(0 - m) : static_cast<int64_t>(m));
    default:
        fail(ErrorCode::InvalidRequest, name + " has a type that cannot be set");
    }
    return pv::util::Value();
}
/* `v` as the value input option `o` takes: what option_raw(o, true) offers
 * (a numeric choice and a 64-bit integer come as decimal text). */
pv::util::Value import_option_value(const sr_option *o, const ExportOptionValueRaw &v)
{
    const std::string id(o->id);
    const char t = *g_variant_get_type_string(o->def);
    const bool integer = std::strchr("ynqiuxt", t) != nullptr;
    if (integer && v.kind == 3 && (o->values || t == 'x' || t == 't'))
        return integer_text("option " + id, t, std::string(v.text_value));
    return export_option_value(id, g_variant_get_type_string(o->def), v);
}
/* An option's value as option_raw(o, true) describes it. */
ExportOptionValueRaw import_value_raw(const sr_option *o, const pv::util::Value &value)
{
    ExportOptionValueRaw r;
    r.id = rust::String(o->id);
    r.kind = 3;
    r.bool_value = false;
    r.number_value = 0;
    const char t = *g_variant_get_type_string(o->def);
    if (t == 'b') {
        r.kind = 0;
        r.bool_value = value.to_bool();
    } else if (t == 's' || o->values || t == 'x' || t == 't') {
        r.text_value = rust::String(value.to_string());
    } else {
        r.kind = 2;
        r.number_value = value.to_double();
    }
    return r;
}
/* The module's defaults with `values` set over them. */
pv::data::IoOptions import_options(const sr_option *const *defs, const rust::Vec<ExportOptionValueRaw> &values)
{
    pv::data::IoOptions options(defs);
    for (const ExportOptionValueRaw &v : values) {
        const std::string id(v.id);
        const sr_option *def = nullptr;
        for (int i = 0; defs && defs[i]; i++)
            if (defs[i]->id && id == defs[i]->id)
                def = defs[i];
        if (!def || !def->def)
            fail(ErrorCode::InvalidRequest, "the format has no option " + id);
        const pv::util::Value value = import_option_value(def, v);
        try {
            options.set(id, value);
        } catch (const std::invalid_argument &) {
            fail(ErrorCode::InvalidRequest, "option " + id + " takes one of its values");
        }
    }
    return options;
}
} // namespace
rust::Vec<ImportFormatRaw> import_formats()
{
    rust::Vec<ImportFormatRaw> out;
    for (auto &f : pv::data::importFormats()) {
        ImportFormatRaw r;
        r.id = rust::String(f.id);
        r.description = rust::String(f.description);
        for (auto &e : f.extensions)
            r.extensions.push_back(rust::String(e));
        const sr_input_module *module = sr_input_find(f.id.c_str());
        InputOptions defs = input_options(module);
        for (int i = 0; defs && defs.get()[i]; i++) {
            ExportOptionRaw o;
            if (option_raw(defs.get()[i], true, o))
                r.options.push_back(std::move(o));
        }
        out.push_back(std::move(r));
    }
    return out;
}
ImportPlanRaw import_plan(rust::Str path, rust::Str format)
{
    ImportPlanRaw out;
    std::string format_id(format);
    find_input(format_id);
    // PXTOOL's on_import_file: a CSV that DSView wrote is read as csv, with
    // the sample rate and channels of its header.
    pv::data::CsvImportPlan plan;
    if (!pv::data::estimateDsViewCsvImportPlan(std::string(path), plan)) {
        out.format_id = rust::String(format_id);
        return out;
    }
    format_id = "csv";
    out.format_id = rust::String(format_id);
    InputOptions defs = input_options(find_input(format_id));
    pv::data::IoOptions options(defs.get());
    try {
        pv::data::applyDsViewCsvImportPlan(options, plan);
    } catch (const std::invalid_argument &) {
        fail(ErrorCode::LoadFailed, "import:parseFailed");
    }
    for (int i = 0; defs && defs.get()[i]; i++) {
        const sr_option *o = defs.get()[i];
        if (!o->id || !o->def)
            continue;
        const pv::util::Value value = options.value(o->id);
        if (value != pv::data::IoOptions(defs.get()).value(o->id))
            out.options.push_back(import_value_raw(o, value));
    }
    return out;
}
int32_t import_file(rust::Str path, rust::Str format, const rust::Vec<ExportOptionValueRaw> &values)
{
    Core &c = core();
    refuse_when_storing();
    const std::string file(path);
    const std::string format_id(format);
    const sr_input_module *module = find_input(format_id);
    if (file.empty())
        fail(ErrorCode::LoadFailed, "import:emptyFile");
    if (!pv::util::is_regular_file(file))
        fail(ErrorCode::LoadFailed, "import:openFailed");
    InputOptions defs = input_options(module);
    const pv::data::IoOptions options = import_options(defs.get(), values);
    if (c.session->is_working())
        c.session->stop_capture();
    Slot *previous = c.active;
    Slot *slot = add_slot(c);
    c.session->set_as_current();
    try {
        activate_slot(slot);
        const pv::data::ImportResult result =
            pv::data::InputImporter::importFile(*slot->session, format_id, file, options);
        if (!result.ok)
            fail(ErrorCode::LoadFailed, "import:" + (result.reason.empty() ? std::string("parseFailed") : result.reason));
        DeviceAgent *dev = slot->session->get_device();
        if (format_id == "csv") {
            if (result.sampleRate > 0)
                dev->set_config_uint64(SR_CONF_SAMPLERATE, result.sampleRate);
            if (result.sampleLimit > 0)
                dev->set_config_uint64(SR_CONF_LIMIT_SAMPLES, result.sampleLimit);
        }
        // PXTOOL fits the imported data to the view and starts at its left.
        if (slot->session->have_view_data()) {
            pv::model::ViewState *vs = slot->session->view_state();
            vs->auto_set_max_scale();
            vs->set_scale_offset(vs->scale(), 0);
        }
        trigger_file_opened();
    } catch (...) {
        if (c.active != previous)
            activate_slot(previous);
        destroy_slot(slot);
        throw;
    }
    push(EventKind::TriggerChanged);
    push(EventKind::SessionsChanged);
    return slot->id;
}

void store_start(bool save, rust::Str path, rust::Str format, const ExportRequestRaw &request)
{
    require_idle();
    if (!core().session->have_view_data())
        fail(ErrorCode::NoData, "there is no captured data");
    if (path.size() == 0)
        fail(ErrorCode::InvalidRequest, "no file name");
    auto store = std::make_unique<pv::StoreSession>(core().session.get());
    store->_sessionDataGetter = &core().data_getter;
    if (!save && format.size() > 0)
        store->setSelectedOutputFormatId(std::string(format));
    store->setOutputFileName(std::string(path));
    // What the export is limited to is checked before anything starts.
    const bool limited = request.has_range || request.has_channels || request.has_original;
    if (save && (limited || !request.options.empty()))
        fail(ErrorCode::InvalidRequest, "a session is saved whole");
    if (limited) {
        if (!store->IsLogicDataType())
            fail(ErrorCode::InvalidRequest, "the range, channels and original data are for logic data");
        auto *logic = static_cast<pv::data::LogicSnapshot *>(
            core().session->get_snapshot(SR_CHANNEL_LOGIC));
        const uint64_t total = logic ? logic->get_ring_sample_count() : 0;
        if (request.has_range) {
            // A negative end is unset: the range runs from or to the capture's edge.
            const double a = request.start, b = request.end;
            if (!std::isfinite(a) || !std::isfinite(b))
                fail(ErrorCode::InvalidRequest, "Data range error");
            const bool has_a = a >= 0, has_b = b >= 0;
            uint64_t lo = has_a ? static_cast<uint64_t>(a) : 0;
            uint64_t hi = has_b ? static_cast<uint64_t>(b) : 0;
            if (has_a && has_b && lo > hi)
                std::swap(lo, hi);
            if ((has_a && has_b && lo == hi) || (!has_a && has_b && hi == 0))
                fail(ErrorCode::InvalidRequest, "Data range error");
            if (lo >= total)
                fail(ErrorCode::InvalidRequest, "No data in the data range");
            store->SetDataRange(lo, hi);
        }
        if (request.has_channels) {
            std::set<int> subset;
            for (int32_t c : request.channels) {
                if (!logic || !logic->has_data(c))
                    fail(ErrorCode::InvalidRequest, "channel " + std::to_string(c) + " has no data to export");
                subset.insert(c);
            }
            if (subset.empty())
                fail(ErrorCode::InvalidRequest, "no channels selected");
            store->setExportChannels(subset);
        }
        if (request.has_original)
            store->setExportOriginalData(request.original);
    }
    if (!request.options.empty()) {
        if (format.size() == 0)
            fail(ErrorCode::InvalidRequest, "the format's options need the format named");
        std::string key(format);
        const sr_output_module *module = sr_output_find(key.data());
        if (!module)
            fail(ErrorCode::InvalidRequest, "unknown export format " + key);
        const sr_option **definitions = sr_output_options_get(module);
        try {
            pv::data::IoOptions options(definitions);
            for (const ExportOptionValueRaw &v : request.options) {
                const std::string id(v.id);
                const sr_option *def = nullptr;
                for (int i = 0; definitions && definitions[i]; i++)
                    if (definitions[i]->id && id == definitions[i]->id)
                        def = definitions[i];
                if (!def || !format_has_user_options(key))
                    fail(ErrorCode::InvalidRequest, "the format has no option " + id);
                options.set(std::string(id),
                            export_option_value(id, g_variant_get_type_string(def->def), v));
            }
            store->setSelectedOutputOptions(options);
        } catch (const std::invalid_argument &e) {
            if (definitions)
                sr_output_options_free(definitions);
            fail(ErrorCode::InvalidRequest, std::string("export option: ") + e.what());
        } catch (...) {
            if (definitions)
                sr_output_options_free(definitions);
            throw;
        }
        if (definitions)
            sr_output_options_free(definitions);
    }
    const bool ok = save ? store->save_start() : store->export_start();
    if (!ok) {
        const std::string error = store->error();
        fail(save ? ErrorCode::SaveFailed : ErrorCode::ExportFailed,
             error.empty() ? std::string("the file could not be written") : error);
    }
    core().store = std::move(store);
    core().store_is_save = save;
}

void store_cancel()
{
    if (g_core && g_core->store)
        g_core->store->cancel();
}
bool store_cancelled()
{
    return g_core && g_core->store && g_core->store->was_canceled();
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
    const std::string error = store->error();
    if (!error.empty())
        fail(core().store_is_save ? ErrorCode::SaveFailed : ErrorCode::ExportFailed, error);
}
// ---- glitch filter ----
namespace {
/* Why the filter cannot run now: 0 it can, 1 no data, 2 a capture runs,
 * 3 a loop capture, 4 the device is not a logic analyzer. */
int glitch_block(pv::data::LogicSnapshot **snapshot = nullptr)
{
    pv::SigSession *s = core().session.get();
    DeviceAgent *dev = s->get_device();
    if (!dev->have_instance() || dev->get_work_mode() != LOGIC)
        return 4;
    if (s->is_working())
        return 2;
    pv::data::LogicSnapshot *logic = s->get_view_logic_snapshot();
    if (!logic || !logic->have_data() || logic->get_sample_count() == 0)
        return 1;
    if (!logic->is_linear())
        return 3;
    if (snapshot)
        *snapshot = logic;
    return 0;
}
int glitch_channels()
{
    return std::min<int>(core().session->get_ch_num(SR_CHANNEL_LOGIC), GLITCH_FILTER_MAX_CH);
}
} // namespace
/* PXTOOL's GlitchFilterDock calls the session directly; the service layer's
 * glitch and invert calls are stubs. */
GlitchStateRaw glitch_state()
{
    pv::SigSession *s = core().session.get();
    GlitchStateRaw r;
    r.block = glitch_block();
    const pv::data::GlitchFilterConfig &cfg = s->glitch_filter_config();
    const int n = glitch_channels();
    for (int i = 0; i < n; i++) {
        GlitchChannelRaw c;
        c.index = i;
        c.invert = cfg.invert[i];
        c.enabled = cfg.enabled[i];
        c.threshold = cfg.threshold[i] > 0 ? cfg.threshold[i] : 3;
        c.mode = static_cast<int32_t>(cfg.mode[i]);
        r.channels.push_back(c);
    }
    r.applied = s->is_glitch_filter_applied();
    r.regions = s->glitch_filter_region_count();
    return r;
}

uint64_t glitch_apply(const rust::Vec<GlitchChannelRaw> &channels)
{
    require_idle();
    pv::SigSession *s = core().session.get();
    pv::data::LogicSnapshot *snap = nullptr;
    switch (glitch_block(&snap)) {
    case 1: fail(ErrorCode::NoData, "there is no logic data to filter");
    case 2: fail(ErrorCode::CaptureInProgress, "a capture is running");
    case 3: fail(ErrorCode::InvalidState, "the filter is unavailable for loop captures");
    case 4: fail(ErrorCode::InvalidState, "the glitch filter is a logic analyzer function");
    default: break;
    }
    const int total = glitch_channels();
    pv::data::GlitchFilterConfig cfg;
    for (const GlitchChannelRaw &c : channels) {
        if (c.index < 0 || c.index >= total)
            fail(ErrorCode::InvalidRequest, "the filter names a channel the device does not have");
        if (c.threshold < 1 || c.threshold > 9999)
            fail(ErrorCode::InvalidRequest, "the glitch width is 1 to 9999 samples");
        if (c.mode < 0 || c.mode > 2)
            fail(ErrorCode::InvalidRequest, "unknown glitch filter mode");
        cfg.enabled[c.index] = c.enabled;
        cfg.invert[c.index] = c.invert;
        cfg.threshold[c.index] = c.threshold;
        cfg.mode[c.index] = static_cast<pv::data::FilterMode>(c.mode);
    }
    if (!cfg.any_enabled()) {
        // PXTOOL: nothing selected with a filter applied is "undo only".
        if (!s->is_glitch_filter_applied())
            fail(ErrorCode::InvalidRequest, "no channels selected");
        s->apply_glitch_filter_undo();
        s->clear_glitch_filter();
        return 0;
    }
    // Undo the previous filter so the run starts on the captured data.
    s->apply_glitch_filter_undo();
    std::vector<pv::data::FlippedRegion> log;
    s->set_filter_in_progress(true);
    try {
        log = pv::data::GlitchFilter::apply(snap, cfg, total);
    } catch (...) {
        s->set_filter_in_progress(false);
        throw;
    }
    s->set_filter_in_progress(false);
    const uint64_t regions = log.size();
    s->finalize_glitch_filter(cfg, std::move(log));
    return regions;
}

void glitch_clear()
{
    require_idle();
    core().session->clear_glitch_filter();
}

// ---- search ----
namespace {
struct SearchSpec {
    std::map<uint16_t, std::string> pattern;
    bool edge = false;
};
/* The logic data to search, or a refusal. Searching needs a stopped capture. */
pv::data::LogicSnapshot *search_snapshot()
{
    require_idle();
    pv::data::LogicSnapshot *logic = core().session->get_view_logic_snapshot();
    if (!logic || !logic->have_data() || logic->get_sample_count() == 0)
        fail(ErrorCode::NoData, "there is no logic data to search");
    return logic;
}
/* "0 1 X R F C" per channel, channel 0 first (what the trigger takes too).
 * A channel without data is left out, as the core's search leaves it out. */
SearchSpec parse_search(pv::data::LogicSnapshot *logic, rust::Str text)
{
    SearchSpec spec;
    const std::string s(text);
    if (s.size() > 64)
        fail(ErrorCode::InvalidRequest, "the pattern has more channels than the device");
    for (size_t i = 0; i < s.size(); i++) {
        const char c = static_cast<char>(std::toupper(static_cast<unsigned char>(s[i])));
        if (c == '\0' || std::strchr("01XRFC", c) == nullptr)
            fail(ErrorCode::InvalidRequest, std::string("channel ") + std::to_string(i) +
                                                 ": a condition is one of 0 1 X R F C");
        if (c == 'X' || !logic->has_data(static_cast<int>(i)))
            continue;
        spec.pattern[static_cast<uint16_t>(i)] = std::string(1, c);
        spec.edge = spec.edge || c == 'R' || c == 'F' || c == 'C';
    }
    if (spec.pattern.empty())
        fail(ErrorCode::InvalidRequest, "the pattern needs a condition on a channel that has data");
    return spec;
}
/* The first sample after `from` (-1 for the start) that matches, or -1. */
int64_t search_forward(pv::data::LogicSnapshot *logic, SearchSpec &spec, int64_t from)
{
    const int64_t end = static_cast<int64_t>(logic->get_sample_count()) - 1;
    int64_t index = spec.edge ? std::max<int64_t>(from, 0) : from + 1;
    if (index > end || (spec.edge && index >= end))
        return -1;
    return logic->pattern_search(0, end, index, spec.pattern, true) ? index : -1;
}
/* The last sample before `from` that matches, or -1. */
int64_t search_backward(pv::data::LogicSnapshot *logic, SearchSpec &spec, int64_t from)
{
    const int64_t end = static_cast<int64_t>(logic->get_sample_count()) - 1;
    from = std::min<int64_t>(from, end + 1);
    if (from <= 0)
        return -1;
    int64_t index = from - 1;
    if (!logic->pattern_search(0, end, index, spec.pattern, false))
        return -1;
    // The core reports an edge at the sample after it; a level one past
    // the sample that held.
    return spec.edge ? index : index - 1;
}
} // namespace
int64_t search(uint64_t from, bool forward, rust::Str pattern)
{
    pv::data::LogicSnapshot *logic = search_snapshot();
    SearchSpec spec = parse_search(logic, pattern);
    const int64_t at = static_cast<int64_t>(std::min<uint64_t>(from, INT64_MAX / 2));
    const int64_t hit = forward ? search_forward(logic, spec, at) : search_backward(logic, spec, at);
    return hit < 0 ? -1 : hit;
}
SearchRaw search_all(rust::Str pattern, uint32_t limit)
{
    if (limit == 0)
        fail(ErrorCode::InvalidRequest, "the limit must be at least 1");
    pv::data::LogicSnapshot *logic = search_snapshot();
    SearchSpec spec = parse_search(logic, pattern);
    SearchRaw r;
    r.truncated = false;
    int64_t at = -1;
    for (;;) {
        const int64_t hit = search_forward(logic, spec, at);
        if (hit < 0)
            break;
        if (r.hits.size() >= limit) {
            r.truncated = true;
            break;
        }
        r.hits.push_back(static_cast<uint64_t>(hit));
        at = hit;
    }
    return r;
}

} // namespace pxbridge

namespace pxbridge {

// ===========================================================================
// Render queries (any thread)
// ===========================================================================

namespace {

constexpr int32_t RENDER_OK = 0;
constexpr int32_t RENDER_BUSY = 1;
constexpr int32_t RENDER_NO_DATA = 2;

constexpr uint8_t COLUMN_LEVEL = 1;
constexpr uint8_t COLUMN_EDGE = 2;
constexpr uint8_t COLUMN_DATA = 4;

/* Holds the render lock shared for one query, or nothing when the core is
 * busy (or not started). */
struct RenderGuard
{
    std::shared_lock<std::shared_mutex> lock;
    RenderGuard() : lock(g_render_lock, std::defer_lock)
    {
        if (g_ready.load() && g_core)
            lock.try_lock();
    }
    bool ok() const { return lock.owns_lock(); }
};

} // namespace

DataInfoRaw render_data_info()
{
    DataInfoRaw r;
    r.status = RENDER_BUSY;
    r.logic_samples = 0;
    r.samplerate = 0;
    RenderGuard guard;
    if (!guard.ok())
        return r;
    pv::SigSession *s = g_core->session.get();
    std::shared_lock<std::shared_mutex> view(s->view_data_lock());
    auto *logic = static_cast<pv::data::LogicSnapshot *>(s->get_snapshot(SR_CHANNEL_LOGIC));
    r.status = RENDER_OK;
    r.logic_samples = logic ? logic->get_ring_sample_count() : 0;
    r.samplerate = logic ? logic->samplerate() : 0;
    if (r.samplerate <= 0)
        r.samplerate = static_cast<double>(s->cur_snap_samplerate());
    return r;
}

LogicColumnsRaw render_logic_columns(int32_t channel, double start, double spc, uint32_t columns)
{
    LogicColumnsRaw r;
    r.status = RENDER_BUSY;
    r.first_level = false;
    r.sample_count = 0;
    if (!(spc > 0) || !std::isfinite(start) || columns == 0 || columns > 65535) {
        r.status = RENDER_NO_DATA;
        return r;
    }
    RenderGuard guard;
    if (!guard.ok())
        return r;
    pv::SigSession *s = g_core->session.get();
    std::shared_lock<std::shared_mutex> view(s->view_data_lock());
    auto *logic = static_cast<pv::data::LogicSnapshot *>(s->get_snapshot(SR_CHANNEL_LOGIC));
    const uint64_t n = logic ? logic->get_ring_sample_count() : 0;
    r.sample_count = n;
    r.status = RENDER_NO_DATA;
    if (n == 0 || channel < 0 || !logic->has_data(channel))
        return r;

    // Columns left of sample 0 are empty; column c covers
    // [start + c*spc, start + (c+1)*spc).
    const uint32_t first = start < 0 ? static_cast<uint32_t>(std::min<double>(columns, std::ceil(-start / spc))) : 0;
    const double first_sample = start + first * spc;
    const uint64_t start_index = static_cast<uint64_t>(std::max(0.0, std::floor(first_sample)));
    const double end = start + (static_cast<double>(columns) + 1) * spc;
    const uint64_t end_index = static_cast<uint64_t>(std::min<double>(static_cast<double>(n - 1), std::max(0.0, std::floor(end))));
    r.columns.reserve(columns);
    for (uint32_t c = 0; c < columns; c++)
        r.columns.push_back(0);
    if (first >= columns || start_index > end_index || start_index >= n)
        return r;

    const double data_end_col = (static_cast<double>(end_index) + 1) / spc - start / spc;
    const uint32_t width = static_cast<uint32_t>(std::max(0.0, std::min<double>(columns - first, std::ceil(data_end_col) - first)));
    if (width == 0)
        return r;

    std::vector<std::pair<bool, bool>> edges;
    std::vector<std::pair<uint16_t, bool>> togs;
    r.first_level = logic->get_display_edges(edges, togs, start_index, end_index,
                                             static_cast<uint16_t>(width), 0,
                                             start / spc + first, spc,
                                             static_cast<uint16_t>(channel));
    uint8_t *out = r.columns.data();
    for (uint32_t c = 0; c < width && c < edges.size(); c++) {
        uint8_t v = COLUMN_DATA;
        if (edges[c].first)
            v |= COLUMN_EDGE;
        if (edges[c].second)
            v |= COLUMN_LEVEL;
        out[first + c] = v;
    }
    r.status = RENDER_OK;
    return r;
}

AnalogColumnsRaw render_analog_columns(int32_t channel, double start, double spc, uint32_t columns)
{
    AnalogColumnsRaw r;
    r.status = RENDER_BUSY;
    r.sample_count = 0;
    if (!(spc > 0) || !std::isfinite(start) || columns == 0 || columns > 65535 || channel < 0) {
        r.status = RENDER_NO_DATA;
        return r;
    }
    RenderGuard guard;
    if (!guard.ok())
        return r;
    pv::SigSession *s = g_core->session.get();
    std::shared_lock<std::shared_mutex> view(s->view_data_lock());
    r.status = RENDER_NO_DATA;

    // One sampled value per (column, sample): a fraction of the channel's
    // range, 0 at the bottom. At most `kMaxScan` samples are read per
    // column; wider columns read evenly spaced ones (an approximation of
    // the envelope that stays cheap at any zoom).
    constexpr uint64_t kMaxScan = 256;
    uint64_t n = 0;
    std::function<float(uint64_t)> value;
    auto *dso = static_cast<pv::data::DsoSnapshot *>(s->get_snapshot(SR_CHANNEL_DSO));
    auto *analog = static_cast<pv::data::AnalogSnapshot *>(s->get_snapshot(SR_CHANNEL_ANALOG));
    if (dso && !dso->empty() && dso->has_data(channel) && dso->get_sample_count() > 0) {
        n = dso->get_sample_count();
        const uint8_t *data = dso->get_samples(0, static_cast<int64_t>(n - 1), static_cast<uint16_t>(channel));
        value = [data](uint64_t i) { return data[i] / 255.0f; };
    } else if (analog && !analog->empty() && analog->has_data(channel) && analog->get_sample_count() > 0) {
        n = analog->get_sample_count();
        const int order = analog->get_ch_order(channel);
        if (order < 0)
            return r;
        double lo = 0, hi = 0;
        if (analog->is_float()) {
            lo = analog->channel_min(order);
            hi = analog->channel_max(order);
        } else {
            const unsigned bits = std::min<unsigned>(32, analog->get_unit_bytes() * 8u);
            hi = static_cast<double>((uint64_t(1) << bits) - 1);
        }
        const double range = hi > lo ? hi - lo : 1.0;
        value = [analog, order, lo, range](uint64_t i) {
            return static_cast<float>((analog->sample_as_double(order, i) - lo) / range);
        };
    } else {
        return r;
    }
    r.sample_count = n;
    r.min.reserve(columns);
    r.max.reserve(columns);
    for (uint32_t c = 0; c < columns; c++) {
        r.min.push_back(NAN);
        r.max.push_back(NAN);
    }
    for (uint32_t c = 0; c < columns; c++) {
        const double a = start + c * spc, b = a + spc;
        if (b <= 0 || a >= static_cast<double>(n))
            continue;
        // The sample at the column's start joins it to the previous column.
        const uint64_t first = static_cast<uint64_t>(std::max(0.0, std::floor(a)));
        const uint64_t last = std::min<uint64_t>(n - 1, static_cast<uint64_t>(std::max(0.0, std::ceil(b))));
        const uint64_t span = last - first + 1;
        const uint64_t step = std::max<uint64_t>(1, span / kMaxScan);
        float lo = INFINITY, hi = -INFINITY;
        for (uint64_t i = first; i <= last; i += step) {
            const float v = value(i);
            lo = std::min(lo, v);
            hi = std::max(hi, v);
        }
        const float v = value(last);
        r.min[c] = std::min(lo, v);
        r.max[c] = std::max(hi, v);
    }
    r.status = RENDER_OK;
    return r;
}

MathColumnsRaw render_math_columns(double start, double spc, uint32_t columns)
{
    auto busy_math = [] {
        MathColumnsRaw b;
        b.status = RENDER_BUSY;
        b.sample_count = 0;
        b.zero = 0.5f;
        return b;
    };
    MathColumnsRaw r;
    r.status = RENDER_BUSY;
    r.sample_count = 0;
    r.zero = 0.5f;
    if (!(spc > 0) || !std::isfinite(start) || columns == 0 || columns > 65535) {
        r.status = RENDER_NO_DATA;
        return r;
    }
    RenderGuard guard;
    if (!guard.ok())
        return r;
    pv::SigSession *s = g_core->session.get();
    std::shared_lock<std::shared_mutex> view(s->view_data_lock());
    r.status = RENDER_NO_DATA;
    pv::model::MathTrace *trace = s->get_math_trace();
    if (!trace || !trace->enabled())
        return r;
    pv::data::MathStack *stack = trace->get_math_stack();
    const uint64_t n = stack->get_sample_num();
    if (n == 0)
        return r;
    // Lane fractions (0 at the bottom): the zero line, and a value's rise
    // above it (PXTOOL's `zero - value * scale` with the zero kept from the top).
    const double zero = 1.0 - trace->get_zero_ratio();
    const double scale = trace->get_scale();
    r.sample_count = n;
    r.zero = static_cast<float>(zero);
    r.min.reserve(columns);
    r.max.reserve(columns);
    for (uint32_t c = 0; c < columns; c++) {
        r.min.push_back(NAN);
        r.max.push_back(NAN);
    }
    // Like render_analog_columns: at most kMaxScan values per column.
    constexpr uint64_t kMaxScan = 256;
    std::vector<double> values;
    for (uint32_t c = 0; c < columns; c++) {
        const double a = start + c * spc, b = a + spc;
        if (b <= 0 || a >= static_cast<double>(n))
            continue;
        const uint64_t first = static_cast<uint64_t>(std::max(0.0, std::floor(a)));
        const uint64_t last = std::min<uint64_t>(n - 1, static_cast<uint64_t>(std::max(0.0, std::ceil(b))));
        const uint64_t span = last - first + 1;
        const uint64_t step = std::max<uint64_t>(1, span / kMaxScan);
        double lo = INFINITY, hi = -INFINITY;
        auto take = [&](const std::vector<double> &v) {
            for (double x : v) {
                if (!std::isfinite(x))
                    continue;
                lo = std::min(lo, x);
                hi = std::max(hi, x);
            }
        };
        if (!stack->read_range(first, span, values, step))
            return busy_math();
        take(values);
        if ((last - first) % step != 0) {
            if (!stack->read_range(last, 1, values, 1))
                return busy_math();
            take(values);
        }
        if (lo > hi)
            continue;
        r.min[c] = static_cast<float>(zero + lo * scale);
        r.max[c] = static_cast<float>(zero + hi * scale);
    }
    r.status = RENDER_OK;
    return r;
}

SpectrumRaw render_spectrum(uint32_t columns)
{
    SpectrumRaw r;
    r.status = RENDER_BUSY;
    r.vmax = 0;
    r.y_mode = 0;
    r.dbv_range = 100;
    r.nyquist_hz = 0;
    r.bin_hz = 0;
    r.offset = 0;
    r.scale = 1;
    r.dc_ignored = true;
    r.first_bin = 0;
    r.bins_per_column = 0;
    if (columns == 0 || columns > 65535) {
        r.status = RENDER_NO_DATA;
        return r;
    }
    RenderGuard guard;
    if (!guard.ok())
        return r;
    pv::SigSession *s = g_core->session.get();
    std::shared_lock<std::shared_mutex> view(s->view_data_lock());
    r.status = RENDER_NO_DATA;
    pv::model::SpectrumTrace *t = nullptr;
    for (auto *c : s->get_spectrum_traces())
        if (c && c->enabled())
            t = c;
    if (!t)
        return r;
    pv::data::SpectrumStack *stack = t->get_spectrum_stack();
    const uint64_t n = stack->get_sample_num();
    if (n < 2 || !stack->has_spectrum())
        return r;
    std::vector<double> bins;
    if (!stack->read_bins(0, n / 2 + 1, bins)) {
        r.status = RENDER_BUSY;
        return r;
    }
    if (bins.empty())
        return r;
    double vdiv = 0, factor = 0;
    for (auto *sig : s->get_signals()) {
        if (sig && sig->get_index() == t->get_index())
            if (auto *dso = as_dso(sig)) {
                vdiv = static_cast<double>(dso->get_vDialValue());
                factor = static_cast<double>(dso->get_factor());
            }
    }
    const double full_size = static_cast<double>(n / 2);
    const double view_off = full_size * t->get_offset();
    const double view_size = full_size * t->get_scale();
    const double rate = static_cast<double>(s->cur_snap_samplerate());
    r.vmax = pv::data::fft_vmax(vdiv, factor, DS_CONF_DSO_HDIVS);
    r.y_mode = t->view_mode();
    r.dbv_range = t->dbv_range();
    r.bin_hz = rate / (static_cast<double>(n) * stack->get_sample_interval());
    r.nyquist_hz = r.bin_hz * static_cast<double>(n) / 2.0;
    r.offset = t->get_offset();
    r.scale = t->get_scale();
    r.dc_ignored = stack->dc_ignored();
    r.first_bin = view_off;
    r.bins_per_column = view_size / columns;
    const auto cols = pv::data::reduce_columns(bins, view_off, r.bins_per_column, columns, r.dc_ignored);
    r.min.reserve(columns);
    r.max.reserve(columns);
    for (const auto &c : cols) {
        r.min.push_back(static_cast<float>(c.min));
        r.max.push_back(static_cast<float>(c.max));
    }
    r.status = RENDER_OK;
    return r;
}

XyPointsRaw render_xy_points(uint32_t max_points)
{
    XyPointsRaw r;
    r.status = RENDER_BUSY;
    if (max_points == 0 || max_points > (1u << 24)) {
        r.status = RENDER_NO_DATA;
        return r;
    }
    RenderGuard guard;
    if (!guard.ok())
        return r;
    pv::SigSession *s = g_core->session.get();
    std::shared_lock<std::shared_mutex> view(s->view_data_lock());
    r.status = RENDER_NO_DATA;
    pv::model::LissajousTrace *t = s->get_lissajous_trace();
    if (!t || !t->enabled())
        return r;
    auto *dso = static_cast<pv::data::DsoSnapshot *>(s->get_snapshot(SR_CHANNEL_DSO));
    if (!dso || dso->empty() || dso->get_channel_num() < 2)
        return r;
    const int xi = t->xIndex(), yi = t->yIndex();
    if (!dso->has_data(xi) || !dso->has_data(yi))
        return r;
    const uint64_t n = pv::model::lissajous_sample_count(dso->get_sample_count(), t->percent());
    if (n == 0)
        return r;
    const uint8_t *dx = dso->get_samples(0, static_cast<int64_t>(n - 1), static_cast<uint16_t>(xi));
    const uint8_t *dy = dso->get_samples(0, static_cast<int64_t>(n - 1), static_cast<uint16_t>(yi));
    if (!dx || !dy)
        return r;
    const uint64_t step = pv::model::decimate_xy(n, max_points);
    r.points.reserve(static_cast<size_t>(((n + step - 1) / step) * 2));
    for (uint64_t i = 0; i < n; i += step) {
        r.points.push_back(dx[i]);
        r.points.push_back(dy[i]);
    }
    r.status = RENDER_OK;
    return r;
}

AnnSpansRaw render_decode_spans(rust::Str instance_id, int32_t row, double start, double spc,
                                uint32_t columns, uint32_t max_spans)
{
    AnnSpansRaw r;
    r.status = RENDER_BUSY;
    r.min_len = 0;
    r.max_len = 0;
    if (!(spc > 0) || !std::isfinite(start) || row < 0) {
        r.status = RENDER_NO_DATA;
        return r;
    }
    RenderGuard guard;
    if (!guard.ok())
        return r;
    r.status = RENDER_NO_DATA;
    pv::model::DecodeTrace *trace = nullptr;
    const std::string id(instance_id);
    for (auto *t : g_core->session->get_decode_signals())
        if (t && decoder_instance_id(t) == id)
            trace = t;
    if (!trace)
        return r;
    pv::data::DecoderStack *stack = trace->decoder();
    // `row` is a lane: drawn only when it and its layer are shown
    // (PXTOOL DecodeTrace::paint_mid).
    const std::vector<LaneRef> lanes = decoder_lanes(stack);
    if (static_cast<size_t>(row) >= lanes.size())
        return r;
    const LaneRef &lane = lanes[static_cast<size_t>(row)];
    if (!lane.shown || !(*std::next(stack->stack().begin(), lane.layer))->shown())
        return r;
    const uint64_t n = stack->row_annotation_size(lane.row);
    r.status = RENDER_OK;
    r.min_len = stack->get_min_annotation(lane.row);
    r.max_len = stack->get_max_annotation(lane.row);
    // The channels of every decoder in the stack, for the marks PXTOOL draws
    // on them (DecodeTrace::draw_annotation, LogicSignal::paint_mark).
    for (auto *dec : stack->stack()) {
        for (const srd_channel *probe : dec->binded_probe_list()) {
            AnnProbeRaw p;
            p.channel = dec->binded_probe_index(probe);
            p.kind = dec->get_channel_type(probe);
            if (p.channel >= 0)
                r.probes.push_back(p);
        }
    }
    if (n == 0)
        return r;

    const double view_end = start + columns * spc;
    pv::data::decode::Annotation ann;
    // The first annotation that ends at or after `at` (ends rise with starts
    // within a row).
    auto first_ending_after = [&](double at, uint64_t lo) {
        uint64_t hi = n;
        while (lo < hi) {
            const uint64_t mid = lo + (hi - lo) / 2;
            if (stack->row_annotation(lane.row, mid, &ann) && static_cast<double>(ann.end_sample()) < at)
                lo = mid + 1;
            else
                hi = mid;
        }
        return lo;
    };

    uint64_t i = first_ending_after(start, 0);
    while (i < n && r.spans.size() < max_spans) {
        if (!stack->row_annotation(lane.row, i, &ann))
            break;
        const double s0 = static_cast<double>(ann.start_sample());
        const double s1 = static_cast<double>(ann.end_sample());
        if (s0 > view_end)
            break;
        AnnSpanRaw span;
        span.start = ann.start_sample();
        span.end = ann.end_sample();
        span.ann_class = ann.type();
        if ((s1 - s0) / spc >= 1.0) {
            span.dense = false;
            for (auto &text : ann.annotations())
                span.texts.push_back(rust::String(text));
            r.spans.push_back(std::move(span));
            i++;
            continue;
        }
        // Narrower than a column: one dense span per column, merged with
        // the one before when they touch; skip to the next column.
        const double col = std::floor((s0 - start) / spc);
        const double next = start + (col + 1) * spc;
        span.dense = true;
        if (!r.spans.empty() && r.spans.back().dense &&
            static_cast<double>(r.spans.back().end) >= start + col * spc - spc) {
            r.spans.back().end = std::max<uint64_t>(r.spans.back().end, static_cast<uint64_t>(next));
        } else {
            span.end = static_cast<uint64_t>(std::max(s1, next));
            r.spans.push_back(std::move(span));
        }
        i = std::max(i + 1, first_ending_after(next, i + 1));
    }
    return r;
}

} // namespace pxbridge
