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

#include <atomic>
#include <memory>
#include <stdexcept>
#include <string>

#include <QCoreApplication>
#include <QMetaObject>

#include <libsigrok.h>
#include <libsigrokdecode.h>

#include "pv/sigsession.h"
#include "pv/api/session_service.h"

namespace pxbridge {

namespace {

class SessionCallback : public ISessionCallback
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

struct Core
{
    std::unique_ptr<QCoreApplication> app;
    std::unique_ptr<pv::SigSession> session;
    std::unique_ptr<SessionCallback> callback;
};

Core *g_core = nullptr;
int g_argc = 1;
char g_arg0[] = "pxstudio-core";
char *g_argv[] = {g_arg0, nullptr};

} // namespace

void init_core(const CoreOptions &options)
{
    if (g_core)
        throw std::runtime_error("the core is initialised already");

    auto *core = new Core();
    core->app.reset(new QCoreApplication(g_argc, g_argv));

    const std::string resource_dir(options.resource_dir);
    const std::string lib_dir(options.lib_dir);
    ds_set_user_data_dir(resource_dir.c_str());

    core->callback.reset(new SessionCallback());
    core->session.reset(new pv::SigSession());
    core->session->set_callback(core->callback.get());
    if (!core->session->init())
        throw std::runtime_error("libsigrok failed to initialise");
    const std::string firmware_dir = resource_dir + "/res";
    ds_set_firmware_resource_dir(firmware_dir.c_str());

    if (srd_init(lib_dir.c_str()) != SRD_OK)
        throw std::runtime_error("libsigrokdecode failed to initialise");
    if (srd_decoder_load_all() != SRD_OK)
        throw std::runtime_error("the C decoder plugins failed to load");

    if (!core->session->set_default_device())
        throw std::runtime_error("no default device");

    g_core = core;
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

rust::Vec<DeviceEntry> device_list()
{
    rust::Vec<DeviceEntry> out;
    int count = 0;
    int active = -1;
    ds_device_base_info *array = g_core->session->get_device_list(count, active);
    for (int i = 0; array && i < count; i++) {
        DeviceEntry e;
        e.id = rust::String(std::to_string((uint64_t)array[i].handle));
        e.name = rust::String(array[i].name);
        e.active = (i == active);
        out.push_back(std::move(e));
    }
    if (array)
        free(array);
    return out;
}

} // namespace pxbridge
