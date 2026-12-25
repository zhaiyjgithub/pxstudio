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
/* xlog_add_receiver_ex: each level reaches the receiver with its level and
 * its domain apart from the message, the level filter still applies, the
 * old receiver sees the same lines as before, and removing a receiver keeps
 * the ones behind it. */
#include <string.h>
#include "log/xlog.h"
#include "test_util.h"

#define MAX_LINES 16

struct line {
    int level;
    char domain[32];
    char msg[128];
    int length;
};

static struct line lines[MAX_LINES];
static int line_count;
static char old_text[256];

static void on_log_ex(int level, const char *domain, const char *msg, int length)
{
    struct line *l;

    if (line_count >= MAX_LINES)
        return;
    l = &lines[line_count++];
    l->level = level;
    strncpy(l->domain, domain, sizeof(l->domain) - 1);
    strncpy(l->msg, msg, sizeof(l->msg) - 1);
    l->length = length;
}

static void on_log_old(const char *data, int length)
{
    /* The old kind of callback gets no terminator: the length says where it ends. */
    size_t used = strlen(old_text);
    if (used + (size_t)length < sizeof(old_text)) {
        memcpy(old_text + used, data, (size_t)length);
        old_text[used + (size_t)length] = 0;
    }
}

int main(void)
{
    xlog_context *ctx = xlog_new2(0);
    xlog_writer *dsview = xlog_create_writer(ctx, "DSView");
    xlog_writer *sr = xlog_create_writer(ctx, "sr");
    int index_ex = -1, index_old = -1;

    REQUIRE(ctx && dsview && sr);
    REQUIRE(xlog_add_receiver_ex(ctx, NULL, &index_ex) != 0);
    REQUIRE(xlog_add_receiver_ex(ctx, on_log_ex, &index_ex) == 0);
    REQUIRE(xlog_add_receiver(ctx, on_log_old, &index_old) == 0);
    xlog_set_level(ctx, XLOG_LEVEL_DETAIL);

    /* One message per level, from two domains. */
    xlog_err(dsview, "bad %d", 1);
    xlog_warn(sr, "lib_main: careful");
    xlog_info(dsview, "info");
    xlog_dbg(sr, "dslogic: debug %s", "x");
    xlog_detail(dsview, "detail");
    REQUIRE(line_count == 5);
    CHECK(lines[0].level == XLOG_LEVEL_ERR);
    CHECK(strcmp(lines[0].domain, "DSView") == 0);
    CHECK(strcmp(lines[0].msg, "bad 1") == 0);
    CHECK(lines[0].length == 5);
    CHECK(lines[1].level == XLOG_LEVEL_WARN);
    CHECK(strcmp(lines[1].domain, "sr") == 0);
    CHECK(strcmp(lines[1].msg, "lib_main: careful") == 0);
    CHECK(lines[2].level == XLOG_LEVEL_INFO);
    CHECK(strcmp(lines[2].msg, "info") == 0);
    CHECK(lines[3].level == XLOG_LEVEL_DBG);
    CHECK(strcmp(lines[3].domain, "sr") == 0);
    CHECK(strcmp(lines[3].msg, "dslogic: debug x") == 0);
    CHECK(lines[4].level == XLOG_LEVEL_DETAIL);
    CHECK(strcmp(lines[4].msg, "detail") == 0);

    /* The callback of the old kind still gets "domain: message\n". */
    CHECK(strcmp(old_text,
        "DSView: bad 1\nsr: lib_main: careful\nDSView: info\nsr: dslogic: debug x\nDSView: detail\n") == 0);

    /* The level filter applies to the new receiver too. */
    line_count = 0;
    xlog_set_level(ctx, XLOG_LEVEL_WARN);
    xlog_err(dsview, "e");
    xlog_warn(dsview, "w");
    xlog_info(dsview, "i");
    CHECK(line_count == 2);

    /* A message longer than the line limit is cut, not overrun. */
    {
        char big[2000];
        memset(big, 'a', sizeof(big) - 1);
        big[sizeof(big) - 1] = 0;
        line_count = 0;
        xlog_err(dsview, "%s", big);
        CHECK(line_count == 1);
        CHECK(lines[0].length == 1000);
    }

    /* Removing the first receiver keeps the new one working. */
    line_count = 0;
    REQUIRE(xlog_remove_receiver_by_index(ctx, index_old) == 0);
    xlog_err(dsview, "after remove");
    CHECK(line_count == 1);
    CHECK(strcmp(lines[0].msg, "after remove") == 0);

    xlog_free_writer(dsview);
    xlog_free_writer(sr);
    xlog_free(ctx);
    return TEST_RESULT();
}
