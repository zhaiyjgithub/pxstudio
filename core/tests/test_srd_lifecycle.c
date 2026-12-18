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
 * Lifecycle smoke test for every loaded C decoder: create an instance with
 * default options, start the session, feed a short buffer of idle samples,
 * end and destroy it. Decoders whose input is not "logic" are put on top of
 * a stack of decoders that produces their input from logic.
 * Usage: test_srd_lifecycle <plugin base dir>
 */

#include <string.h>
#include <glib.h>
#include "libsigrokdecode.h"
#include "test_util.h"

#define IDLE_SAMPLES 4096
#define MAX_CHANNELS 64

static guint64 n_outputs;

static void on_output(struct srd_proto_data *p, void *cb_data)
{
    (void)p;
    (void)cb_data;
    n_outputs++;
}

static gboolean has_input(const struct srd_decoder *dec, const char *input)
{
    for (const GSList *l = dec->inputs; l; l = l->next)
        if (strcmp(l->data, input) == 0)
            return TRUE;
    return FALSE;
}

static gboolean has_output(const struct srd_decoder *dec, const char *output)
{
    for (const GSList *l = dec->outputs; l; l = l->next)
        if (strcmp(l->data, output) == 0)
            return TRUE;
    return FALSE;
}

#define MAX_STACK 6

/*
 * Fill chain[0..n) with a decoder stack whose top is chain[0] and whose
 * bottom takes logic input. Returns n, or 0 if no such stack exists.
 */
static int build_chain(const struct srd_decoder **chain, int depth)
{
    const struct srd_decoder *top = chain[depth - 1];
    if (has_input(top, "logic"))
        return depth;
    if (depth >= MAX_STACK || !top->inputs)
        return 0;
    const char *input = top->inputs->data;
    for (const GSList *l = srd_decoder_list(); l; l = l->next) {
        const struct srd_decoder *dec = l->data;
        gboolean used = FALSE;
        for (int i = 0; i < depth; i++)
            used = used || chain[i] == dec;
        if (used || !has_output(dec, input))
            continue;
        chain[depth] = dec;
        int n = build_chain(chain, depth + 1);
        if (n)
            return n;
    }
    return 0;
}

static int map_all_channels(struct srd_decoder_inst *di, const struct srd_decoder *dec)
{
    GHashTable *ch = g_hash_table_new_full(g_str_hash, g_str_equal, g_free,
        (GDestroyNotify)g_variant_unref);
    int n = 0;
    for (const GSList *l = dec->channels; l; l = l->next, n++) {
        const struct srd_channel *c = l->data;
        g_hash_table_insert(ch, g_strdup(c->id), g_variant_ref_sink(g_variant_new_int32(n)));
    }
    for (const GSList *l = dec->opt_channels; l; l = l->next, n++) {
        const struct srd_channel *c = l->data;
        g_hash_table_insert(ch, g_strdup(c->id), g_variant_ref_sink(g_variant_new_int32(n)));
    }
    int ret = n ? srd_inst_channel_set_all(di, ch) : SRD_OK;
    g_hash_table_destroy(ch);
    return ret == SRD_OK ? n : -1;
}

/* Returns TRUE on success; failures are reported by the caller. */
static gboolean run_one(const struct srd_decoder *dec, char **what)
{
    struct srd_session *s = NULL;
    char *err = NULL;
    const struct srd_decoder *chain[MAX_STACK] = { dec };
    int depth = build_chain(chain, 1);
    if (!depth) {
        *what = g_strdup_printf("no decoder stack provides input '%s'",
            dec->inputs ? (const char *)dec->inputs->data : "");
        return FALSE;
    }
    const struct srd_decoder *bottom_dec = chain[depth - 1];

    if (srd_session_new(&s) != SRD_OK) {
        *what = g_strdup("srd_session_new failed");
        return FALSE;
    }

    struct srd_decoder_inst *bottom = srd_inst_new(s, bottom_dec->id, NULL);
    if (!bottom) {
        *what = g_strdup_printf("srd_inst_new(%s) failed", bottom_dec->id);
        srd_session_destroy(s);
        return FALSE;
    }
    struct srd_decoder_inst *below = bottom;
    for (int i = depth - 2; i >= 0; i--) {
        struct srd_decoder_inst *above = srd_inst_new(s, chain[i]->id, NULL);
        if (!above || srd_inst_stack(s, below, above) != SRD_OK) {
            *what = g_strdup_printf("cannot stack %s on %s", chain[i]->id, chain[i + 1]->id);
            srd_session_destroy(s);
            return FALSE;
        }
        below = above;
    }

    int nch = map_all_channels(bottom, bottom_dec);
    if (nch < 0 || nch > MAX_CHANNELS) {
        *what = g_strdup_printf("cannot map %d channels", nch);
        srd_session_destroy(s);
        return FALSE;
    }

    srd_session_metadata_set(s, SRD_CONF_SAMPLERATE, g_variant_new_uint64(10000000));
    srd_pd_output_callback_add(s, SRD_OUTPUT_ANN, on_output, NULL);
    srd_pd_output_callback_add(s, SRD_OUTPUT_PROTO, on_output, NULL);
    srd_pd_output_callback_add(s, SRD_OUTPUT_BINARY, on_output, NULL);
    srd_pd_output_callback_add(s, SRD_OUTPUT_META, on_output, NULL);
    srd_pd_output_callback_add(s, SRD_OUTPUT_LOGIC, on_output, NULL);

    if (srd_session_start(s, &err) != SRD_OK) {
        *what = g_strdup_printf("srd_session_start: %s", err ? err : "?");
        g_free(err);
        srd_session_destroy(s);
        return FALSE;
    }

    /* Idle high, then idle low on every channel. */
    static uint8_t high[IDLE_SAMPLES / 8], low[IDLE_SAMPLES / 8];
    memset(high, 0xff, sizeof(high));
    memset(low, 0x00, sizeof(low));
    const uint8_t *inbuf[MAX_CHANNELS];
    uint8_t cst[MAX_CHANNELS];
    gboolean ok = TRUE;
    for (int chunk = 0; chunk < 2 && ok; chunk++) {
        for (int i = 0; i < MAX_CHANNELS; i++) {
            inbuf[i] = chunk == 0 ? high : low;
            cst[i] = chunk == 0;
        }
        uint64_t start = (uint64_t)chunk * IDLE_SAMPLES;
        if (srd_session_send(s, start, start + IDLE_SAMPLES, inbuf, cst, IDLE_SAMPLES, &err) != SRD_OK) {
            *what = g_strdup_printf("srd_session_send: %s", err ? err : "?");
            g_free(err);
            ok = FALSE;
        }
    }
    if (ok && srd_session_end(s, &err) != SRD_OK) {
        *what = g_strdup_printf("srd_session_end: %s", err ? err : "?");
        g_free(err);
        ok = FALSE;
    }
    if (srd_session_destroy(s) != SRD_OK && ok) {
        *what = g_strdup("srd_session_destroy failed");
        ok = FALSE;
    }
    return ok;
}

int main(int argc, char **argv)
{
    REQUIRE(argc == 2);
    REQUIRE(srd_init(argv[1]) == SRD_OK);
    REQUIRE(srd_decoder_load_all() == SRD_OK);

    int total = 0, stacked = 0;
    for (const GSList *l = srd_decoder_list(); l; l = l->next) {
        const struct srd_decoder *dec = l->data;
        char *what = NULL;
        total++;
        stacked += !has_input(dec, "logic");
        gboolean ok = run_one(dec, &what);
        CHECK_MSG(ok, "%s: %s", dec->id, what ? what : "failed");
        g_free(what);
    }

    REQUIRE(srd_exit() == SRD_OK);
    printf("%d decoders exercised (%d stacked), %llu outputs\n", total, stacked,
        (unsigned long long)n_outputs);
    CHECK(total > 0);
    return TEST_RESULT();
}
