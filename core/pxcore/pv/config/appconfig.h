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

#pragma once

#include <string>
#include <vector>

#define LAN_CN  25
#define LAN_TW  26
#define LAN_EN  31

#define THEME_STYLE_DARK   "dark"
#define THEME_STYLE_LIGHT  "light"
#define THEME_STYLE_ATOM   "atom"
#define THEME_STYLE_AYU    "ayu"
#define THEME_STYLE_DARK_CARDS   "dark_cards"
#define THEME_STYLE_LIGHT_CARDS  "light_cards"

#define APP_NAME  "PXTOOL"
  
//--------------------api---
std::string GetAppDataDir();
std::string GetFirmwareDir();
std::string GetUserDataDir();
std::string GetDecodeScriptDir();
std::string GetProfileDir();

//------------------class
  
class StringPair
{
public:
   StringPair(const std::string &key, const std::string &value);
   std::string m_key;
   std::string m_value;
};


#define APP_CONFIG_VERSION  4
#define NO_POINT_VALUE  -10000

struct AppOptions
{   
    int   version;
    bool  quickScroll;
    bool  warnofMultiTrig;
    bool  originalData;
    bool  ableSaveLog;
    bool  appendLogMode;
    int   logLevel;
    bool  transDecoderDlg;
    bool  trigPosDisplayInMid;
    bool  displayProfileInBar;
    bool  swapBackBufferAlways;
    bool  autoScrollLatestData;
    float fontSize;
    bool  triggersVisible;
    int   signalHeightMultiple;  // 0=auto, 1/2/4/8=preset multiplier of 30px

    std::vector<StringPair> m_protocolFormats;
};
 
 // The dock pannel open status.
 struct DockOptions
 {
  bool        decodeDock;
  bool        triggerDock;
  bool        measureDock;
  bool        searchDock;
};

struct FrameOptions
{ 
  std::string     style;
  int         language; 
  int         left; //frame region
  int         top;
  int         right;
  int         bottom;
  int         x;
  int         y;
  int         ox;
  int         oy;
  bool        isMax;
  std::string     displayName;
  std::string windowState; // opaque bytes (raw)

  DockOptions   _logicDock;
  DockOptions   _analogDock;
  DockOptions   _dsoDock;
};

struct UserHistory
{ 
  std::string   exportDir;
  std::string   saveDir;
  bool      showDocuments;
  std::string   screenShotPath;
  std::string   sessionDir;
  std::string   openDir;
  std::string   protocolExportPath;
  std::string   exportFormat;
};

struct FontParam
{
  std::string   name;
  float     size;
};

struct FontOptions
{
  FontParam toolbar;
  FontParam channelLabel;
  FontParam channelBody;
  FontParam ruler;
  FontParam title;
  FontParam other;
};

struct ShortcutOptions
{
    std::string startCollecting   = "F1";
    std::string stopCollecting    = "F2";
    std::string switchVernierUp   = "F3";
    std::string switchVernierDown = "F4";
    std::string parameterMeasure  = "Ctrl+G";
    std::string vernierCreate     = "Ctrl+H";
    std::string switchPageUp      = "F5";
    std::string switchPageDown    = "F6";
    std::string jumpZero          = "F7";
    std::string zoomIn            = "F8";
    std::string zoomOut           = "F9";
    std::string zoomFull          = "F10";
    std::string saveFile          = "Ctrl+S";
    std::string saveAs            = "Ctrl+Shift+S";
    std::string exportFile        = "Ctrl+E";
    std::string deviceConfig      = "Ctrl+1";
    std::string protocolDecode    = "Ctrl+2";
    std::string labelMeasurement  = "Ctrl+3";
    std::string dataSearch        = "Ctrl+F";
    std::string closeSession      = "Ctrl+W";
};

class AppConfig
{
private:
  AppConfig();
  ~AppConfig();
  AppConfig(AppConfig &o);

public:
  static AppConfig &Instance();

  void LoadAll();
  void SaveApp();  
  void SaveHistory();
  void SaveFrame();
  
  void SetProtocolFormat(const std::string &protocolName, const std::string &value);
  std::string GetProtocolFormat(const std::string &protocolName); 

  inline bool IsLangCn()
  {
    return frameOptions.language == LAN_CN || frameOptions.language == LAN_TW;
  }

  static void GetFontSizeRange(float *minSize, float *maxSize);
  // Returns the optimal default font size for the primary screen's DPI.
  // Targets ~12 effective physical pixels, keeping Chinese characters legible.
  static float GetDefaultFontSize();

  // The theme is a plain id stored in frameOptions.style (THEME_STYLE_*).
  // Theme tokens and colours belong to the UI, not to the core.
  static bool IsDarkTheme(const std::string &style);
  bool IsDarkStyle();

public:
  AppOptions      appOptions;
  UserHistory     userHistory;
  FrameOptions    frameOptions;
  ShortcutOptions shortcutOptions;
};
