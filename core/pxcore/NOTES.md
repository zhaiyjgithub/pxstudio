# pxcore without Qt (design P7)

pxcore, the bridge (`ext/pxstudio-core/cpp`) and their tests no longer use Qt. The core links no
Qt, ICU or libpython; the ctest `pxcore_no_qt` checks the test binaries with `otool -L` / `ldd`.
Nothing is left unfinished: all five stages are done.

## What replaced each Qt facility

| Qt | Replacement |
| --- | --- |
| `QString`, `QByteArray`, `QStringList`, `QVector`, `QHash`, `QMap` | `std::string` (UTF-8), `std::vector`, `std::unordered_map`, `std::map`; helpers in `pv/util/strutil` (format, split, join, trim, ASCII case, `to_int`/`to_double` with Qt's failure rules, `number` with Qt's rounding) |
| `QVariant`, `QColor` | `pv/util/value.h` (`Value`, keeps integer widths because `iooptions` matches GVariant types), `pv/util/color.h` |
| `QFile`, `QDir`, `QFileInfo`, `QTemporaryDir`, `QStandardPaths` | `std::filesystem`, `std::fstream`, `pv/util/paths` (`app_data_dir`, `executable_dir`), `pv/util/tempdir` |
| `QJsonDocument` and friends | `pv/util/json` over nlohmann_json |
| `QDateTime`, `QElapsedTimer` | `pv/util/timeutil`, `std::chrono` |
| `QSettings` | `pv/util/settings` (INI file) |
| `QCoreApplication`, `QTimer`, `QThread`, `QEventLoop`, `QMetaObject::invokeMethod`, signals and slots | `pv/util/eventloop` and `pv/util/signal` |
| `QMutex` | `std::mutex` |

## JSON

nlohmann_json 3 (MIT) was already a dependency (`rpc_dispatcher`) and is header-only, so no new
dependency. Session files (`.dsc`, the decoders entry of `.dsl`) and the bridge's JSON strings
were written by `QJsonDocument::toJson`, and the bytes matter. `util::dump_compact` and
`util::dump_indented` are a hand-written serializer that reproduces Qt's format (sorted keys,
4-space indent, `"key": value`, empty container forms, integral doubles without a fraction,
shortest round-trip doubles, Qt's exponent rule, `\u00xx` escapes, raw UTF-8). `util::parse` is
strict where Qt is lenient in five cases (see `json.h`, `kQtLenient` in `test_json_golden.cpp`);
this only affects malformed files.

## Dispatcher

`EventLoop` is owned by the core thread: FIFO tasks, timers ordered by (due time, sequence), tasks
run before due timers in a turn, `post`, `post_after`, `post_every`, `cancel`, `invoke`,
`invoke_and_wait`, `process_events` (re-entrancy safe), `run_until`, and a dispatch hook. The
bridge installs the hook that takes `g_render_lock` exclusively around every dispatch with the
`t_dispatch_depth` nesting rule (what `CoreApp::notify` did). `Signal<Args...>` has Direct and
Queued connections; a Queued slot is dropped when the loop is gone, when disconnected before
delivery, or when its guard (`weak_ptr<void>`, standing for Qt's context object) has expired.
Deviation from plan.md: the emit method is `fire()`, not `emit()`, from when QtCore headers were
still included. It can be renamed now. The Rust side (`core.rs`, `pump.rs`) only had comment edits.

## Settings

Measured on the base build: the bridge never set an organization name, so QSettings used
`~/Library/Preferences/com.trolltech.unknown-organization.<app>.plist`. Nothing in the shipped app
reaches `AppConfig::LoadAll`, `SaveApp`/`SaveHistory`/`SaveFrame` (only `SetProtocolFormat`, which
has no caller) or `DiskCacheSettings::load/save`, so no preference file was written or read before
and none is now. The code was converted for completeness: `Settings` writes an INI file with
`Group/key` keys (macOS `~/Library/Preferences/unknown-organization[.<app>].ini`, Linux
`$XDG_CONFIG_HOME|~/.config/Unknown Organization/<app>.conf`, Windows
`%APPDATA%\Unknown Organization\<app>.ini`), and writes nothing when nothing changed. Old plist
files are not read.

## Golden-file approach

The Qt build produced `test/golden/{json_cases,strutil_cases,timeutil_cases}.txt`, `session.dsl`
and `session.dsc` once (FEAT-001). The generator is deleted with Qt; the data stays. Tests:
`test_json_golden`, `test_strutil`, `test_timeutil` compare the new helpers with the corpus;
`test_file_compat` (ctest `pxcore_file_compat_save`/`_load`) saves a deterministic session and
compares it with the golden `.dsl` entries (only the `trigger time` header line is masked) and
re-saves the sample chunks of a loaded golden file. To regenerate the data you would need the
base commit 690c63e with Qt installed and `-DPXCORE_GOLDEN_GEN=ON` (the option existed up to the
FEAT-001 to FEAT-003 commits).

## Behaviour notes for later work

- `executable_dir` is set by the bridge from `resource_dir`, not the host executable's folder.
- `QString::size/left/mid` on non-ASCII text now count bytes; only ASCII ids and file names are
  measured in pxcore. `to_lower`/`to_upper` are ASCII only; `utf8_length` counts code points.
- `pxcore` now declares `target_compile_features(pxcore PUBLIC cxx_std_17)`. Qt6::Core used to
  supply C++17 to the bridge project, which is configured apart from `core/`; without this the
  bridge compiled as C++11/14 and failed.
- `test_format_integration`, `test_input_fixtures`, `test_output_fixtures` and
  `test_deviceagent_capability` are converted but not registered in any CMake target (they did not
  build in this tree before either: stale include paths and missing stubs).
- `test_channeltint.cpp` was removed (it tested view code that is not in this tree).
- A few comments still describe the old Qt behaviour on purpose (helpers that mirror Qt rules,
  `session_service.cpp` thread notes).

## Size

PXStudio.app: 110 MB (113052 KB) before, 67 MB (68108 KB) after (`du -sh` / `du -sk`).
Removed: QtCore.framework 6.4 MB, libicudata 32 MB, libicui18n 3.0 MB, libicuuc, libpcre2-16,
libdouble-conversion, libb2, libzstd. `Frameworks/` now holds glib, intl, pcre2-8, libusb, fftw3 and
`c_decoders` (13 MB). `otool -L` of the executable and every bundled library and plugin shows no
Qt, ICU or Python; `find` for `*Qt*` and `libicu*` in the app finds nothing.

## Edits for the orchestrator

- DESIGN.md: no sentence about the core linking Qt was found (searched for Qt/ICU); the "Development
  notes" can state that `core/` needs only glib, libusb, fftw3, zlib, Boost headers and
  nlohmann_json (no Qt install). Update any "Qt6_DIR" mention in setup docs outside this repo.
- Other docs that name the core's dependencies (README, CI) should drop Qt.
- Optional: rename `Signal::fire` to `emit`, and tidy the remaining Qt wording in comments.
