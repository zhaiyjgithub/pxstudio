/*
 * This file is part of the PXTOOL project.
 * PXTOOL is based on PulseView.
 * 
 * Copyright (C) 2021 DreamSourceLab <support@dreamsourcelab.com>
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

#include "appconfig.h"
#include "../util/value.h"
#include <assert.h>
#include <cstdlib>
#include <filesystem>
#include "../log.h"
#include "../util/paths.h"
#include "../util/settings.h"
#include "../util/strutil.h"

using pv::util::Settings;
using pv::util::Value;

  
#define MAX_PROTOCOL_FORMAT_LIST 15

StringPair::StringPair(const std::string &key, const std::string &value)
{
    m_key = key;
    m_value = value;
}

//------------function
static std::string FormatArrayToString(std::vector<StringPair> &protocolFormats)
{
    std::string str;
    for (StringPair &o : protocolFormats){
         if (!str.empty()){
             str += ";";
         }
         str += o.m_key;
         str += "=";
         str += o.m_value;
    }
    return str;
}

static void StringToFormatArray(const std::string &str, std::vector<StringPair> &protocolFormats)
{
    std::vector<std::string> arr = pv::util::split(str, ";");
    for (size_t i=0; i<arr.size(); i++){
        const std::string &line = arr[i];
        if (!line.empty()){
            std::vector<std::string> vs = pv::util::split(line, "=");
            if (vs.size() == 2){
                protocolFormats.push_back(StringPair(vs[0], vs[1]));
            }
        }
    }
}

// A QByteArray setting is kept as lower case hex text in the settings file.
static std::string BytesToHex(const std::string &bytes)
{
    std::string out;
    for (unsigned char b : bytes){
        out += pv::util::uint_to_string(b, 16, 2, '0');
    }
    return out;
}

static std::string HexToBytes(const std::string &hex)
{
    std::string out;
    for (size_t i = 0; i + 1 < hex.size(); i += 2){
        uint64_t v = 0;
        if (!pv::util::to_uint64(hex.substr(i, 2), v, 16)){
            return std::string();
        }
        out += (char)v;
    }
    return out;
}

// The locale name of the environment ("zh_TW.UTF-8", "en_US"), what QLocale() read.
static std::string SystemLocaleName()
{
    const char *names[] = {"LC_ALL", "LC_MESSAGES", "LANG"};
    for (const char *n : names){
        const char *v = std::getenv(n);
        if (v && *v){
            return v;
        }
    }
    return "";
}

//----------------read write field
static void getFiled(const char *key, Settings &st, std::string &f, const char *dv)
{
    f = st.value(key, Value(dv)).to_string();
}
static void setFiled(const char *key, Settings &st, const std::string &f)
{
    st.set_value(key, Value(f));
}
static void getFiled(const char *key, Settings &st, int &f, int dv)
{
    f = (int)st.value(key, Value((int32_t)dv)).to_int64();
}
static void setFiled(const char *key, Settings &st, int f)
{
    st.set_value(key, Value((int32_t)f));
}
static void getFiled(const char *key, Settings &st, bool &f, bool dv)
{
    f = st.value(key, Value(dv)).to_bool();
}
static void setFiled(const char *key, Settings &st, bool f){
    st.set_value(key, Value(f));
}
static void getFiled(const char *key, Settings &st, float &f, float dv)
{
    f = (float)st.value(key, Value((double)dv)).to_int64();
}
static void setFiled(const char *key, Settings &st, float f)
{
    st.set_value(key, Value((double)f));
}

///------ app
static void _loadApp(AppOptions &o, Settings &st)
{
    st.begin_group("Application"); 
    getFiled("quickScroll", st, o.quickScroll, true);
    getFiled("warnofMultiTrig", st, o.warnofMultiTrig, true);
    getFiled("originalData", st, o.originalData, false);
    getFiled("ableSaveLog", st, o.ableSaveLog, false);
    getFiled("appendLogMode", st, o.appendLogMode, false);
    getFiled("logLevel", st, o.logLevel, 3);
    getFiled("transDecoderDlg", st, o.transDecoderDlg, true);
    getFiled("trigPosDisplayInMid", st, o.trigPosDisplayInMid, true);
    getFiled("displayProfileInBar", st, o.displayProfileInBar, false);
    getFiled("swapBackBufferAlways", st, o.swapBackBufferAlways, false);
    getFiled("fontSize", st, o.fontSize, 9.0);
    getFiled("autoScrollLatestData", st, o.autoScrollLatestData, true);
    getFiled("triggersVisible", st, o.triggersVisible, true);
    getFiled("signalHeightMultiple", st, o.signalHeightMultiple, 0);
    getFiled("version", st, o.version, 1);

    o.warnofMultiTrig = true;

    std::string fmt;
    getFiled("protocalFormats", st, fmt, "");
    if (fmt != ""){
        StringToFormatArray(fmt, o.m_protocolFormats);
    }

    float minSize = 0;
    float maxSize = 0;
    AppConfig::GetFontSizeRange(&minSize, &maxSize);

    // Reset font size when:
    //  • fresh install (version == 1, no config file yet), OR
    //  • saved value is outside the now-unified [7, 15] range, OR
    //  • config predates version 4 — the release that extended the Windows
    //    font range beyond 9 and added DPI-aware defaults.  Users upgrading
    //    from version ≤ 3 will have fontSize ≤ 9 (the old Windows cap),
    //    which is too small for Chinese on 96-DPI / 100%-scaled displays.
    if (o.version < APP_CONFIG_VERSION || o.fontSize < minSize || o.fontSize > maxSize)
    {
        o.fontSize = AppConfig::GetDefaultFontSize();
    }

#ifdef __APPLE__
    if (o.fontSize == 9.0f)
        o.fontSize = AppConfig::GetDefaultFontSize();
#endif
   
    st.end_group();
}

static void _saveApp(AppOptions &o, Settings &st)
{
    st.begin_group("Application");
    setFiled("quickScroll", st, o.quickScroll);
    setFiled("warnofMultiTrig", st, o.warnofMultiTrig);
    setFiled("originalData", st, o.originalData);
    setFiled("ableSaveLog", st, o.ableSaveLog);
    setFiled("appendLogMode", st, o.appendLogMode);
    setFiled("logLevel", st, o.logLevel);
    setFiled("transDecoderDlg", st, o.transDecoderDlg);
    setFiled("trigPosDisplayInMid", st, o.trigPosDisplayInMid);
    setFiled("displayProfileInBar", st, o.displayProfileInBar);
    setFiled("swapBackBufferAlways", st, o.swapBackBufferAlways);
    setFiled("fontSize", st, o.fontSize);
    setFiled("autoScrollLatestData", st, o.autoScrollLatestData);
    setFiled("triggersVisible", st, o.triggersVisible);
    setFiled("signalHeightMultiple", st, o.signalHeightMultiple);
    setFiled("version", st, APP_CONFIG_VERSION);

    std::string fmt =  FormatArrayToString(o.m_protocolFormats);
    setFiled("protocalFormats", st, fmt);
    st.end_group();  
}

//-----frame

static void _loadDockOptions(DockOptions &o, Settings &st, const char *group)
{
    st.begin_group(group);
    getFiled("decodeDoc", st, o.decodeDock, false);
    getFiled("triggerDoc", st, o.triggerDock, false);
    getFiled("measureDoc", st, o.measureDock, false);
    getFiled("searchDoc", st, o.searchDock, false);
    st.end_group();
}

static void _saveDockOptions(DockOptions &o, Settings &st, const char *group)
{
    st.begin_group(group);
    setFiled("decodeDoc", st, o.decodeDock);
    setFiled("triggerDoc", st, o.triggerDock);
    setFiled("measureDoc", st, o.measureDock);
    setFiled("searchDoc", st, o.searchDock);
    st.end_group();
}

static void _loadFrame(FrameOptions &o, Settings &st)
{
    st.begin_group("MainFrame"); 
    getFiled("style", st, o.style, THEME_STYLE_DARK);
    getFiled("language", st, o.language, -1);
    getFiled("isMax", st, o.isMax, false);  
    getFiled("left", st, o.left, 0);
    getFiled("top", st, o.top, 0);
    getFiled("right", st, o.right, 0);
    getFiled("bottom", st, o.bottom, 0);
    getFiled("x", st, o.x, NO_POINT_VALUE);
    getFiled("y", st, o.y, NO_POINT_VALUE);
    getFiled("ox", st, o.ox, NO_POINT_VALUE);
    getFiled("oy", st, o.oy, NO_POINT_VALUE);
    getFiled("displayName", st, o.displayName, "");

    _loadDockOptions(o._logicDock, st, "LOGIC_DOCK");
    _loadDockOptions(o._analogDock, st, "ANALOG_DOCK");
    _loadDockOptions(o._dsoDock, st, "DSO_DOCK");

    o.windowState = HexToBytes(st.value("windowState", Value("")).to_string());
    st.end_group();

    if (o.language == -1 || (o.language != LAN_CN && o.language != LAN_TW && o.language != LAN_EN)){
        //get local language
                std::string locale = SystemLocaleName();
        if (locale.compare(0, 2, "zh") == 0){
            // Use script/country to distinguish Simplified and Traditional Chinese.
            if (locale.find("Hant") != std::string::npos ||
                locale.find("_TW") != std::string::npos ||
                locale.find("_HK") != std::string::npos ||
                locale.find("_MO") != std::string::npos){
                o.language = LAN_TW;
            }
            else{
                o.language = LAN_CN;
            }
        }
        else{
            o.language = LAN_EN;
        }
    }
}

static void _saveFrame(FrameOptions &o, Settings &st)
{
    st.begin_group("MainFrame");
    setFiled("style", st, o.style);
    setFiled("language", st, o.language);
    setFiled("isMax", st, o.isMax);  
    setFiled("left", st, o.left);
    setFiled("top", st, o.top);
    setFiled("right", st, o.right);
    setFiled("bottom", st, o.bottom);
    setFiled("x", st, o.x);
    setFiled("y", st, o.y);
    setFiled("ox", st, o.ox);
    setFiled("oy", st, o.oy);
    setFiled("displayName", st, o.displayName);

    st.set_value("windowState", Value(BytesToHex(o.windowState))); 

    _saveDockOptions(o._logicDock, st, "LOGIC_DOCK");
    _saveDockOptions(o._analogDock, st, "ANALOG_DOCK");
    _saveDockOptions(o._dsoDock, st, "DSO_DOCK");
    
    st.end_group();
}

//------history
static void _loadHistory(UserHistory &o, Settings &st)
{
    st.begin_group("UserHistory");
    getFiled("exportDir", st, o.exportDir, ""); 
    getFiled("saveDir", st, o.saveDir, ""); 
    getFiled("showDocuments", st, o.showDocuments, true);
    getFiled("screenShotPath", st, o.screenShotPath, ""); 
    getFiled("sessionDir", st, o.sessionDir, ""); 
    getFiled("openDir", st, o.openDir, ""); 
    getFiled("protocolExportPath", st, o.protocolExportPath, ""); 
    getFiled("exportFormat", st, o.exportFormat, ""); 
    st.end_group();
}
 
static void _saveHistory(UserHistory &o, Settings &st)
{
    st.begin_group("UserHistory");
    setFiled("exportDir", st, o.exportDir); 
    setFiled("saveDir", st, o.saveDir); 
    setFiled("showDocuments", st, o.showDocuments); 
    setFiled("screenShotPath", st, o.screenShotPath); 
    setFiled("sessionDir", st, o.sessionDir); 
    setFiled("openDir", st, o.openDir); 
    setFiled("protocolExportPath", st, o.protocolExportPath);
    setFiled("exportFormat", st, o.exportFormat); 
    st.end_group();
}

/*
//------font
static void _loadFont(FontOptions &o, Settings &st)
{
    st.begin_group("FontSetting");
    getFiled("toolbarName", st, o.toolbar.name, "");
    getFiled("toolbarSize", st, o.toolbar.size, 9);
    getFiled("channelLabelName", st, o.channelLabel.name, "");
    getFiled("channelLabelSize", st, o.channelLabel.size, 9);
    getFiled("channelBodyName", st, o.channelBody.name, "");
    getFiled("channelBodySize", st, o.channelBody.size, 9);
    getFiled("rulerName", st, o.ruler.name, "");
    getFiled("ruleSize", st, o.ruler.size, 9);
    getFiled("titleName", st, o.title.name, "");
    getFiled("titleSize", st, o.title.size, 9);
    getFiled("otherName", st, o.other.name, "");
    getFiled("otherSize", st, o.other.size, 9);

    st.end_group();
}

static void _saveFont(FontOptions &o, Settings &st)
{
    st.begin_group("FontSetting");
    setFiled("toolbarName", st, o.toolbar.name);
    setFiled("toolbarSize", st, o.toolbar.size);
    setFiled("channelLabelName", st, o.channelLabel.name);
    setFiled("channelLabelSize", st, o.channelLabel.size);
    setFiled("channelBodyName", st, o.channelBody.name);
    setFiled("channelBodySize", st, o.channelBody.size);
    setFiled("rulerName", st, o.ruler.name);
    setFiled("ruleSize", st, o.ruler.size);
    setFiled("titleName", st, o.title.name);
    setFiled("titleSize", st, o.title.size);
    setFiled("otherName", st, o.other.name);
    setFiled("otherSize", st, o.other.size);

    st.end_group();
}
*/

//------shortcuts
static void _loadShortcuts(ShortcutOptions &o, Settings &st)
{
    st.begin_group("Shortcuts");
    getFiled("startCollecting",   st, o.startCollecting,   "F1");
    getFiled("stopCollecting",    st, o.stopCollecting,    "F2");
    getFiled("switchVernierUp",   st, o.switchVernierUp,   "F3");
    getFiled("switchVernierDown", st, o.switchVernierDown, "F4");
    getFiled("parameterMeasure",  st, o.parameterMeasure,  "Ctrl+G");
    getFiled("vernierCreate",     st, o.vernierCreate,     "Ctrl+H");
    getFiled("switchPageUp",      st, o.switchPageUp,      "F5");
    getFiled("switchPageDown",    st, o.switchPageDown,    "F6");
    getFiled("jumpZero",          st, o.jumpZero,          "F7");
    getFiled("zoomIn",            st, o.zoomIn,            "F8");
    getFiled("zoomOut",           st, o.zoomOut,           "F9");
    getFiled("zoomFull",          st, o.zoomFull,          "F10");
    getFiled("saveFile",          st, o.saveFile,          "Ctrl+S");
    getFiled("saveAs",            st, o.saveAs,            "Ctrl+Shift+S");
    getFiled("exportFile",        st, o.exportFile,        "Ctrl+E");
    getFiled("deviceConfig",      st, o.deviceConfig,      "Ctrl+1");
    getFiled("protocolDecode",    st, o.protocolDecode,    "Ctrl+2");
    getFiled("labelMeasurement",  st, o.labelMeasurement,  "Ctrl+3");
    getFiled("dataSearch",        st, o.dataSearch,        "Ctrl+F");
    getFiled("closeSession",      st, o.closeSession,      "Ctrl+W");
    st.end_group();
}

static void _saveShortcuts(ShortcutOptions &o, Settings &st)
{
    st.begin_group("Shortcuts");
    setFiled("startCollecting",   st, o.startCollecting);
    setFiled("stopCollecting",    st, o.stopCollecting);
    setFiled("switchVernierUp",   st, o.switchVernierUp);
    setFiled("switchVernierDown", st, o.switchVernierDown);
    setFiled("parameterMeasure",  st, o.parameterMeasure);
    setFiled("vernierCreate",     st, o.vernierCreate);
    setFiled("switchPageUp",      st, o.switchPageUp);
    setFiled("switchPageDown",    st, o.switchPageDown);
    setFiled("jumpZero",          st, o.jumpZero);
    setFiled("zoomIn",            st, o.zoomIn);
    setFiled("zoomOut",           st, o.zoomOut);
    setFiled("zoomFull",          st, o.zoomFull);
    setFiled("saveFile",          st, o.saveFile);
    setFiled("saveAs",            st, o.saveAs);
    setFiled("exportFile",        st, o.exportFile);
    setFiled("deviceConfig",      st, o.deviceConfig);
    setFiled("protocolDecode",    st, o.protocolDecode);
    setFiled("labelMeasurement",  st, o.labelMeasurement);
    setFiled("dataSearch",        st, o.dataSearch);
    setFiled("closeSession",      st, o.closeSession);
    st.end_group();
}

//------------AppConfig

AppConfig::AppConfig()
{ 
}

AppConfig::AppConfig(AppConfig &o) 
{
    (void)o;
}

AppConfig::~AppConfig()
{
}

 AppConfig& AppConfig::Instance()
 {
     static AppConfig *ins = NULL;
     if (ins == NULL){
         ins = new AppConfig();
     }
     return *ins;
 }

void AppConfig::LoadAll()
{
    Settings st(Settings::default_path());
    _loadApp(appOptions, st);
    _loadHistory(userHistory, st);
    _loadFrame(frameOptions, st);
    _loadShortcuts(shortcutOptions, st);

    //dsv_dbg("Config file path:\"%s\"", st.file_name().c_str());
}

void AppConfig::SaveApp()
{
    Settings st(Settings::default_path());
    _saveApp(appOptions, st);
    _saveShortcuts(shortcutOptions, st);
}

void AppConfig::SaveHistory()
{
    Settings st(Settings::default_path());
    _saveHistory(userHistory, st);
}

void AppConfig::SaveFrame()
{
    Settings st(Settings::default_path());
    _saveFrame(frameOptions, st);
}

void AppConfig::SetProtocolFormat(const std::string &protocolName, const std::string &value)
{
    bool bChange = false;
    for (StringPair &o : appOptions.m_protocolFormats){
        if (o.m_key == protocolName){
            o.m_value = value;
            bChange = true;
            break;
        }    
    }

    if (!bChange)
    {
        if (appOptions.m_protocolFormats.size() > MAX_PROTOCOL_FORMAT_LIST)
        {
            while (appOptions.m_protocolFormats.size() < MAX_PROTOCOL_FORMAT_LIST)
            {
                appOptions.m_protocolFormats.erase(appOptions.m_protocolFormats.begin());
            }
        }
        appOptions.m_protocolFormats.push_back(StringPair(protocolName, value));
        bChange = true;
    }

    if (bChange){
        SaveApp();
    }
}

std::string AppConfig::GetProtocolFormat(const std::string &protocolName)
{
     for (StringPair &o : appOptions.m_protocolFormats){
        if (o.m_key == protocolName){ 
            return o.m_value;
        }
    }
    return "";
}

void AppConfig::GetFontSizeRange(float *minSize, float *maxSize)
{
    assert(minSize);
    assert(maxSize);
    // Unified range across all platforms: allow the user to pick 7–15 px.
    // Previously Windows was capped at 9, which made Chinese text too small
    // on 1080p displays (96 DPI, 100% scaling) where 9 physical pixels are
    // insufficient for legible CJK characters.
    *minSize = 7;
    *maxSize = 15;
}

float AppConfig::GetDefaultFontSize()
{
    // The UI owns font metrics; the core only stores the user's choice.
    return 12.0f;
}

bool AppConfig::IsDarkTheme(const std::string &style)
{
    // Same classification as the PXTOOL ThemeManager: unknown ids fall
    // back to the dark theme.
    const std::string id = pv::util::trim(style);
    if (id == THEME_STYLE_LIGHT || id == THEME_STYLE_AYU || id == THEME_STYLE_LIGHT_CARDS)
        return false;
    return true;
}

bool AppConfig::IsDarkStyle()
{
    return IsDarkTheme(frameOptions.style);
}


//-------------api
// QDir::cd: enters `name` below `dir` (".." goes up) when the result is a directory.
static bool DirCd(std::string &dir, const char *name)
{
    namespace fs = std::filesystem;
    std::error_code ec;
    fs::path p = (pv::util::path_from_utf8(dir) / name).lexically_normal();
    if (!fs::is_directory(p, ec)){
        return false;
    }
    dir = pv::util::path_to_utf8(p);
    while (dir.size() > 1 && (dir.back() == '/' || dir.back() == '\\')){
        dir.pop_back();
    }
    return true;
}

std::string GetAppDataDir()
{
//executable_dir not end with '/'
#ifdef __linux__
    std::string dir = pv::util::executable_dir();
    if (DirCd(dir, "..") && DirCd(dir, "share") && DirCd(dir, "PXTOOL"))
    {
         return dir;
    }
    std::string dir1 = "/usr/local/share/PXTOOL";
    if (pv::util::is_directory(dir1)){
        return dir1;
    }
    dsv_err("Data directory is not exists: ../share/PXTOOL");
    assert(false);
    return "";
#else
#ifdef __APPLE__
    std::string dir1 = pv::util::executable_dir();
    // "../Resources/share/PXTOOL"
    if (DirCd(dir1, "..") && DirCd(dir1, "Resources") && DirCd(dir1, "share") && DirCd(dir1, "PXTOOL")){
        return dir1;
    }
#endif
    // The bin location
    return pv::util::executable_dir();
#endif
}

std::string GetFirmwareDir()
{
    std::string dir1 = GetAppDataDir() + "/res";
    // ./res
    if (pv::util::is_directory(dir1)){
        return dir1;
    }

    std::string dir = pv::util::executable_dir();
    // ../share/PXTOOL/res
    if (DirCd(dir, "..") && DirCd(dir, "share") && DirCd(dir, "PXTOOL") && DirCd(dir, "res"))
    {
         return dir;
    }
#ifdef __APPLE__
    // macOS bundle (../Resources/share/PXView/res)
    if (DirCd(dir, "..") && DirCd(dir, "Resources") && DirCd(dir, "share") && DirCd(dir, "PXTOOL") && DirCd(dir, "res"))
    {
         return dir;
    }
#endif
    dsv_err("%s%s", "Resource directory is not exists:", dir1.c_str());
    return dir1;
}

std::string GetUserDataDir()
{
    return pv::util::app_data_dir(pv::util::application_name());
}

std::string GetDecodeScriptDir()
{
    std::string path = GetAppDataDir() + "/decoders";
    // ./decoders
    if (pv::util::is_directory(path))
    {
         return path;
    }
#ifdef __APPLE__
    std::string dir1 = pv::util::executable_dir();
    if (DirCd(dir1, "..") && DirCd(dir1, "Resources") && DirCd(dir1, "share") &&
        DirCd(dir1, "libsigrokdecode") && DirCd(dir1, "decoders"))
    {
         return dir1;
    }
#elif defined(__unix__)
    std::string dir = pv::util::executable_dir();
    // ../share/PXView/libsigrokdecode/decoders
    if (DirCd(dir, "..") && DirCd(dir, "share") && DirCd(dir, "libsigrokdecode") && DirCd(dir, "decoders"))
    {
        return dir;
    }
#endif
    return "";
}

std::string GetProfileDir()
{
    return pv::util::app_data_dir(pv::util::application_name());
}
