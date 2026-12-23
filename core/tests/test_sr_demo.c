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
 * Capture from the libsigrok "virtual-demo" device in logic mode through
 * the ds_* API and check that the requested number of samples arrives,
 * followed by exactly one SR_DF_END, and that the demo does not report the
 * advanced-trigger capability (PXTOOL's demo does not list it).
 * Usage: test_sr_demo <resources dir containing demo/>
 */

#include <string.h>
#include <glib.h>
#include "libsigrok-internal.h"
#include "test_util.h"

#define LIMIT_SAMPLES (64 * 1024)
#define SAMPLERATE    (1000 * 1000)

static GMutex lock;
static GCond cond;
static int task_end_event;
static guint64 logic_bytes;
static unsigned int logic_packets, header_packets, end_packets;

static void on_event(int event)
{
    g_mutex_lock(&lock);
    if (event == DS_EV_COLLECT_TASK_END || event == DS_EV_COLLECT_TASK_END_BY_ERROR ||
        event == DS_EV_COLLECT_TASK_END_BY_DETACHED) {
        task_end_event = event;
        g_cond_signal(&cond);
    }
    g_mutex_unlock(&lock);
}

static void on_data(const struct sr_dev_inst *sdi, const struct sr_datafeed_packet *packet)
{
    (void)sdi;
    g_mutex_lock(&lock);
    switch (packet->type) {
    case SR_DF_HEADER:
        header_packets++;
        break;
    case SR_DF_LOGIC: {
        const struct sr_datafeed_logic *logic = packet->payload;
        logic_packets++;
        logic_bytes += logic->length;
        break;
    }
    case SR_DF_END:
        end_packets++;
        break;
    default:
        break;
    }
    g_mutex_unlock(&lock);
}

static int enabled_channels(void)
{
    struct ds_device_full_info info;
    memset(&info, 0, sizeof(info));
    if (ds_get_actived_device_info(&info) != SR_OK || !info.di)
        return -1;
    int n = 0;
    for (GSList *l = info.di->channels; l; l = l->next) {
        const struct sr_channel *ch = l->data;
        n += ch->enabled ? 1 : 0;
    }
    return n;
}

int main(int argc, char **argv)
{
    REQUIRE(argc == 2);
    ds_set_user_data_dir(argv[1]);
    ds_set_firmware_resource_dir(argv[1]);
    ds_set_event_callback(on_event);
    ds_set_datafeed_callback(on_data);
    REQUIRE(ds_lib_init() == SR_OK);

    struct ds_device_base_info *list = NULL;
    int count = 0;
    REQUIRE(ds_get_device_list(&list, &count) == SR_OK);
    ds_device_handle demo = 0;
    for (int i = 0; i < count; i++) {
        printf("device %d: %s\n", i, list[i].name);
        if (!demo && strstr(list[i].name, "Demo"))
            demo = list[i].handle;
    }
    free(list);
    REQUIRE(demo != 0);
    REQUIRE(ds_active_device(demo) == SR_OK);

    struct ds_device_full_info info;
    REQUIRE(ds_get_actived_device_info(&info) == SR_OK);
    CHECK_MSG(strcmp(info.driver_name, "virtual-demo") == 0, "driver '%s'", info.driver_name);
    if (ds_get_actived_device_mode() != LOGIC)
        REQUIRE(ds_set_actived_device_config(NULL, NULL, SR_CONF_DEVICE_MODE,
            g_variant_new_int16(LOGIC)) == SR_OK);
    CHECK(ds_get_actived_device_mode() == LOGIC);
    /* PXTOOL's demo answers SR_CONF_HAVE_ADVANCED_TRIGGER in config_get but
     * leaves it out of its option list, which is what the capability checks,
     * so the advanced trigger is not offered on the demo. */
    CHECK(ds_actived_device_supports_capability(DS_DEVICE_CAP_ADVANCED_TRIGGER) == 0);

    /* The random generator honours LIMIT_SAMPLES; the file patterns
     * (demo/logic/<name>.demo) bring their own length. */
    REQUIRE(ds_set_actived_device_config(NULL, NULL, SR_CONF_PATTERN_MODE,
        g_variant_new_string("random")) == SR_OK);
    REQUIRE(ds_set_actived_device_config(NULL, NULL, SR_CONF_SAMPLERATE,
        g_variant_new_uint64(SAMPLERATE)) == SR_OK);
    REQUIRE(ds_set_actived_device_config(NULL, NULL, SR_CONF_LIMIT_SAMPLES,
        g_variant_new_uint64(LIMIT_SAMPLES)) == SR_OK);

    GVariant *v = NULL;
    REQUIRE(ds_get_actived_device_config(NULL, NULL, SR_CONF_LIMIT_SAMPLES, &v) == SR_OK && v);
    CHECK(g_variant_get_uint64(v) == LIMIT_SAMPLES);
    g_variant_unref(v);

    int nch = enabled_channels();
    REQUIRE(nch > 0);

    REQUIRE(ds_start_collect() == SR_OK);
    gint64 deadline = g_get_monotonic_time() + 20 * G_TIME_SPAN_SECOND;
    g_mutex_lock(&lock);
    while (!task_end_event)
        if (!g_cond_wait_until(&cond, &lock, deadline))
            break;
    int ended = task_end_event;
    g_mutex_unlock(&lock);
    if (!ended)
        ds_stop_collect();
    CHECK_MSG(ended == DS_EV_COLLECT_TASK_END, "collect ended with event %d", ended);

    /* Wait for the collect thread to be gone before checking the totals. */
    for (int i = 0; i < 200 && ds_is_collecting(); i++)
        g_usleep(10 * 1000);
    CHECK(!ds_is_collecting());

    printf("%d channels, %u logic packets, %llu bytes, %u end\n", nch, logic_packets,
        (unsigned long long)logic_bytes, end_packets);
    CHECK(logic_packets > 0);
    /* Cross-format logic data: one bit per channel per sample. */
    CHECK_MSG(logic_bytes * 8 / (guint64)nch == LIMIT_SAMPLES,
        "got %llu samples per channel, expected %d",
        (unsigned long long)(logic_bytes * 8 / (guint64)nch), LIMIT_SAMPLES);
    CHECK(end_packets == 1);

    REQUIRE(ds_lib_exit() == SR_OK);
    return TEST_RESULT();
}
