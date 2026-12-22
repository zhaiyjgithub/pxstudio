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
 * The deterministic session behind the golden .dsl: the demo device's "protocol"
 * logic pattern (a replay of a fixed file, no random numbers), 1 MHz (the pattern file sets the length),
 * a UART and an I2C decoder, saved by pv::StoreSession. Shared by the generator
 * (which writes the golden file) and test_file_compat (which saves again and compares).
 * Only the event spin below uses Qt; it moves to the pv::util event loop when Qt goes.
 */
#ifndef PXCORE_TEST_GOLDEN_FIXTURE_H
#define PXCORE_TEST_GOLDEN_FIXTURE_H

#include <cstdio>
#include <string>
#include <QCoreApplication>
#include <QElapsedTimer>
#include <QJsonArray>
#include <QJsonDocument>
#include <libsigrok.h>
#include <libsigrokdecode.h>
#include "pv/sigsession.h"
#include "pv/storesession.h"
#include "pv/data/logicsnapshot.h"
#include "pv/interface/icallbacks.h"
#include "pv/config/appconfig.h"

namespace golden {

class FixtureCallback : public ISessionCallback
{
public:
    void session_error() override {}
    void session_save() override {}
    void data_updated() override {}
    void update_capture() override {}
    void cur_snap_samplerate_changed() override {}
    void signals_changed() override {}
    void receive_trigger(quint64) override {}
    void frame_ended() override {}
    void frame_began() override {}
    void show_region(uint64_t, uint64_t, bool) override {}
    void show_wait_trigger() override {}
    void repeat_hold(int) override {}
    void decode_done() override {}
    void receive_data_len(quint64) override {}
    void receive_header() override {}
    void trigger_message(int) override {}
    void delay_prop_msg(QString) override {}
};

class FixtureSink : public IMessageSink
{
public:
    void post_message(int, const QString &) override {}
};

class FixtureDataGetter : public ISessionDataGetter
{
public:
    explicit FixtureDataGetter(std::string session) : _session(std::move(session)) {}
    bool genSessionData(std::string &str) override
    {
        str = _session;
        return true;
    }

private:
    std::string _session;
};

template <typename Pred>
inline bool spin_until(Pred pred, int timeout_ms)
{
    QElapsedTimer t;
    t.start();
    while (!pred()) {
        if (t.elapsed() > timeout_ms)
            return false;
        QCoreApplication::processEvents(QEventLoop::AllEvents, 20);
    }
    return true;
}

/*
 * Starts libsigrokdecode once per process. A session can be created and destroyed
 * more than once afterwards.
 */
inline bool init_decoders(const std::string &resources_dir, const std::string &lib_dir)
{
    static bool done = false, ok = false;
    if (!done) {
        done = true;
        ds_set_user_data_dir(resources_dir.c_str());
        ok = srd_init(lib_dir.c_str()) == SRD_OK && srd_decoder_load_all() == SRD_OK;
        if (!ok)
            fprintf(stderr, "fixture: libsigrokdecode did not start\n");
    }
    return ok;
}

// Saves `session`'s capture to `path` with `session_entry` as the file's session entry.
inline bool store_to(pv::SigSession &session, const std::string &session_entry, const std::string &path)
{
    FixtureDataGetter getter(session_entry);
    pv::StoreSession saver(&session);
    saver._sessionDataGetter = &getter;
    saver.setOutputFileName(QString::fromUtf8(path.c_str()));
    if (!saver.save_start()) {
        fprintf(stderr, "fixture: save_start failed: %s\n", qPrintable(saver.error()));
        return false;
    }
    saver.wait();
    if (!saver.error().isEmpty()) {
        fprintf(stderr, "fixture: save error: %s\n", qPrintable(saver.error()));
        return false;
    }
    return true;
}

/*
 * Captures the fixture and saves it to `dsl_path`; `session_entry` becomes the file's
 * "session" entry. Needs a QCoreApplication. Returns false (and prints why) on failure.
 */
inline bool save_fixture(const std::string &resources_dir, const std::string &lib_dir,
                         const std::string &session_entry, const std::string &dsl_path)
{
    if (!init_decoders(resources_dir, lib_dir))
        return false;
    FixtureCallback callback;
    FixtureSink sink;
    bool ok = false;
    {
        pv::SigSession session;
        session.set_callback(&callback);
        session.set_message_sink(&sink);
        do {
            if (!session.init() || !session.set_default_device()) {
                fprintf(stderr, "fixture: no demo device\n");
                break;
            }
            DeviceAgent *dev = session.get_device();
            if (dev->get_work_mode() != LOGIC && !session.switch_work_mode(LOGIC))
                break;
            if (!dev->set_config_string(SR_CONF_PATTERN_MODE, "protocol")
                || !dev->set_config_uint64(SR_CONF_SAMPLERATE, 1000000)
                || !dev->set_config_uint64(SR_CONF_LIMIT_SAMPLES, 65536)) {
                fprintf(stderr, "fixture: cannot configure the demo device\n");
                break;
            }
            session.init_signals();
            if (!session.start_capture(false)
                || !spin_until([&]() { return !session.is_working(); }, 30000)) {
                fprintf(stderr, "fixture: capture failed\n");
                break;
            }
            if (!session.get_view_logic_snapshot()
                || session.get_view_logic_snapshot()->get_ring_sample_count() == 0) {
                fprintf(stderr, "fixture: no samples captured\n");
                break;
            }
            pv::StoreSession store(&session);
            const char *decoders = R"([
                {"id": "uart_c", "channel": [{"rx": 0}], "options": {"baudrate": 115200},
                 "stacked decoders": [], "label": "UART"},
                {"id": "i2c_c", "channel": [{"scl": 1}, {"sda": 2}], "options": {},
                 "stacked decoders": [], "label": "I2C"}
            ])";
            QJsonArray dec_array = QJsonDocument::fromJson(decoders).array();
            if (!store.load_decoders(dec_array)) {
                fprintf(stderr, "fixture: decoders did not load\n");
                break;
            }
            ok = store_to(session, session_entry, dsl_path);
        } while (false);
        session.uninit();
    }
    return ok;
}

/*
 * Opens a saved file as a device, replays it into a session and saves what was read to
 * `out_path`. `samples` receives the number of samples that were read.
 */
inline bool resave_file(const std::string &resources_dir, const std::string &lib_dir,
                        const std::string &in_path, const std::string &session_entry,
                        const std::string &out_path, uint64_t &samples)
{
    if (!init_decoders(resources_dir, lib_dir))
        return false;
    FixtureCallback callback;
    FixtureSink sink;
    bool ok = false;
    {
        pv::SigSession session;
        session.set_callback(&callback);
        session.set_message_sink(&sink);
        do {
            if (!session.init() || !session.set_default_device())
                break;
            DeviceAgent *dev = session.get_device();
            for (GSList *l = dev->get_channels(); l; l = l->next)
                dev->enable_probe(static_cast<sr_channel *>(l->data), true);
            if (!session.set_file(QString::fromUtf8(in_path.c_str()))) {
                fprintf(stderr, "fixture: set_file failed\n");
                break;
            }
            if (!session.start_capture(true)
                || !spin_until([&]() { return !session.is_working(); }, 30000)) {
                fprintf(stderr, "fixture: replay failed\n");
                break;
            }
            pv::data::LogicSnapshot *snap = session.get_view_logic_snapshot();
            if (!snap)
                break;
            samples = snap->get_ring_sample_count();
            ok = store_to(session, session_entry, out_path);
        } while (false);
        session.uninit();
    }
    return ok;
}

} // namespace golden

#endif // PXCORE_TEST_GOLDEN_FIXTURE_H
