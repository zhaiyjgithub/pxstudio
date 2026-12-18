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
 * Decode "Az" (8N1, 100 kbaud, 10 samples per bit at 1 MHz) through uart_c
 * and check the RX data annotations and the RX binary dump.
 * Usage: test_srd_uart <plugin base dir>
 */

#include <string.h>
#include <glib.h>
#include "libsigrokdecode.h"
#include "test_util.h"

/* uart_c annotation and binary classes (see c_decoders/uart_c.c). */
enum { UART_ANN_RX_DATA = 2, UART_ANN_RX_START = 4, UART_ANN_RX_STOP = 10 };
enum { UART_BIN_RX = 0 };

#define MAX_EVENTS 64

struct ann_event {
    uint64_t ss, es;
    int cls;
    char text[64];
};

static struct ann_event anns[MAX_EVENTS];
static int n_anns;
static GByteArray *rx_bytes;
static int n_bin_rx;

static void on_ann(struct srd_proto_data *p, void *cb_data)
{
    (void)cb_data;
    const struct srd_proto_data_annotation *a = p->data;
    if (n_anns >= MAX_EVENTS)
        return;
    struct ann_event *e = &anns[n_anns++];
    e->ss = p->start_sample;
    e->es = p->end_sample;
    e->cls = a->ann_class;
    g_strlcpy(e->text, a->ann_text && a->ann_text[0] ? a->ann_text[0] : "", sizeof(e->text));
}

static void on_binary(struct srd_proto_data *p, void *cb_data)
{
    (void)cb_data;
    const struct srd_proto_data_binary *b = p->data;
    if (b->bin_class == UART_BIN_RX) {
        n_bin_rx++;
        g_byte_array_append(rx_bytes, b->data, (guint)b->size);
    }
}

static const struct ann_event *nth_of_class(int cls, int n)
{
    for (int i = 0; i < n_anns; i++)
        if (anns[i].cls == cls && n-- == 0)
            return &anns[i];
    return NULL;
}

static int count_of_class(int cls)
{
    int c = 0;
    for (int i = 0; i < n_anns; i++)
        c += anns[i].cls == cls;
    return c;
}

int main(int argc, char **argv)
{
    REQUIRE(argc == 2);
    char *err = NULL;
    rx_bytes = g_byte_array_new();

    REQUIRE(srd_init(argv[1]) == SRD_OK);
    REQUIRE(srd_decoder_load_all() == SRD_OK);

    struct srd_session *s = NULL;
    REQUIRE(srd_session_new(&s) == SRD_OK);

    GHashTable *opt = g_hash_table_new_full(g_str_hash, g_str_equal, g_free,
        (GDestroyNotify)g_variant_unref);
    g_hash_table_insert(opt, g_strdup("baudrate"), g_variant_ref_sink(g_variant_new_int64(100000)));
    struct srd_decoder_inst *di = srd_inst_new(s, "uart_c", opt);
    g_hash_table_destroy(opt);
    REQUIRE(di != NULL);

    GHashTable *ch = g_hash_table_new_full(g_str_hash, g_str_equal, g_free,
        (GDestroyNotify)g_variant_unref);
    g_hash_table_insert(ch, g_strdup("rx"), g_variant_ref_sink(g_variant_new_int32(0)));
    REQUIRE(srd_inst_channel_set_all(di, ch) == SRD_OK);
    g_hash_table_destroy(ch);

    /* Only reaches instances that already exist, so set it after srd_inst_new. */
    REQUIRE(srd_session_metadata_set(s, SRD_CONF_SAMPLERATE, g_variant_new_uint64(1000000)) == SRD_OK);
    REQUIRE(srd_pd_output_callback_add(s, SRD_OUTPUT_ANN, on_ann, NULL) == SRD_OK);
    REQUIRE(srd_pd_output_callback_add(s, SRD_OUTPUT_BINARY, on_binary, NULL) == SRD_OK);
    if (srd_session_start(s, &err) != SRD_OK) {
        fprintf(stderr, "srd_session_start: %s\n", err ? err : "?");
        return 1;
    }

    /* 'A' at sample 50 and 'z' at sample 180, LSB first, idle high around them. */
    enum { N = 400, SPB = 10 };
    static const char msg[] = "Az";
    const int frame_start[2] = { 50, 180 };
    uint8_t bits[N];
    memset(bits, 1, sizeof(bits));
    for (int c = 0; c < 2; c++) {
        int frame[10] = { 0 };
        for (int b = 0; b < 8; b++)
            frame[b + 1] = (msg[c] >> b) & 1;
        frame[9] = 1;
        for (int f = 0; f < 10; f++)
            for (int k = 0; k < SPB; k++)
                bits[frame_start[c] + f * SPB + k] = (uint8_t)frame[f];
    }
    uint8_t packed[N / 8] = { 0 };
    for (int i = 0; i < N; i++)
        if (bits[i])
            packed[i / 8] |= (uint8_t)(1 << (i % 8));

    /* One entry per decoder channel (rx, tx); tx is unmapped. */
    const uint8_t *inbuf[2] = { packed, NULL };
    const uint8_t cst[2] = { 1, 1 };
    if (srd_session_send(s, 0, N, inbuf, cst, N, &err) != SRD_OK) {
        fprintf(stderr, "srd_session_send: %s\n", err ? err : "?");
        return 1;
    }
    REQUIRE(srd_session_end(s, &err) == SRD_OK);
    REQUIRE(srd_session_destroy(s) == SRD_OK);
    REQUIRE(srd_exit() == SRD_OK);

    for (int i = 0; i < n_anns; i++)
        printf("ann [%llu-%llu] class=%d: %s\n", (unsigned long long)anns[i].ss,
            (unsigned long long)anns[i].es, anns[i].cls, anns[i].text);

    /* Two data bytes, rendered as hex by default. */
    CHECK_MSG(count_of_class(UART_ANN_RX_DATA) == 2, "got %d RX data annotations",
        count_of_class(UART_ANN_RX_DATA));
    const struct ann_event *d0 = nth_of_class(UART_ANN_RX_DATA, 0);
    const struct ann_event *d1 = nth_of_class(UART_ANN_RX_DATA, 1);
    REQUIRE(d0 && d1);
    CHECK_MSG(g_ascii_strcasecmp(d0->text, "41") == 0, "first byte '%s'", d0->text);
    CHECK_MSG(g_ascii_strcasecmp(d1->text, "7A") == 0, "second byte '%s'", d1->text);
    /* Data annotations span the 8 data bits of each frame. */
    CHECK(d0->ss >= 60 && d0->ss < 70 && d0->es > 130 && d0->es <= 150);
    CHECK(d1->ss >= 190 && d1->ss < 200 && d1->es > 260 && d1->es <= 280);
    CHECK(count_of_class(UART_ANN_RX_START) == 2);
    CHECK(count_of_class(UART_ANN_RX_STOP) == 2);

    /* The RX binary dump carries the raw bytes. */
    CHECK_MSG(n_bin_rx == 2, "got %d RX binary chunks", n_bin_rx);
    CHECK_MSG(rx_bytes->len == 2 && rx_bytes->data[0] == 'A' && rx_bytes->data[1] == 'z',
        "RX dump has %u bytes", rx_bytes->len);

    g_byte_array_free(rx_bytes, TRUE);
    return TEST_RESULT();
}
