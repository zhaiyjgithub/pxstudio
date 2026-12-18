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
 * Every C decoder plugin built from libsigrokdecode/c_decoders/ loads, and
 * every decoder that libsigrokdecode knows about is a C decoder whose id
 * ends in "_c". Usage: test_srd_load_all <plugin base dir> <expected count>
 */

#include <string.h>
#include <glib.h>
#include "libsigrokdecode.h"
#include "test_util.h"

int main(int argc, char **argv)
{
    REQUIRE(argc == 3);
    const char *base = argv[1];
    guint expected = (guint)atoi(argv[2]);

    REQUIRE(srd_init(base) == SRD_OK);
    REQUIRE(srd_decoder_load_all() == SRD_OK);

    const GSList *list = srd_decoder_list();
    guint count = g_slist_length((GSList *)list);
    CHECK_MSG(count == expected, "loaded %u decoders, expected %u", count, expected);

    GHashTable *seen = g_hash_table_new(g_str_hash, g_str_equal);
    for (const GSList *l = list; l; l = l->next) {
        const struct srd_decoder *dec = l->data;
        REQUIRE(dec && dec->id);
        size_t n = strlen(dec->id);
        CHECK_MSG(n > 2 && strcmp(dec->id + n - 2, "_c") == 0,
            "decoder id '%s' does not end in _c", dec->id);
        CHECK_MSG(dec->is_c_decoder && dec->c_dec, "decoder '%s' is not a C decoder", dec->id);
        CHECK_MSG(dec->name && dec->name[0], "decoder '%s' has no name", dec->id);
        CHECK_MSG(dec->inputs != NULL, "decoder '%s' has no inputs", dec->id);
        CHECK_MSG(!g_hash_table_contains(seen, dec->id), "duplicate decoder id '%s'", dec->id);
        g_hash_table_add(seen, dec->id);
    }
    g_hash_table_destroy(seen);

    /* Every plugin on disk registered exactly one decoder. */
    guint dlls = g_slist_length((GSList *)srd_c_dll_registry_get());
    CHECK_MSG(dlls == expected, "%u plugins in the DLL registry, expected %u", dlls, expected);

    CHECK(srd_decoder_get_by_id("uart_c") != NULL);
    CHECK(srd_decoder_get_by_id("i2c_c") != NULL);
    CHECK(srd_decoder_get_by_id("spi_c") != NULL);
    CHECK(srd_decoder_get_by_id("uart") == NULL);

    REQUIRE(srd_exit() == SRD_OK);
    printf("%u C decoders loaded\n", count);
    return TEST_RESULT();
}
