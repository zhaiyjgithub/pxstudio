/*
 * This file is part of the PXTOOL project.
 * PXTOOL is based on PulseView.
 * 
 * Copyright (C) 2022 DreamSourceLab <support@dreamsourcelab.com>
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

#include "log.h"
#include <mutex>
#include <vector>
#include <filesystem>
#include "config/appconfig.h"
#include "utility/path.h"
#include "util/paths.h"
#include "util/timeutil.h"
#include <string>
#include <cstdio>
#include <cstdarg>

xlog_writer *dsv_log = nullptr;
static xlog_context *log_ctx = nullptr;
static bool b_logfile = false;
static int log_file_index = -1;
static std::string log_path_override;

// --- UI log buffer ---
static std::mutex           g_ui_log_mutex;
static std::vector<UiLogEntry> g_ui_log_buf;
static int               g_ui_log_level = XLOG_LEVEL_INFO;

void dsv_ui_log(int level, const char *fmt, ...)
{
    if (level > g_ui_log_level)
        return;
    char buf[1024];
    va_list args;
    va_start(args, fmt);
    vsnprintf(buf, sizeof(buf), fmt, args);
    va_end(args);
    std::string ts = pv::util::format_log_time(pv::util::now_ms_since_epoch());
    std::lock_guard<std::mutex> lk(g_ui_log_mutex);
    if (g_ui_log_buf.size() > 2000)
        g_ui_log_buf.erase(g_ui_log_buf.begin());
    g_ui_log_buf.push_back({level, ts + "  " + std::string(buf)});
}

std::vector<UiLogEntry> dsv_take_ui_logs()
{
    std::lock_guard<std::mutex> lk(g_ui_log_mutex);
    std::vector<UiLogEntry> result = g_ui_log_buf;
    g_ui_log_buf.clear();
    return result;
}

void dsv_set_ui_log_level(int level)
{
    g_ui_log_level = level;
} 

void dsv_log_init()
{
    if (log_ctx == nullptr){
        log_ctx = xlog_new();  
        dsv_log = xlog_create_writer(log_ctx, "DSView"); 
    }
} 

void dsv_log_uninit()
{ 
    xlog_free(log_ctx);
    xlog_free_writer(dsv_log);
    log_ctx = nullptr;
    dsv_log = nullptr;
}

xlog_context* dsv_log_context()
{
    return log_ctx;
}

void dsv_log_level(int l)
{
    xlog_set_level(log_ctx, l);
    dsv_info("%s%d", "Set log level: ", l);
}

void dsv_log_enalbe_logfile(bool append)
{
    if (!b_logfile && log_ctx){
        b_logfile = true; 
        
                std::string lf = get_dsv_log_path();
        dsv_info("%s\"%s\"", "Store log to file: ", lf.c_str());

                std::error_code ec;
        std::string file_dir = pv::util::path_to_utf8(
            std::filesystem::absolute(pv::util::path_from_utf8(lf), ec).parent_path());
        if (!pv::util::is_directory(file_dir) && !pv::util::make_dirs(file_dir)){
            dsv_err("ERROR: failed to create log directory.");
        }

        std::string log_file = pv::path::ToUnicodePath(lf);

        int ret = xlog_add_receiver_from_file(log_ctx, log_file.c_str(), &log_file_index, append);
        if (ret != 0){
            dsv_err("Create log file error!");
        }
    }
}

void dsv_clear_log_file()
{   
    if (b_logfile && log_ctx)
    {
        std::string lf = get_dsv_log_path();
        std::string log_file = pv::path::ToUnicodePath(lf);
        int ret = xlog_reset_log_file(log_ctx, log_file_index, log_file.c_str());

        if (ret != 0){
            dsv_err("Clear log file error!");
        }
    }
    else{
        std::string filePath = get_dsv_log_path();
        if (pv::util::file_exists(filePath))
        {
            pv::util::remove_file(filePath);
        }
    }
}

void dsv_set_log_file_enable(bool flag)
{
    if (b_logfile && log_ctx)
    {
        xlog_set_receiver_enable(log_ctx, log_file_index, flag);
    }
}

void dsv_remove_log_file()
{
    if (b_logfile && log_ctx)
    {
        b_logfile = false;
        xlog_remove_receiver_by_index(log_ctx, log_file_index);
        log_file_index = -1;
    }
}

void dsv_set_log_path(const std::string &path)
{
    log_path_override = path;
}

bool dsv_log_file_enabled()
{
    return b_logfile;
}

std::string get_dsv_log_path()
{
    if (!log_path_override.empty())
        return log_path_override;

        std::string lf;
    #ifdef __linux__
        lf = pv::util::home_dir() +  "/PXTOOL.log";
    #endif

    #ifdef _WIN32
        lf = GetUserDataDir() + "/PXTOOL.log";
    #endif

    #ifdef __APPLE__
        lf = GetUserDataDir() + "/PXTOOL.log";
    #endif

    return lf;
}
