# PXStudio design notes

PXTOOL (the DSView repo) is the reference for features and behaviour, not for UI design. This
file records each UI redesign and its reason, and every screen's motion inventory before its
code (see AGENTS.md).

## Redesign backlog

Problems found in PXTOOL's UI while splitting the core (P1). Each becomes a redesign entry below
when its screen is built.

| PXTOOL UI | Problem | Direction | Core support |
|---|---|---|---|
| Decoder options modal | Reopened itself while required channels were missing | Inline decoder panel (Sheet or side panel) with a missing-channel state | `DecoderLoadResult.missing_channels`, `check_required_probes()` |
| Protocol dock | Per-decoder rows built inside the dock; C/Py labels appended to names | List driven by session data | `get_decode_signals()` |
| Sampling toolbar timebase knob | The toolbar widget owned DSO zoom | A control bound to the viewport state | `ViewState::hori_knob` |
| Device error popups ("Device is busy", "No channels enabled") | Modal dialogs for transient errors | Toasts or inline banners | `IMessageSink::post_message(level, text)` |
| Save / export dialogs | Format choice mixed with history | Native file dialog plus a format selector | `MakeSaveFile()` / `MakeExportFile()` give default names only |
| Measurement readout | Hover strings, not machine-readable | Measurement card from numeric values | `Measure`, `SessionService::get_measurements` (s, Hz, %) |
| Theme handling | ThemeManager drove QSS and token colours from the core | NSH theme system only (default light/dark + waveform tokens) | Theme id in `AppConfig` |
| Font sizing | Screen-DPI font sizing lived in AppConfig | NSH type scale and system font size | None needed |

## Redesigns

| PXTOOL UI | Redesign | Reason |
|---|---|---|
| Themes `atom`, `ayu`, `*_cards` and the QSS ThemeManager | NSH's default light and dark only, following the system, with a pin to light or dark (`setColorScheme`); nsh.json adds only domain tokens | One semantic token set that every nsh-shadcn component already reads; no per-theme QSS to keep in step; decided in the design doc |
| 55 icons drawn twice (`icons/dark`, `icons/light`), plus PNG measurement glyphs | One Lucide family from `nsh-icon-lucide`, tinted by the text color token | A themed copy of every glyph doubles the work and drifts; vector glyphs in `currentColor` follow both appearances and the density sizes |
| Three fixed bars (`SamplingBar`, `TrigBar`, `FileBar`) of text-and-icon buttons that clip in a narrow window | One `Toolbar` of named groups; icon actions with hints that name the action and its shortcut; groups collapse into a "More" menu by priority, so Start/Stop and the sampling controls stay | The minimum window keeps the frequent actions reachable; one keyboard stop with arrow keys (WAI-ARIA toolbar) instead of a Tab stop per button |
| `dsldial` knob for DSO settings | `NumberInput`: typed value, steps by buttons, Up/Down and Page Up/Down, unit suffix | A knob is hard to set exactly with a pointer and has no keyboard model; the spin button is screen reader friendly |
| `protocollist` QTableView model | `DataTable`: virtualized both ways, rows paged from Rust by `rowCount` / `dataStart` / `onVisibleRowsChange`, keyboard selection, 28pt rows | A million decoded rows scroll as a small table; the view never holds the whole list |
| `SideBar` icon strip with stacked docks | `Dock` (DockArea) for the waveform and the lists below it: tab groups the user drags and splits, with the layout as saved data. The side panels went back to an icon strip in P5 (next row) | Lists need width under the waveform; layouts persist as JSON |
| `QMenuBar` hidden behind the custom title bar on Windows | `AppMenuBar` draws the same `Menu.setApplicationMenu` definition in the app's title bar on Windows and Linux; macOS keeps the system menu bar | One menu definition, shown where each platform shows menus |
| Multi-session tabs of the Qt `MainWindow` | One document tab in the title bar that names the open device and opens a device list (a radio menu) | The core has one session per app for now; the tab is where more sessions go when it has them, and the device switch is the thing the user does there |
| `SamplingBar`, `TrigBar`, `FileBar` in three rows | One toolbar row under the title bar (capture, view groups; later groups join it) | Redesign table above; shell hosts it, features add groups |
| `SideBar` icon strip with stacked panels (first tried as a right dock of tabs in P5) | An activity bar at the right edge (one Lucide icon per panel: Device `cpu`, Trigger `flag-triangle-right`, Measure `ruler`, Decoders `binary`, Search `search`) and one sidebar panel the full height beside it; a press on the shown icon hides the sidebar. The lists stay in the dock's bottom | In the real window the right dock's tab bar fit 2–3 text tabs at 300pt and split into two half-height groups; the Device panel could not show 16 channels. These panels are set once and closed, so one at a time at full height suits them, and an icon strip has room for the panels still to come (glitch filter, MCP). Decided with the user. What is lost: two side panels side by side, and dragging them into the dock; measurements will also show outside the Measure panel (status bar or cursor labels) so reading them does not need it open |
| Error popups (`QMessageBox`) | Toasts from `App.messages` (info, warning, error) | A transient message is not a decision; nothing blocks the capture |
| Start/Stop and zoom reachable only from buttons and Qt shortcuts | One command list: the menu item, the toolbar action and the shortcut call the same function | A label, check or disabled state is defined once |
| `SamplingBar` sample-depth and rate combo boxes with free text, mode switch as a separate bar button | Four `Select`s in the toolbar's Sampling group (work mode, rate, depth, single/repeat/rolling), locked while a capture runs | One control type for every choice from a list; the core rejects changes during a capture, so the controls say so instead of failing |
| Combo box popup as wide as its box, cut short by it | `Select`'s list is as wide as its longest row (title and detail), whatever width the trigger has; the selected row's check sits in the row, not outside it | A narrow toolbar trigger (Device, 112pt) cut names such as "Upstream Compat..."; the list has no reason to match the trigger. No new motion: the popup transition is unchanged |
| `DeviceOptions` modal with channel checkboxes in a grid | The Device panel in the sidebar: demo pattern, a channel list (on/off, colour, name), All / None | Channels are edited next to the waveform they change, without a modal in the way |
| "No channels enabled" modal on Start | An error toast that names the fix ("Turn on a channel in the Device panel") | A transient message; the toolbar stays usable |
| Decoder options modal that reopened itself while required channels were missing | No modal. A decoder is set up in an inline card: channels (a Select of the device's channels each), options (a control per option kind). The card shows "Assign RX" while a required channel is empty and the Add button stays off. A decoder that arrives without a required channel (a session file) shows a "Needs channel" state with the same editor open | A modal that returns by itself blocks the capture; the missing channel is a state of the decoder, shown where the decoder is |
| Protocol dock built per-decoder rows with "C/Py" suffixes on names | One list driven by `Session.decoders()`; names are the decoder's name only (the C/Python split is an implementation detail and there is no Python) | The list follows session data; no label for a thing the user cannot choose |
| Decoder pick from a long menu / dialog list | A searchable `Command` in a popover, sorted by short name: type "i2c" to find it; matches the short name, long name and id | Dozens of decoders; typing is faster than scrolling |
| Protocol list as a Qt table model with a separate row-visibility dialog | `DataTable` paged by `rowCount`/`dataStart`, a row filter `Select` (All rows or one annotation row) and a decoder `Select` | Same data, fewer dialogs; a million annotations scroll as a small table |
| Click on an annotation row moved the waveform by a custom jump | A selected row calls `Session.showRegion(start, end)` (animated zoom to the annotation) | The core owns the viewport; the UI sends one intent |
| Decoder settings edited by reopening a dialog | The card's Settings button opens the same editor inline; "Apply" changes the decoder in place (`Session.updateDecoder`: same instance id and place); a decoder restored from a session file opens with its saved values (`DecoderState.channels`, `.options`) | Settings stay next to the decoder's state |
| Measure dock: a table of hover strings (`"Width: 1.2us"`) filled when the mouse rests over a pulse | A measurement card of numeric values with units (width, period, frequency, duty) formatted by one helper, shown for the measure point that stays set | Hover strings cannot be read after the mouse leaves, copied or tested; the core returns numbers |
| Cursor times in a dock grid with a combo per cursor pair for the delta | One list: each cursor with its time, then the Δ and 1/Δ to the next cursor in time order | The pair combos needed two choices per delta; neighbours are what is read in practice |
| Cursors found by looking for the line in the waveform | A "jump" button per cursor that centres it at the current zoom | A cursor out of view is otherwise lost |
| Measurements only in the dock | `MeasureReadout` for the status bar | Sidebar redesign row: readable with the Measure panel closed |
| File button with a three-level menu (Config, Import, Export, Capture) | A File menu in the application menu with Open, Open Recent, Save Data and Export Data, each with a shortcut | A two-level menu hides the common actions. Open/Save/Export are one click or one key from the menu or the keyboard. |
| "Import DSL Data" (open a `.dsl`) and "Export DSL Data" (save a `.dsl`) | Named Open and Save Data | The names say what the user does; "import" and "export" of the same format confused the two directions. |
| Native file dialog first, then a progress dialog that doubles as the export options form (format radio buttons, cursor range, original/compressed) | One Export dialog: format select, destination path with a Browse button (native save dialog), Export button. Progress is a floating card, not a modal | Format choice no longer lives in the dialog's file filter list or mixes with history. Work continues in the window while a file is written. |
| Progress dialog that closes by itself on a timer, errors in a modal MsgBox | Progress card with a bar; a toast says Saved or the error, the card keeps the error until dismissed | Errors and completion are non-blocking and stay readable. |
| Open: native dialog only | Open dialog: a path field and the five recent files; File > Open Recent; the system's "open with" | NSH has no open dialog that returns a path (see above). Recent files are new: PXTOOL keeps only the last folder. |
| "Save captured data?" message box on the first open after a hardware capture | An alert dialog with Save, Don't Save and Cancel | Same behaviour, with the three outcomes named in the buttons (PXTOOL's box had Yes/No only, and No lost the data without saying so). |
| Save and Save As both open the same dialog (`sc_save`, `sc_save_as`) | One Save Data command | Two commands with one behaviour. |
| Save and export stop a running capture first | Save and Export are disabled while a capture runs | Stopping a capture by saving it is a side effect the user did not ask for; Stop is one click away. Needs no core change. |
| Simple trigger set per channel by clicking trigger icons in the waveform's signal headers (`LogicSignal::set_trig`), with no overview | A channel list in the Trigger panel: one condition Select per channel (Any, Low, High, Rising, Falling, Either edge), a count of the conditions set, and Clear | The whole trigger is visible and editable in one place; the headers had no keyboard model and no summary | **Reversed (P6):** the user asked for the header icons back; the headers carry the five toggles with PXTOOL's click logic and the Trigger panel keeps its list (see "P6 parity").
| Simple / Advanced radio buttons, then a Stages combo box and a vertical tab per stage (16 tabs, disabled past the count), then Stage / Serial tabs | One `Tabs` control: Simple, Advanced, Serial. Advanced is a list of stage cards with Add and Remove; Serial is one form | Three nested selectors collapse to one; only the stages in use are shown; the trigger mode is the tab that is shown (PXTOOL's tab index decided ADV vs SERIAL implicitly) |
| `PopupLineEdit` patterns with an input mask, MSB first (`15 ---- 8 7 ---- 0`), a 32-channel second line | A pattern field per pattern, channel 0 first (the order of the channel list), any length up to the channel count, padded with `X`; invalid symbols show an inline error; one line for 16 or 32 channels | Same order as every other channel list in the app; no mask fighting the cursor; the error says which symbols are allowed |
| Inv combo boxes `==` / `!=` | A "Not" checkbox per pattern | A yes/no choice is a checkbox; `!=` read as a comparison |
| Logic combo box Or / And plus a "Contiguous" checkbox | A `Select` (Or / And) and a checkbox, in the stage card | Kept, labelled |
| Position slider + spin box with a % that only lived in the label | `Slider` and `NumberInput` with a `%` unit, range from the device (`maxPosition`) | One value, two ways to set it; the range follows the hardware depth as PXTOOL computed it |
| Advanced radio button disabled, plus a modal "Stream Mode Don't Support Advanced Trigger!" when chosen anyway | The Advanced and Serial tabs are disabled with a line that says why (stream mode, or the device has no advanced trigger) | The reason is visible before the user tries; no modal |
| Trigger dock edits applied at capture start (`commit_trigger` from the session) | Each change is applied to the core at once (`setLogicTrigger`); a pattern field applies as soon as it holds a valid pattern (shorter ones are padded with `X`) | The core holds the state (AGENTS.md); what the panel shows is what the next capture uses |
| DSO dock: five source radio buttons, two slope radio buttons, hold-off spin box + unit combo + slider, margin slider | Source and slope as `Select`s, hold off as `NumberInput` with a unit `Select` (s, ms, µs), noise sensitivity as a `Slider` with its value | One control type for a choice from a list (as the toolbar's sampling Selects); a typed hold-off value instead of a 0–999 slider whose step depends on the unit |
| Disabled-channel source: a modal, then the source falls back to Auto | The core refuses it; a toast says "Disabled channels cannot be used for triggering" and the source stays | No modal; nothing changes behind the user's back |
| "Waiting for Trigger! n% Captured" / "Triggered!" drawn in the middle of the waveform; "Waiting Trig" / "Trig'd" / "Auto" in the DSO view | The status bar says "Waiting for trigger", "Triggered" or "Auto" next to the capture state while a capture runs; the panel says it too | One place for capture state; the waveform stays readable |
| A summary line with a pattern string (`01XR…`), a search icon that expands a grid of channel name, index and a one-character edit with an input mask | A channel list in the panel: one condition `Select` per channel (Any, Low, High, Rising, Falling, Either edge) with the channel's name and color, a count of the conditions set, and Clear | The pattern is visible and editable in one place; a one-character masked line edit has no keyboard model (the mask swallowed deletes) and offered no list of what the symbols mean. Same control as the Trigger panel's channel list |
| A toggle row that collapses the editor, so the results table could use the room | The conditions and the results are one scrolling panel; the sidebar can be made taller or the panel scrolled | One layout rule for every sidebar panel; no hidden state that decides what a button does |
| Previous / Next walk the results list when it has rows, else search from a "search cursor" kept in the view; both messages are modal boxes ("Pattern not found!", "Already at the last result.", "Search cursor at the end position!") | Previous and Next always ask the core (`search`) from the last hit, or from the left edge of the view before the first one; when the result list holds that hit its row is selected. A miss is a line under the buttons ("No later match"), not a modal | The two modes gave different answers when the list was truncated; one rule is predictable, and the list stays a view of the answer. No modal for an ordinary outcome |
| Search All shows a modal progress dialog, then a table of index, time and sample, then jumps to the first result | Search All fills a virtualized table (`#`, Time, Sample) and shows "n results" (or "10000 results, more exist"); it jumps to the first result as PXTOOL does | Same content; the table is the shared `DataTable`, keyboard and screen-reader operable |
| `MsgBox` "No Sample data!" | The panel's empty state: "Capture or open data to search it" with the controls disabled | The reason is visible before the user tries |
| `zoom_to_search_pos`: zoom to about 5 samples per pixel when the view is zoomed far out, keep the zoom when it is already close, put the hit in the middle | The same rule, in the panel through `Session.setScaleOffset` (the shell reads `viewState`) | Behaviour kept |
| A search cursor line and a hit marker drawn in the waveform | Not drawn (see open points) | Needs the waveform renderer to draw a marker; the view is centered on the hit instead |
| Open dialog that is the system file chooser itself | The Open dialog keeps its path field and recent files; `Browse…` (outline `Button`, icon `folder-open`) next to the field asks the system's open dialog for the path and fills the field. Same layout as Save and Export. | The field stays the one place that shows what will open, and the flow matches Save and Export. |
| Sample depth list is a 1-2-5 series of durations (`1 ms`, `10 ms`, ...) that is rebuilt whenever the sample rate changes | The list is a 1-2-5 series of sample counts, the same for every rate. **Update (P6 demo parity):** counts read in steps of 1024 (`1K`, `2K`, `5K`, `977K`, `1.91M`) and each row adds its duration at the current rate (`128K · 5.243 ms`). | The setting the core stores is a count. A count list does not change under the user when the rate changes, and needs no refresh on a rate event. The duration is still `count / rate`. |
| A modal "Device Options" dialog with a form built from the driver's keys, opened from the toolbar | An "Options" group in the Device panel, always visible beside the channels. | Options are settings the user returns to while capturing and checking channels; a modal hides the traces and the panel. The core returns one plain list with a `kind` per option, so the UI renders a `Switch`, `Select` or `NumberInput` without knowing driver keys. |
| Each key has its own widget class chosen by `SR_CONF_*` | One list of typed data (`Bool`, `Choice`, `Number`) with ranges, units and choices; the UI knows no keys. | New drivers or keys need no UI change. |
| Options apply on a dialog Apply, and a failed set is silent | Each change is applied at once and a refusal shows as a toast through `act`. | Same behaviour as the sampling bar controls. |
| `session.trigger` written by `TriggerDock::get_session`: an object shaped like the dock's widgets (`advTriggerMode`, `triggerPos`, `stageTriggerValue0<i>`, `serialTrigger*`) | The core writes its own `pxstudioTrigger` object under the same `session` entry: `{version: 1, logic: {enabled, position, mode, simple, stages[], serialStart, serialStop, serialClock, serialData, serialChannel, serialBits}}` or `{version: 1, dso: {position, source, slope, channel, margin, holdoff}}`, for the current work mode only | One shape (`LogicTriggerRaw` / `DsoTriggerRaw`) for the bridge, the model and the file. A different key means PXTOOL never misreads it, and PXStudio ignores PXTOOL's object. |
| A file's trigger panel said "A file has no trigger." | "The trigger saved with this file, read-only." | A file now carries a trigger; the form shows it locked. |
| A "Display options" dialog with OK and Cancel | One dialog whose changes apply and are saved as you make them | Preferences with an immediate effect (appearance) need no commit step; one rule for both tabs. |
| A table whose shortcut cell is edited by double click, with a modal warning on a duplicate | A list of commands, each with a keystroke field (Enter applies) and the refusal shown under the field | No modal for a typo; the refusal says why (not a keystroke, kept by the system, used by another command). |
| Qt style themes (atom, ayu, cards …) | Appearance: System, Light, Dark | The app is themed by the NSH tokens; View > Appearance stays and writes the same key. |
| Shortcuts are F-keys by default (F1 start, F8 zoom in …) | The app's `mod+…` shortcuts stay the defaults; every command can be rebound | PXTOOL's defaults are not adopted: they collide with the platform's (F11, macOS function keys). Reset restores the app's own. |
| A plain-text log with a Level combo (Error, Warning, Info, Debug, Verbose) | A table (time, level, source, message) with a level Select ("All records", "Debug and above", "Info and above", "Warnings and errors", "Errors only") | Rows can be filtered, selected and copied; the levels are the log file's five. See "Log panel shows the log file; channel names". |
| Search with Exact, Previous, Next and a match counter | Filter as you type | A narrowed list shows every match at once; stepping through matches in a long text is not needed. |
| Time as a log-file prefix | The record's own time (`HH:MM:SS.mmm`, local) | The core's records carry their time; the panel no longer stamps arrival. |
| Group boxes "Web Console" and "Connect AI Tool" | A status row, an Enable switch with Restart and Web Console buttons, then one row per tool with its command and a Copy button | One column in the sidebar's width; each control says why it is off (an Alert explains it once). |
| The server starts on its own | An Enable switch, off | The server is local network access; the user decides. Needs core to do anything. |
| The server is named `pxtool` in the commands | `pxstudio` | The product name. |
| A dialog with rich text, HTML links and a changelog | A dialog with labelled rows (version, system, website, GitHub, copyright), thanks and a License section in a scroll area | Links are buttons with names a screen reader reads; the license is part of the dialog. |
| The platform About | A custom dialog, not the `about` menu role | The role shows the native panel, which cannot show the license text or links. The menu has Help > About PXStudio on every platform (macOS also keeps its own app menu entry, which shows the native panel with the version). |
| dsldial knob for V/div and timebase | Select (V/div, time per division) and NumberInput (offset) | A list is readable and keyboard-operable; a knob needs a drag and has no value text. |
| Timebase combo in the sampling bar | Select bound to `sampleConfig` in the capture toolbar | Same place, same list, from the core. |
| DSO measure dock / dialog | Table in the Scope panel | One panel with the channel settings; no modal. |
| Trigger level dragged on the waveform | NumberInput in mV in the Trigger panel | Exact values and keyboard input; the drag stays a parity gap. |
| Auto button in the DSO trigger dock | "Auto set" Button in the Trigger panel | Disabled until the scope runs, as the core requires. |
| Timebase combo plus sample-rate combo in DSO mode | One timebase Select, rate as text | The rate is derived; two controls for one setting could disagree. |
| Trigger level handle dragged on the waveform | Level NumberInput in mV | Exact input and keyboard use. |
| Channel name and colour changed through a header menu and a colour dialog | A header row per lane: the colour swatch opens a popover of swatches and a hex field; the name renames in place (double click, Enter or menu) | One place for what a channel looks like; no modal dialog for a colour |
| Row height as a menu of 1X..8X plus Auto, remembered per channel | Same choices in the header's context menu with a check on the current one; Auto fills the free height | Same function, the current choice is visible |
| Scroll bars with arrow buttons | Slim track and thumb from theme tokens, no arrow buttons; arrow keys, Page Up/Down, Home and End scroll when the bar has focus | The arrows repeat what the wheel, the drag and the page keys do; the bar stays narrow (12 pt) |
| One vertical bar over everything | The vertical bar starts below the ruler and scrolls only the lanes and their headers | The ruler and cursor flags stay visible |
| Wheel scrolls lanes when they overflow | Wheel keeps zooming; Alt + wheel and the bar scroll the lanes | The wheel zooms in every waveform view; a mode that depends on content height surprises |
| Keys known from a help page only | Settings > Keyboard lists every key with Reset; menu items show the accelerator | One command list drives menu, keys and settings |
| Modal "Interval(s)" dialog (spin box and slider) shown when Repeat is chosen | A popover on an "Interval" button beside the Capture-mode select. Choosing Repeat opens it; OK sets the interval and the mode. The button stays while Repeat is on so the interval can be edited later. | One modal fewer, and the interval is editable after the mode is chosen. |
| Demo and stream mode: interval fixed at 0.1 s without any UI | Same behaviour. No button. | A fixed value needs no control. |
| "How it works" group box | One help line under the header. | A box of text the user reads once does not need to be a titled group. |
| Channel grid with the columns Ch, Polarity, Glitch filter, Invert, Enable, Threshold, Mode | One compact row per channel: the name and index, an Invert switch, a "Remove glitches" switch, then threshold and mode that are disabled until removal is on. | A grid with two header rows and 7 columns does not fit a 320 pt sidebar. |
| Spin box with the suffix " smp" | `NumberInput` with the unit `smp`. | The shared control. |
| Apply and Clear in a button row below the grid | The same two buttons in a footer that stays visible while the rows scroll. | The result and the buttons stay together. |
| Rows only for channels with data | One row for every logic channel the device has, named as in the Device panel. | Same as PXTOOL; the panel lists the channels the filter can address. |
| `StoreProgress`: start and end cursor `ComboBox`es and an Original / Compressed radio, in the progress modal before the write | One Export dialog with sections: Range ("From" and "To" selects listing "Start/End of capture" and each cursor with its time), Channels (a checkbox per logic channel that is on), Rows (a select: "Only where the data changes" / "Every sample", CSV only). | One dialog instead of a dialog then a modal; the choices sit with the format they apply to. |
| A second "format options" modal (`InputOutputOptionsDlg`) for ascii, bits, hex, analog, wav | The format's own options render inside the Export dialog under the format select, a control per kind (Switch, NumberInput, Select, Input) with the module's description. | No second dialog. |
| Channel subset | Added (PXTOOL has none). | Asked for by the task; the core builds a channel subset of the device instance for the output module. |
| The progress modal's Cancel | A Cancel button on the progress card; a cancel shows a neutral "Export cancelled" toast and no error card. | The card is already the write's place in the UI. |
| "Data range error" message box | The same text inline under the range, and Export is off. | No modal for a mistake the dialog can show. |
| `ProtocolExp` modal: a checkbox per row and a format combo, then the save dialog, then a progress modal | An "Export" button in the Protocol panel header opens a popover with the row checklist (with counts) and a format select; "Export…" opens the system save dialog; the write shows on the files feature's progress card with Cancel. | No modal, the export sits where the list is, and every write shares one progress card. |
| Rows pre-checked: the first | The row the panel shows, or every row with annotations when it shows all rows. | The list the user looks at is what they mean to export. |
| "No data to export" message box | The button is disabled, its accessible name says why ("No data to export", "The decoder is still decoding"). | No modal for a state the button can show. |
| Default name `decoder--yyMMdd-hhmmss` (PXTOOL's double dash) | `decoder-yyMMdd-hhmmss` | PXTOOL's double dash is a slip. |
| Cursor time is a label; a cursor moves only by dragging | The time in each Measure row is a field: type a time and press Enter | A cursor can be placed exactly. |
| Protocol list export is a button of the protocol dock only | The same export is also File > Export Protocol List…, which shows the Protocol panel and opens the export popover; the panel's Export button stays | Every export is found under File, next to Export Data. |
| Zoom buttons act on a "time base" knob in oscilloscope mode, with the same names as in logic mode | In oscilloscope mode the View menu items and the toolbar hints read `Zoom In: shorter time per division`, `Zoom Out: longer time per division` and `Zoom to Fit: fits 10 divisions at the current time per division` | The command does something else there (parity B1), so its name says so. |
| Language is a menu (Help > Language) that applies on restart | A Language row in Settings > General: System, English, 简体中文; it applies at once and is saved | Same as the appearance row: a setting changes what you see when you change it. System follows the operating system. |
| Modal Math, FFT and Lissajous dialogs with OK and Cancel | Three cards in one Function sidebar panel; every control applies at once | A modal hides the waveform it changes. Live controls show the effect while the user chooses, and the core validates each change. |
| FFT window picture hint | A text list of the five windows | The picture explained little and needed a custom drawing. The names are the same as in PXTOOL. |
| Entry in the trigger bar's Display menu | Sidebar panel with an activity bar icon | One place for the three functions instead of a menu entry that opens a dialog for each. |
| Math sources and operation in a dialog | Select controls that list only the enabled oscilloscope channels, from the bridge | The user cannot pick a channel that is off. The lists come from the core, not from constants in the UI. |
| FFT enable that turns the other channels' FFT off silently | One source Select; moving it moves the FFT | The state is visible and there is one control for it. |
| Lissajous percent slider with a text label | Slider with a number readout between `percentMin` and 100 | The bridge states the minimum. |
| Help menu: Manual, Report Issue, Update, Log Options, About, each its own action | One Help menu with Manual, Report a Bug, Check for Updates, Log, About | Same destinations; Log shows the Log tab of the bottom dock instead of opening a log file |
| Search cursor line and hit marker (rows 48, 84) | One marker for the search hit: a line in a tint of the cursor color and a small triangle in the ruler. It is not a numbered cursor, so it does not take a cursor slot, and its state is the Search panel's hit. | PXTOOL draws the search position as a second kind of cursor. A tinted line with a ruler triangle reads as a hit and cannot be confused with the user's cursors. |
| Log search dialog with Find Next / Previous | The filter field of the panel gets Exact, Previous, Next and an "n of m" position | One place; the filter and the stepping share one query |
| Hex field, read-only until its "Input hex" checkbox is ticked | An always editable "Data hex" field under Data value | The checkbox only guarded the field; the pattern field above keeps the other symbols (X, R, F, C) |
| A tab bar under the toolbar, grouped by device, with "Session N" names | The sessions are document tabs in the title bar, named after their device or file (the file's name for a file) | The title bar already held the one device tab; a tab per session in the same place keeps one strip, and a name says what the tab holds, "Session 2" does not |
| Device groups: one device, several sessions of it | One flat list; a device menu (the chevron) in the shown tab switches that tab's device | The group level only mattered for hardware sharing; the bridge keeps one device per tab and the demo in as many tabs as wanted |
| "+" opens another session of the current device | "+" opens a session on the demo device | A second tab can never hold the hardware the first one has open (see Decisions); the demo is always there, the device menu switches it |
| Open replaces the current session's device, after "Save captured data?" | Open always adds a tab; the question moves to closing a tab that holds an unsaved hardware capture | Opening no longer destroys anything, so nothing needs asking; closing does |
| Close via the tab's x only | x on every tab when there are two or more, middle click (browser convention), Mod+W (requested) | The last tab has no close button instead of a refused click |
| Tabs that do not fit the bar | A tab is at most 13rem wide and a long device or file name truncates inside it (its chevron and x stay in the tab). More tabs than fit scroll sideways (wheel or trackpad, no visible bar); the "+" sits outside the scroll, at its right end, just before the panel toggles, and the selected tab (a new one too) scrolls into view (requested) | With many sessions the "+" was pushed out of the window and no new session could be added; the browser's pattern keeps it reachable and every tab one scroll away |
| Load, Store, Default in the File button's "Session" submenu, no result shown | The same three actions as commands (requests below); a toast says what was applied and lists what was skipped, with the reason | PXTOOL shows nothing when a part of a file does not fit (a wrong device is a dialog, the rest is silent) |
| Default loads `<driver><mode>.def.dsc` from the firmware folder and does nothing for a device without one | Same file when there is one; otherwise decoders go, channels come back on under their index, the logic trigger is the default | The demo device has no shipped profile, so Default would never do anything on it |
| Default runs at once | Default asks "Reset to defaults?" first | It removes decoders and renames channels; PXTOOL's decoders went without a question as well, but the action is a menu entry next to Load |
| Store suggests `<driver><mode>.ses.dsc` in the profile folder | Store suggests `<driver><mode>.dsc` in the folder the last session file used (`pxstudio.files.dirs.v1`, key `session`) | PXTOOL's `ses` names are the automatic per-device profile; user files get the plain name |
| Stacking: the "protocol" dialog adds a decoder and a second dialog stacks sub decoders with a drop-down of "stack on" | One New decoder card; a decoder that reads another's output (`DecoderInfo.inputs` has no `logic`) shows a "Stack on" Select of the session's decoders that can feed it, in place of channels. Add stays off until one is chosen. | One flow for both kinds; the card only offers parents that pass type checks, so a mismatched stack cannot be made |
| A stacked decoder is a row of the same list, removed with the decoder | The layers sit under the decoder they read, each with its own x. Removing a layer also removes the layers above it (they read its output). | A layer without its input would be an error row |
| Decode range is typed into the options dialog (two sample numbers) | "Decode between cursors" on the card, enabled with two cursors, and "Whole capture" to clear; the range shows on the card in time | The range is chosen on the waveform, never typed; the button says why it is off |
| Number format is a combo on each decoder row of the Decoders dock | A Select in the Protocol list header, shown only when the decoder has annotations the format changes | The format affects the list, so it sits there |
| Keyword search is a combo in the dock with a count label and two arrow buttons | A search field in the Protocol list header with `n / total`, Previous and Next buttons, Enter and Shift+Enter | One line of controls over the list it searches; the keys of a find bar |
| Protocol list lists one row, or the rows one by one | The all-rows view is merged by start sample | A decoder's rows are one conversation; a row-by-row list hides the order |

## Design system (P3)

Foundations live in `src/ui/` and are the only place controls come from (`src/ui/index.ts`). The Gallery
(`src/ui/Gallery.tsx`, the dev screen's "Gallery" button, or `nsh run src/ui/Gallery.main.tsx`) shows every
component in every variant, size and state; its appearance switch shows light and dark.

Targets: desktop only (macOS, Windows, Linux), compact desktop density.

### Themes and tokens

The theme is NSH's default (shadcn's `neutral`) in light and dark. The app follows the system appearance and can pin
light or dark with `setColorScheme` (the Gallery's switch; settings will persist it). nsh.json's `"theme"` overrides no
default token; it only adds the domain tokens below. Presentation code uses token classes (`bg-wave-bg`,
`text-warning`) or `token()`; no hex, rgb or palette class outside nsh.json.

Semantic tokens (NSH default theme, not overridden):

| Token | Light | Dark | Role |
|---|---|---|---|
| `background` / `foreground` | `oklch(1 0 0)` / `oklch(0.145 0 0)` | `oklch(0.145 0 0)` / `oklch(0.985 0 0)` | Window surface and its text |
| `card`, `popover` (+ `-foreground`) | `oklch(1 0 0)` | `oklch(0.205 0 0)` | Grouped surfaces; popups, menus, tooltips |
| `primary` / `primary-foreground` | `oklch(0.205 0 0)` / `oklch(0.985 0 0)` | `oklch(0.922 0 0)` / `oklch(0.205 0 0)` | The default commit of a decision area |
| `secondary`, `muted`, `accent` | `oklch(0.97 0 0)` | `oklch(0.269 0 0)` | Quieter fills, hover washes, selected rows |
| `muted-foreground` | `oklch(0.556 0 0)` | `oklch(0.708 0 0)` | Secondary text, units, captions |
| `destructive` | `oklch(0.577 0.245 27.325)` | `oklch(0.704 0.191 22.216)` | Destructive actions and errors |
| `border` / `input` | `oklch(0.922 0 0)` | `oklch(1 0 0 / 10%)` / `oklch(1 0 0 / 15%)` | Hairlines; field borders |
| `ring` | `oklch(0.708 0 0)` | `oklch(0.556 0 0)` | Focus rings, drop and resize indicators |
| `chart-1` … `chart-5` | `oklch(0.87 0 0)` … `oklch(0.269 0 0)` | same | Not used for waveforms (see `decode-*`) |
| `radius` | `0.625rem` (10pt) | | nsh-shadcn's `rounded-md` etc. stay Tailwind's steps (no derived radii in the default theme) |

Domain tokens (nsh.json, `src/ui/tokens.ts` types them):

| Token | Light | Dark | Role |
|---|---|---|---|
| `wave-bg` | `oklch(0.985 0 0)` | `oklch(0.178 0 0)` | Waveform canvas, a step off `background` so the plot reads as a region |
| `wave-grid` | `oklch(0.922 0 0)` | `oklch(1 0 0 / 10%)` | Grid lines and ruler ticks |
| `wave-fg` | `oklch(0.269 0 0)` | `oklch(0.922 0 0)` | Default trace, axis labels |
| `cursor` | `oklch(0.546 0.245 262.881)` | `oklch(0.707 0.165 254.624)` | Measurement cursors |
| `trigger` | `oklch(0.646 0.222 41.116)` | `oklch(0.75 0.183 55.934)` | Trigger position and trigger marks |
| `selection` | `oklch(0.623 0.214 259.815 / 16%)` | `oklch(0.707 0.165 254.624 / 20%)` | Selected time range (translucent) |
| `decode-1` … `decode-8` | blue, emerald, amber, violet, rose, cyan, lime, fuchsia at L≈0.54–0.67 | the same hues at L≈0.70–0.84 | A decoder's color, in order (`decodeToken(i)`): its header swatch and the tint of its lanes |
| `ann-1` … `ann-16` | PXTOOL's `DecodeTrace::Colours` (`#ef2929` … `#d7476f`) | the same | Annotation fills, picked by the annotation type (`type % 100 % 16`, as PXTOOL) |
| `ann-fg` | `#000000` | `#000000` | Annotation text (PXTOOL draws black on its light fills) |
| `measure` | `#6d329c` (PXTOOL `View::Purple`) | `#eeb211` (`View::Orange`) | The hover pulse measure's arrows |
| `warning` | `oklch(0.666 0.179 58.318)` | `oklch(0.828 0.189 84.429)` | Warnings only (with an icon or text, never color alone) |
| `success` | `oklch(0.627 0.194 149.214)` | `oklch(0.792 0.209 151.711)` | Success only |

The renderer's palette is `wavePalette()` from `src/ui/tokens.ts`: `token()` values as `#rrggbbaa`, reactive to the
theme and the appearance. Channel colors are user data in the trace model, not tokens.

### Density

| Thing | Size |
|---|---|
| Controls (`size`) | `sm` 24pt, `md` 28pt (default), `lg` 32pt: height, padding, text and icon change together |
| Icon buttons | Squares of the control height |
| Table and list rows | 28pt, 14pt text, tabular numerals |
| Icons | `sm` 14pt (in `sm` controls and dense rows), `md` 16pt |
| Text | `text-xs` 12 (metadata, units), `text-sm` 14 (body, controls), `text-base` 16 (section titles), `text-xl` (window title) |
| Numbers | `tabular-nums`; monospace only for hex data and identifiers |

nsh-shadcn's own sizes are 24/32/36/40pt. `Button`, `IconButton`, `Input`, `NumberInput`, `Toolbar` and `DataTable`
take the app's scale; the re-exported nsh-shadcn controls keep shadcn's (`Select size="sm"`, `Switch`, `Tabs`,
`ToggleGroup size="sm"` are 32pt) until a feature needs them at 28pt, when they get a `ui` wrapper as `Button` has.

### Icons

- One family: Lucide 1.43.0 from the `nsh-icon-lucide` nshm (ISC), drawn by `nsh-icon` in the text color.
- `src/ui/icons.ts` lists the icons the app uses (only those reach the bundle); features write
  `<Icon name="zoom-in" />` or pass `icon="zoom-in"` to `Button`/`IconButton`/`Toolbar` actions. Add a glyph there first.
- The `ui` wrappers never pass nsh-shadcn's own `icon` prop, so every icon the app chooses comes from one source.
  Glyphs nsh-shadcn draws inside its components (a Select's chevron, a Checkbox's check, a Dialog's close) stay
  nsh-shadcn's; they are the same Lucide drawings.
- Icon-only controls always have a label (their screen reader name) and a hint with the shortcut.
- Logic-analyzer glyphs: start `play`, stop `square`, single `step-forward`, repeat `repeat`, cursor `crosshair`,
  measure `ruler`, trigger `flag-triangle-right`, glitch filter `funnel`, search `search`, open `folder-open`,
  export `download`, zoom `zoom-in` / `zoom-out`, fit `maximize-2`.

### Motion tokens

Defined once in `src/ui/motion.ts`:

| Token | ms | For | Class set |
|---|---|---|---|
| `instant` | 120 | Hover washes, color changes | `motionClass.wash` (ease-out) |
| `fast` | 180 | Presses, control states | `motionClass.press` (soft settle `cubic-bezier(0.22,1,0.36,1)`), `motionClass.state` |
| `base` | 240 | Moving into place, glyph swaps, popups leaving | `motionClass.move` (ease-in-out) |
| `slow` | 360 | Reveals: menus and dialogs opening | `motionClass.reveal` (ease-out) |

Distances 4 / 8 / 16pt; press scale 0.97 (buttons) and 0.95 (icon buttons). Every class set ends in
`motion-reduce:transition-none` and presses in `motion-reduce:active:scale-100`; code that animates values uses
`ms(token)`, which is 0 under reduced motion.

### Motion inventory: gap components and the Gallery

| Change | Motion | Reduced motion |
|---|---|---|
| Button / IconButton hover | Wash in, `instant` via shadcn's `transition-all` at `fast` timing | Instant |
| Button / IconButton press | Scale 0.97 / 0.95 on the soft settle, `fast` | No scale |
| Toolbar action hover and press | `accent` wash, scale 0.95, `fast` | Instant, no scale |
| Toolbar toggle on/off | `accent` fill fades, `fast` | Instant |
| Toolbar Start ↔ Stop glyph | Glyph replaced in place (no swap yet; P5 adds the shrink/fade swap, `base`, with the capture state) | Instant |
| Toolbar groups collapse into More | No motion: it follows a window resize, which moves every frame | Same |
| More menu, DropdownMenu, Select, Popover open/close | nsh-shadcn's popup transition: fade, 95% scale and 8pt slide from the trigger, 150ms (shadcn's) | NSH skips it |
| AppMenuBar menus | NSH's menu popup (MenuBar takes classes only, no starting/ending styles) | Same |
| NumberInput step buttons hover/press | `accent` / `muted` wash, `instant` | Instant |
| NumberInput focus | Ring and border color, `instant` | Instant |
| DataTable row hover | `muted/50` wash, `instant` | Instant |
| DataTable selection and paging | No motion: rows are reused cells and data that changes on every scroll step | Same |
| Dock tab hover and selection | Text color and fill, `instant` | Instant |
| Dock handle hover / drag | Hairline turns `ring`, `instant`; drags follow the pointer 1:1 | Same, no transition |
| Dock drop indicator and tab insertion line | NSH's native easing between targets | NSH snaps |
| Dialog / AlertDialog | nsh-shadcn's modal transition (fade and zoom) | NSH skips it |
| Toast | Sonner's slide from the bottom-right edge | NSH skips it |
| Gallery section change | Content swaps (sibling sections, no slide); Tabs selection is nsh-shadcn's | Same |
| Gallery appearance switch | Tokens switch natively, no cross-fade | Same |

Verified in headless tests (states, not the animation curves); the curves need the running app (see the review
notes below).

### Decisions and departures from the design doc (§6.3)

- Icons come from `nsh-icon-lucide` instead of SVG files copied into `src/ui/icons/`: same Lucide drawings, no
  files to keep, and only the imported glyphs are bundled.
- `Toolbar` actions are nsh/base `Button` / `Toggle` drawn with nsh-shadcn's ghost button classes, not nsh-shadcn
  `Button`s inside a `ButtonGroup`: nsh-shadcn's `Button` is a view with a button role, not an nsh/base `Button`, so
  nsh/base's `Toolbar` does not treat it as an item and the arrow keys skip it. Group separators are
  `ToolbarSeparator` hairlines. `ButtonGroup` stays exported for joined segments (zoom out / fit / zoom in).
- Overflow is by group, not by item: a group's actions belong together, and groups with their own controls
  (sample rate) never collapse.
- `DataTable`'s paging API in 0.10 is `rowCount` + `data` + `dataStart` + `onVisibleRowsChange({ range })` (as the
  design doc assumed); a million rows are tested with keyboard End.
- The Gallery shows one appearance at a time with a switch (NSH has no per-subtree appearance); screenshots are taken
  per appearance.
- The runtime text-size tokens of §6.3 (`text-body`, `control-h`, `icon` with `setTheme`) are not added: the theme
  adds only domain tokens for now. They can be added when settings get a text-size option.
- The design doc's popup motion (`slow` in, `base` out, 8pt) differs from nsh-shadcn's 150ms popups; the app keeps
  nsh-shadcn's for its own popups rather than restyling every popup, and uses its tokens for the controls it owns.
- `Menu.setApplicationMenu` is set by the shell (P5); the Gallery's Menus section sets a sample menu while it shows.

### Known issues found in P3

- nsh-shadcn 0.1.3 `Button` is `view().role(Button).on_press(..)`, not `nsh_base::button()`: inside an nsh/base
  `Toolbar` it is not an item (Tab reaches it, the arrows do not move to the next), and it has no `selected` /
  `expanded` / `busy` states. Repro: an nsh/base `Toolbar` with two nsh-shadcn `Button`s; Tab, Right, Space presses
  the first. Upstream candidate: build `Button` on `nsh_base::button()`.
- nsh-shadcn 0.1.3 `DropdownMenuTrigger` has no accessibility role and reports no expanded state, open or closed
  (`app.accessibility("Menu")` is `{ name: "Menu" }`). The app's More button sets `role="button"`.
- nsh-shadcn's Button sizes are 24/32/36/40pt; the app's 28pt `md` is a class override in `ui/Button.tsx`.
- NSH 0.10 (debug builds): an nsh/base `Toolbar` with nsh/base `Button`s logs "a signal was written in a component
  body" twice when it mounts, with no app code writing signals (repro: `<Toolbar><Button/><Button/></Toolbar>` in a
  window). DockArea and MenuBar log the same. Harmless in release; worth an issue upstream.
- NSH has no body text color and nsh-shadcn's outline/ghost Button, Toggle labels and `EmptyTitle` set none, so they
  inherit black in dark mode. Every window root sets `bg-background text-foreground` (App, Gallery, the test
  Fixture); the P5 shell must too.
- nsh-shadcn `PopoverTrigger` / `DropdownMenuTrigger` render a 32pt outline button; in the app's density they take
  `h-7 px-2.5` so they line up with the 28pt `md` controls.

- nsh-shadcn 0.1.3 `Tabs` logs "a signal was written in a component body" twice when it mounts (repro: a window with only `<Tabs value="a">…</Tabs>`); same class as the nsh/base warnings above (found in the trigger step).

Screenshots: `nsh test --target macos src/ui/Gallery.screenshots.test.tsx` writes
`.nsh/screenshots/gallery-<section>-<light|dark>.png` (it skips quietly in headless runs).

## Shell (P5, step 1)

`App.tsx` mounts the main window (hidden system title bar, 40pt, 800×520 minimum, bounds restored) and `src/shell/Shell.tsx`.
The window root sets `bg-background text-foreground`.

| Part | What |
|---|---|
| Title bar (`src/shell/TitleBar.tsx`, `ui/TitleBar`) | App name, `AppMenuBar` (Windows and Linux; nothing on macOS), the device tab, and a `Toolbar` of two toggles (sidebar `mod+b`, lists `mod+j`). Dragging moves the window; NSH pads it for the system's window buttons |
| Toolbar | `Toolbar` under the title bar: capture group (Start/Stop, priority 3), the Sampling group (step 2), view group (zoom out, in, fit, priority 1). Trigger and file groups join it in their steps |
| Dock | `Dock`: the waveform is the center panel (not hideable); the bottom dock (closed at first) holds Protocol and Log |
| Sidebar and activity bar (`src/shell/Sidebar.tsx`, `ui/ActivityBar`, `ui/Split`) | The activity bar (44pt) at the right edge is a vertical tab list of the sidebar panels; the sidebar (320pt at first, 240–560pt, resized by the hairline, fixed as the window resizes) shows the chosen panel with its title. Device shows at first. `mod+alt+1`…`5` choose a panel, `mod+b` hides the sidebar or brings back the last panel |
| Panels | Panels without a feature yet show a placeholder (`Empty`); a feature gives its panel a `render` in `src/shell/panels.tsx` |
| Status bar | Capture state with a dot, sample count, sample rate, enabled channels, device |
| Menu | `Menu.setApplicationMenu` rebuilt in an effect from the command list (`src/shell/commands.ts`, `menu.ts`): Capture, View (zoom, panels, docks, reset layout, appearance); File only off macOS (Quit; the system's app menu has it). Shortcuts: Start/Stop `mod+r`, Instant `mod+shift+r`, zoom `mod+plus`, `mod+minus`, `mod+0`, sidebar `mod+b`, lists `mod+j`, sidebar panels `mod+alt+1`…`5` |
| Persistence (`src/store/prefs.ts`) | `Storage` keys `pxstudio.layout.v2`, `pxstudio.hidden.v2` (v2: the side panels left the dock), `pxstudio.sidebar.v1` (shown panel or `null`, width), `pxstudio.appearance.v1`. A saved sidebar panel that no longer exists falls back to Device. A saved layout whose panels differ from the registered set is dropped for the default (a new panel resets the layout once) |
| Messages | The core's messages become toasts (info, warning, error); the last three of a batch show |

### Motion inventory: shell

| Change | Motion | Reduced motion |
|---|---|---|
| Lists dock open and close | NSH's own dock sizing (no `LayoutAnimation` yet; the design doc's `base` is to be added when the dock offers a hook) | Same |
| Activity bar selection | The `accent` fill slides to the chosen icon (Tabs indicator, NSH's native motion); icon color `instant` | NSH jumps |
| Activity bar press | Scale 0.95 on the soft settle, `fast` | No scale |
| Sidebar show / hide, panel switch | The sidebar appears or leaves and the waveform takes its width at once; the panel content swaps. A `base` width animation needs `ResizablePanel` to animate `visible`, which it does not in 0.10. Open | Same |
| Sidebar resize | Follows the pointer 1:1; the hairline turns `ring` on hover and drag, `instant` | Same |
| Dock handle and tab hover | See the Dock rows above | Same |
| Dock tab selection | Text color and fill, `instant` (Dock) | Instant |
| Start ↔ Stop | The glyph and label are replaced in place. The design doc's shrink/fade swap is not built: nsh/base's Toolbar items have no keyed enter/leave. Open | Same |
| Recording | The status dot breathes (`animate-pulse`); the percentage changes without animation | The dot is still (`motion-reduce:animate-none`) |
| Status text and numbers | Replaced without animation: they change many times a second | Same |
| Device menu, menus, toasts | nsh-shadcn's popup and Sonner transitions | NSH skips them |
| Appearance change | Tokens switch natively | Same |

### Redesign notes

- The Qt toolbars hid actions by clipping; the shell's toolbar collapses whole groups into More, lowest priority first.
- The waveform's tab bar ("Waveform") stays: DockArea draws a tab bar for every group and has no option to hide it for a lone, fixed panel. It costs 32pt of height; revisit when nsh/base offers one.
- Dock panels cannot be closed from their tabs (`closable: false`); hiding a list goes through the View menu so the menu's check and the dock agree on one `visible` state.
- The activity bar's Tab and arrow keys follow WAI-ARIA tabs with automatic activation: Down/Up show the next panel; Space on the shown icon hides the sidebar.

### Notes from the first real window (P4's waveform)

`nsh run` on macOS (debug host) draws the P4 waveform correctly in the real window: channel rows, ruler, grid, cursor line, and the 16-channel demo capture. Wheel zoom and drag pan work with a mouse. The debug host logs "a signal was written" warnings (the known nsh/base ones), not from app code.

## Capture toolbar and Device panel (P5, step 2)

- Toolbar group "Sampling" (`src/features/capture/CaptureControls.tsx`): work mode (only when the device has more than one), sample rate (`sampleConfig().sampleRates`), sample depth, and Single / Repeat / Rolling (`Session.setCollectMode`, new in this step). All four lock while a capture is starting, recording or stopping. The group has its own controls, so it never collapses into More.
- Device panel (`src/features/capture/DevicePanel.tsx`): demo pattern (demo device only), the channels with an on/off checkbox, their colour dot (trace data), index and an editable name; All / None. Locked while capturing.
- Every user-started core call goes through `act()` (`src/store/act.ts`): a rejection becomes an error toast.
- `ui/Select` wraps nsh-shadcn's Select at the 28pt `md` density; features use it instead of the raw nsh-shadcn one.

### Motion inventory: capture controls and Device panel

| Change | Motion | Reduced motion |
|---|---|---|
| Select open / close | nsh-shadcn's popup transition (fade, scale, slide, 150ms) | NSH skips it |
| Select and checkbox hover, focus | nsh-shadcn's washes and rings | Instant |
| Controls lock while capturing | Disabled opacity changes without a transition | Same |
| Channel toggled, renamed | The row and the waveform lane change in place; no animation (data) | Same |
| Error toast | Sonner's slide | NSH skips it |

### Open points

- Done (core gaps): the depth Select lists `SampleConfig.sampleDepths`, the device's own depths (see Core gaps below).
- Done (core gaps): the Device panel's Options group edits the driver's SR_CONF options (`Session.deviceOptions`, `setDeviceOption`).
- Channel colour is shown but not editable; the colour picker comes with the waveform lane headers.
- A sample depth change emits no core event, so another JS realm (the test runner) sees it only after its next settled call. The app has one realm, so the UI is unaffected; the tests read the value back through a settled call.

## Measure and cursors (P5, step 3)

- `MeasurePanel` (`measure` sidebar panel): the cursors (time, Δ between neighbours and 1/Δ, jump, remove, clear, add at the view centre) and the pulse measurement card (width, period, frequency, duty as numbers with units, channel and position, how to set and clear the measure point).
- `MeasureReadout`: a compact one-line readout of the same numbers for use without the panel open.
- Waveform context menu (`WaveformPanel.tsx`): "Add Cursor Here", "Remove Cursor", "Clear Measure Point" while one is set, "Zoom to Fit".
- State stays in Rust: cursors and the measure point come from `viewState()`, measurements from `Session.measurements()` (re-read when the measure point or the capture changes). The feature holds only UI state (the channel chosen for "measure at cursor").
- The status bar shows `MeasureReadout` after the sample rate: the delta between the first two cursors and the pulse at the measure point; it shows nothing while there is nothing to read.

### Motion inventory: measure

| Change | Motion | Reduced motion |
|---|---|---|
| Cursor row added / removed | None: a data row appears in place (the cursor line itself is drawn by the waveform renderer; design 6.4's "new cursor" draw-in belongs to `ext/pxstudio-wave`, see open points) | Same |
| Cursor time, Δ, measurement numbers change | None: numbers are never animated (they change while dragging a cursor and with every capture) | Same |
| Icon buttons (add, jump, remove, clear, measure here) | `IconButton`'s press scale and wash (`motionClass.press`) | `motion-reduce` variants of the class set |
| Channel Select open / close | `ui/Select` popup transition (fade, scale, 150 ms) | NSH skips it |
| Measure card appears / disappears | None: it swaps with the "no measure point" hint in place | Same |
| Context menu | The native menu | OS |
| Hint on icon buttons | `hint()` tooltip | NSH skips it |

### Open points

- Done (UI gaps and i18n): cursor times are typed in the Measure panel.
- The measure point is set from a cursor (`Measure at cursor` with a chosen channel). Pulse measurement applies to logic channels; analog channels are not offered.
- Time is `sample / sampleRate` from the capture status, counted from the first sample (no trigger-relative time). Without a sample rate the rows show samples only.
- "New cursor" draw-in motion (design 6.4) is the renderer's, not done here.
- A "Measure Pulse Here" context-menu item needs `y: e.position.y` added to `WaveContextMenu` in `src/waveform/Waveform.tsx` (one line, outside this feature's boundary) plus a lane lookup by y (`layoutLanes` gives each lane `y` and `height`). Left out here. No bridge change.
- A measure point set or cleared in one JS realm reaches another realm only through its next call that returns the view state (`view()` in `exports.rs` sets only the caller's signal; `setMeasurePoint` emits no core event). The app has one realm, so the UI is unaffected. The tests drive the measure point through the app's controls and read it back with a cursor moved onto itself. Same class as the sample-depth note in DESIGN.md.
- Real window (main checkout, after the merge): the Measure and Decoders panels render in the sidebar and the readout sits in the status bar. In a worktree `nsh run` failed to build (`nsh-testing 0.10.0` against `nsh-dev 0.10.1` in the cargo registry, E0004 `TestStep::PressButton`); the main checkout builds and runs. The add-decoder popover and the cursor flows were checked headless only.

## Decoders and protocol list (P5, step 4)

- **Decoders panel** (sidebar, `src/features/decoder/DecodersPanel.tsx`): an "Add decoder" popover (a searchable
  `Command` over `Decoders.list()`, by short name, matching the long name too), the session's decoders as cards (state, progress, settings, remove), and a
  draft card while a new decoder is being set up.
- **Protocol panel** (bottom dock, `src/features/decoder/ProtocolPanel.tsx`): a decoder chooser, a row filter, and
  a `DataTable` of the chosen decoder's annotations paged from Rust (`Session.annotations`). Selecting a row shows
  its samples in the waveform (`Session.showRegion`).
- The chosen decoder is shared between the two panels (`selection.ts`, a module signal: UI state, not core state).
  Adding a decoder chooses it for the list; the list has its own decoder chooser.

### Motion inventory: decoders and protocol list

| Change | Motion | Reduced motion |
|---|---|---|
| Add-decoder popover open / close | nsh-shadcn's popup transition (fade, 95% scale, slide, 150ms) | NSH skips it |
| Command list hover, keyboard highlight | nsh-shadcn's `accent` wash | Instant |
| Decoder card added / removed | No motion: the list reflows at once (rows of a data list; no keyed enter/leave in nsh/base) | Same |
| Card settings open / close | The editor appears or leaves in place, no height animation (nsh/base has no height transition for a plain view) | Same |
| Progress bar while decoding | `Progress` value follows the core's progress events; no easing (it changes many times a second) | Same |
| State badge changes (Decoding → Ready, Needs channel, Error) | Replaced without animation | Same |
| Select, Checkbox, NumberInput, Input hover and focus | The ui controls' own washes and rings (`instant`) | Instant |
| Remove button hover and press | Icon button wash `instant`, scale 0.95 `fast` | Instant, no scale |
| Protocol row hover | `muted/50` wash, `instant` (DataTable) | Instant |
| Protocol row selection | Fill changes without animation; the waveform's own `viewMix` animation (240 ms) zooms to the region (the core animates `showRegion`) | The view jumps |
| Paging while scrolling | No motion: rows are reused cells | Same |
| Progress fills, annotation counts growing during decoding | Numbers replaced without animation | Same |

### Open points

- `Session.annotations` without a `row` returns annotations row by row, not in time order. The protocol list
  therefore filters to one annotation row by default (the first row that has annotations), with an "All rows"
  choice that shows them row by row. A time-ordered merge across rows would need a core query.
- Annotation `texts` are shown as the longest text. The list has no search or export yet (the Search panel and
  file export are separate steps).
- Decoder channel assignment suggests a trace whose name equals the decoder channel's id or name (case
  insensitive); otherwise the channel is left unassigned.
- The core's names carry an implementation tag ("UART(C)", "Universal ... (C)") and its option descriptions a Chinese
  gloss ("Baud rate(波特率)"). The panels strip both for display (`plain`, `plainDesc` in `spec.ts`); the decoder is
  added with its plain name as label. The proper fix is in the core (names without the tag, and a locale for
  descriptions); the strip then goes.
- Several decoders share a long name (`spi_c` / `spi_fast_c`, `onewire_c` / `onewire_link_c`), so the add list shows
  the short name; the long name shows on the new decoder's card.
- Channel suggestions apply to a restored decoder with a missing channel too, so its editor opens with what the names
  imply and Apply is one press; the user checks it.
- Tests: a decoder removed from the test's own `Session` copy is not heard by the app's copy of the list (the app
  is one realm and settles its own calls), so the tests remove decoders through the card's Remove button and clean
  leftovers before the app opens.
- Not covered by a headless test: the look in a real window (light and dark) and the 240 ms `showRegion` animation;
  the tests check the viewport after it (`samplesPerPixel` shrinks).

### Bridge additions (P5, with the trigger step)

DESIGN.md's open point "Decoders and protocol list" said the core did not report a decoder's channels and options, so the panel kept a JS-side `applied` map and Apply removed and re-added the decoder. That is closed:

- `Session.updateDecoder(instanceId, spec)` changes a decoder's channels and options in place. The instance id and the place in the order stay; the decoder decodes again. Options the spec leaves out keep their value, the channels are replaced by `spec.channels`, `spec.id` is ignored. It fails with `captureInProgress` while capturing, `decoderNotFound` for an unknown id and `invalidRequest` for an option value that does not fit its type.
- `DecoderState.channels` (channel id to trace index; unassigned channels left out) and `DecoderState.options` (option id to value, numbers, booleans and strings; enum values as `DecoderOption.values` lists them) report what the decoder runs with. A decoder restored from a session file reports its saved values.
- The panel keeps no copy of them: the editor starts from `draftOf(info, state, traces)` (`spec.ts`). While a required channel is unassigned, the channels named like the decoder's are suggested for the empty ones, as for a new decoder.

### Parity with PXTOOL: decoders

PXTOOL reference: `pv/dialogs/decoderoptionsdlg.*` (the options dialog) and `pv/dock/protocoldock.*` (the Protocol dock).

| PXTOOL function | PXStudio status | Note |
| --- | --- | --- |
| Add a decoder from a searchable list | done | Popover with a command list; `(C)`/`(Py)` tags are hidden since only C decoders exist. |
| Options dialog opens when a decoder is added | redesigned | An inline card instead of a modal dialog, for new decoders and for settings of existing ones. |
| Channel selector per decoder channel | done | One Select per channel from the device's traces; optional channels marked; required ones flagged while empty. |
| Required channels left empty | done | The card says so, Apply/Add stay off, a decoder restored with a channel missing opens its editor at once. |
| One control per option kind (enum, int, double, string, bool) | done | Select, number input, text field, checkbox. |
| Edit settings of an existing decoder, OK re-decodes | done | `updateDecoder`: Apply keeps the decoder where it is and decodes again; the editor shows the values it runs with. |
| Options restored from a session file | done | `DecoderState.channels/options`. |
| Remove one decoder (asks for confirmation) | redesigned | One press on the card's trash button, no confirmation; the decoder can be added again in two steps. |
| Remove all decoders | not done | No "remove all" command; the list is short. Candidate for `commands.ts`. |
| Decode range from two cursors (start/end combo boxes) | not done | Needs core: `Decoder::set_decode_region` is not on the bridge. |
| Translate parameter names checkbox | not done | A display option of PXTOOL's dialog; not exposed by the core. |
| Stacked decoders (a decoder on top of another's output) | not done | `SessionService::add_decoder` refuses stacking (`stack_on_analyzer_id`). |
| Data format of annotations (hex, dec, bin, ascii) per decoder | not done | Needs core: `DecoderStatus::m_format` is not on the bridge. |
| Python/C engine choice | not applicable | No Python in PXStudio. |
| Decoder only in logic mode | done | The core refuses outside logic mode; the toast shows its message. |

## Files: open, save, export (P5, step 5)

PXTOOL reference: `pv/toolbars/filebar.cpp`, `mainwindow.cpp` (`on_load_file`, `on_save`, `on_export`, `confirm_to_store_data`), `storesession.cpp`, `dialogs/storeprogress.cpp`.

- `FilesHost` (`src/features/files/FilesHost.tsx`) is mounted once in the shell root, after the Toaster: it draws the Open, Save and Export dialogs, the "Save captured data?" alert and the progress card.
- File menu: Open… (`mod+o`), Open Recent, Import (Import Other Formats… and one item per format), Save Data… (`mod+s`), Export Data… (`mod+e`). The toolbar's File group (open, save, export) has priority 0, so it is the first to collapse into More.
- Save and export use the native save dialog (`FileDialog.saveFile` since NSH 0.11; `pickSavePath` before) or a typed path. Open has a path field and the recent files only: NSH 0.10's `Picker.pickFiles` returns bytes, not a path, and the core opens by path.

### What NSH 0.10 gives

- `pickSavePath` (`nsh/desktop`): a native save dialog that returns an absolute path (filters, suggested
  name, start folder, button label). It is the only dialog that returns a path.
- `Picker.pickFiles` (`nsh`): a native open dialog that returns the file's **bytes**, not its path. The
  core opens a file by path (`App.openFile(path)`), so the picker cannot feed it. Staging the bytes would go
  through `fs/promises.writeFile`, which caps at 8 MiB, into a folder the app has no API to name (no temp
  dir). Not done; see "Requests" 1.
- `Application.on("openFiles")`: files the system opens the app with (Finder "Open With", a double click
  on an associated file, a drop on the Dock icon), with absolute paths. Used.
- `fs/promises.exists` checks a destination before a write. Used; a path it may not read counts as "not there"
  and the core replaces the file.
- `nsh.json` has no `capabilities` key, so every API is open. If the orchestrator adds `capabilities`, the
  files feature needs `fs` (read and write on the user's folders) and nothing else (`pickSavePath` needs
  `picker` according to its doc comment; add `"picker": true`). No change to `nsh.json` is made here.

### Import other formats
PXTOOL reference: `pv/mainwindow.cpp` (`on_import_format_triggered`, `on_import_file`), `pv/toolbars/filebar.cpp`, `pv/data/inputimporter.cpp`, `pv/dialogs/inputoutputoptioneditor.cpp`.

#### What was built

- `src/features/import/formats.ts`: the 13 format ids in the core's order (`binary`, `chronovu-la8`, `csv`,
  `isf`, `logicport`, `null`, `protocoldata`, `raw_analog`, `saleae`, `stf`, `trace32_ad`, `vcd`, `wav`),
  their names (`import.format.<id>`), the picker filters, `resolveImportFormat` (PXTOOL's order: the id, then
  the file's extension) and the failure texts (`import:<reason>` from the core to `import.reason.<reason>`).
- `src/features/import/import.ts`: `importOf(core, files)`. `begin(formatId?)` opens the native open dialog
  (`pickOpenPath`) in the Open folder with the format's filters (Import Other Formats: all supported files, then
  one filter per format), resolves the format, calls `App.importPlan` (DSView CSV detection), then shows the
  options step when the format has options, or imports at once. `submit()` calls `App.importFile`; a success
  toasts `Imported <name>` and the core has made and activated the new tab (named after the file's base name).
  A failure keeps the dialog up with the translated reason; no tab is made.
- `src/features/import/ImportDialog.tsx`, mounted by `src/features/files/FilesHost.tsx`. It reuses the Export
  dialog's `OptionField` (now exported from `ExportOptionsFields.tsx`, with `values`/`onChange` props instead
  of the files controller).
- `Files` gained `openDir()` and `rememberOpenDir(path)`: Open and Import share one folder, as
  `userHistory.openDir` does in PXTOOL.
- Commands `file.import` (Import Other Formats…) and `file.import.<id>` (13), enabled with `files.canOpen`;
  File > Import submenu after Open Recent. The per-format commands, like the recent-file slots, cannot be given
  keys in Settings (`isBindable`).

#### Parity table

| PXTOOL function | State | Note |
| --- | --- | --- |
| File > Import > Import DSL Data | done | Open… (existing); not repeated in the Import submenu |
| Import Other Formats… (one dialog, format by filter or extension) | redesigned | One native picker with "All supported files" first and a filter per format; the format comes from the file's extension (`resolveImportFormat`). NSH's `pickOpenPath` does not report the chosen filter, so the filter step of `resolveImportFormatSelection` is not used; the per-format items cover it |
| 13 per-format menu items ("Import <desc>…") | done | File > Import, names translated |
| Native file dialog filtered by the module's extensions, any file when it has none | done | `formatFilters`; binary and null pick any file |
| "Unsupported import format." when no format matches | done | Toast `import.unsupported`, before the core reads anything |
| Remember the last folder (shared with Open) | done | `Files.openDir` / `rememberOpenDir` |
| DSView CSV export detected and switched to csv with preset options | done | `App.importPlan`; the options step says so (`import.detectedCsv`) |
| Per-format options dialog (combo, checkbox, spin box, strict 64-bit text) | redesigned | Options step of the Import dialog, kinds as in PXTOOL; long option lists scroll |
| Invalid number → "Invalid Option" warning, dialog stays | redesigned | Inline field error under the field and Import disabled until it is fixed |
| Cancel in the options dialog aborts silently | done | |
| Opens in a new session tab, named after the file, activated | done | `App.importFile` (core) |
| Two-pass import, csv sample rate/limit applied | done | core `InputImporter` + bridge (FEAT-001) |
| Failure "Failed to import "<file>" as <format>.\n<reason>", nothing created | redesigned | The dialog shows the translated reason inline and stays, so the options can be changed and Import pressed again; no tab is made |
| Import progress | not done | PXTOOL has none (modal block); the dialog shows a spinner and "Importing…" while the core reads |
| Option names and descriptions | as PXTOOL | The core's English names from the libsigrok modules, as PXTOOL shows them and as the Export dialog does for options it has no translation for |

#### Redesigns and reasons

- **Options step after the native picker, not a second modal.** PXTOOL opens a file dialog, then a separate
  options dialog. Here the native picker is still first (it is the only way to get a path), and the options
  appear in one app dialog that also carries the failure reason. The user fixes an option and presses Import
  again instead of starting over from the menu.
- **Inline errors instead of message boxes.** "Invalid Option" and "Failed to import" were modal message boxes.
  A bad number now shows under its field and disables Import; a failed import shows its reason in the dialog.
  Unsupported format is a toast, because no dialog is up yet at that point.
- **Formats without options import at once.** The dialog appears for them only if the import fails, so isf and
  wav behave like PXTOOL (no options dialog) and the failure still has a place to be read.
- **No Import DSL Data item.** Open… already opens `.dsl` (DESIGN.md renamed it); the submenu holds only the
  other formats.

#### Motion inventory: Import dialog

| Change | Motion | Reduced motion |
| --- | --- | --- |
| Import dialog opens (options step) and closes (Import succeeded, Cancel, Escape) | nsh-shadcn Dialog open and close (fade and scale) as shipped | nsh-shadcn Dialog default |
| Dialog appears for a format without options after a failure | same Dialog open | same |
| DSView CSV note, failure reason, field error appear | appear and leave without a transition (`If`) | none |
| Options list scrolls | ScrollArea scrolling, no animation added | none |
| Busy: spinner and "Importing…" in the footer | nsh-shadcn Spinner rotation | Spinner's own |
| File > Import submenu | system menu (macOS) or `AppMenuBar` popups as shipped | as shipped |
| Toasts (imported, unsupported) | nsh-shadcn Toaster | library default |

There is no step change animation: the native picker is the first step and the dialog the second.

### Motion inventory: files

| Surface | Motion | Token |
| --- | --- | --- |
| Open, Save and Export dialogs, Save-captured-data alert | nsh-shadcn Dialog/AlertDialog open and close (fade and scale) as shipped | nsh-shadcn Dialog/AlertDialog defaults (not changed here) |
| Progress card | Appears and leaves without a transition (an `If`; NSH 0.10 has no exit animation for it); the bar fills with the value as nsh-shadcn Progress draws it | none; Progress's own |
| Format select, buttons | the ui layer's own press and wash | `motionClass.press`, `motionClass.wash` |
| Toasts (saved, opened, errors) | nsh-shadcn Toaster | library default |

### Parity with PXTOOL

| PXTOOL function | PXStudio status | Note |
| --- | --- | --- |
| File > Import > Import DSL Data (open `.dsl`) | done, redesigned | Open dialog and `App.openFile`; the file opens as a device. Decoders are restored by the core; `loadResults` is read and a toast names decoders that did not restore. |
| Open dialog filter `*.dsl`, remembered folder | redesigned | Path field, recent files and a Browse button (`App.pickOpenPath`, core gaps). |
| Open from the command line, double click, Finder "Open With" | done (system open) | `Application.on("openFiles")`. A file association needs a bundle setting in `nsh.json` (request 3). Command-line arguments of a first launch are not read. |
| "Save captured data?" before opening a file after a hardware capture | done | Tracked in the UI: a capture started from the commands, or new data from elsewhere, until a save or an open. Asked only for hardware data, as PXTOOL. |
| File > Export > Export DSL Data (save session) | done, redesigned | Save Data: native save dialog or typed path, `Session.save` with progress. Name: `<device>-<yymmdd-hhmmss>.dsl`. |
| Save As (Ctrl+Shift+S) | redesigned | Same command as Save; there is no existing "current file" to overwrite. |
| File > Export > Export Other Formats, per-format menu items | done, redesigned | Export dialog with a format select (formats the open device's work mode can write, from `App.exportFormats`), `Session.export`. |
| Export default name `<device>-<mode>-<time>.<ext>`, last folder, last format | done | Name uses libsigrok's acronym (`la`, `osc`, `daq`) and the capture's start time (parity decision B4); the last folder and last format are kept in `Storage`. Default format CSV. |
| Overwrite confirmation | done | The native dialog confirms in Browse; a typed existing path asks for a second press ("Replace"). |
| Save captured data before a capture starts or the app quits | not done | PXTOOL asks on quit and device switch too; only the open is covered here (quit needs `Application.on("quitRequest")` in the shell). |
| Store progress dialog with percent and error message | redesigned | Progress card (bar and percent), error in the card and a toast. |
| Error messages: no data, no file name, write failure | done | The core's error text is shown; empty data disables Save and Export. |
| Export range from cursor A to cursor B | needs core | `ExportOptions` has `path` and `format` only. |
| Export "Original data" / "Compressed data" (CSV) | needs core | No option in `ExportOptions`. |
| Per-format export options (`InputOutputOptionsDlg`, `sr_output_options_get`) | needs core | The bridge does not list a format's options or take them. |
| Cancel a running save or export | needs core | `Session.save`/`export` return a promise and a progress callback only. |
| File > Import > Import Other Formats (CSV and other `sr_input` modules) | done (see Import other formats) | No import API: `App.openFile` takes `.dsl` only. |
| File > Config > Load / Store / Default session (`.dsc`) | needs core | The bridge has `loadDecoders(json)` only; device and view settings are not a session file. |
| File > Capture (screenshot to png/jpeg) | not done | No window capture in the NSH 0.10 API (`.nsh/types`). |
| Mixed-signal (MSO) save, "multiple data types" error | needs core | The core decides; its error is shown. Not tested here. |
| Open a file in a new tab (`MainWindow::on_load_file` creates a session tab) | not done | The bridge has one session per app; opening replaces the current device. |
| Open dir / session dir / export dir / export format history (`userHistory`) | done | `Storage` keys `pxstudio.files.*.v1`. Session dir is unused (no `.dsc`). |
| Drag a file onto the window | not done | No window drop event in `.nsh/types`. |

### Open requests

1. Done (core gaps): `App.pickOpenPath`; the Open dialog has a Browse button. **A native Open dialog that returns a path.** `Picker.pickFiles` returns bytes. The Rust core
   (`ext/pxstudio-core`) can show one with `nsh_core::file_dialog::OpenDialog` or the platform's own; expose
   `App.pickOpenPath(filters)`. When it exists, the Open dialog gets a Browse button (the path logic in
   `names.ts` and `files.ts` is already independent of how the path is found).
2. Done at merge. **Shell.tsx:** mount the host once, as the last child of the shell's root `View` (it needs a positioned
   parent for the progress card):

   ```tsx
   import { FilesHost } from "../features/files/FilesHost";
   // ... inside Shell(), after <Toaster />
   <FilesHost core={core} />
   ```

   `createCommands` and the menu already create the controller (`filesOf(core)`), so no other change.
   **Without that line the File menu's Open, Save Data and Export Data open dialogs nobody draws**: on this
   branch alone the commands are wired but invisible in the app (the feature's fixture mounts the host and
   its tests use it). Recent files from the menu and the system's open work without it (toasts only).
3. Done at merge. **Toolbar group** (optional): `file.open`, `file.save`, `file.export` are in `commands`; a "File" group in
   the Shell toolbar is `["file.open","file.save","file.export"].map((id) => toolbarAction(commands[id]))`.
4. **nsh.json** (optional): a file association for `.dsl`, so the system's open works from Finder.

### Tests

- `names.test.tsx`: the path, name, format and recent-file rules (pure).
- `Files.test.tsx` on `testing/Fixture.tsx` (the real core, commands, menu and host, plus the three file
  buttons and an Instant Capture button): Open (field, recent list, errors inline, Escape/Cancel), the
  shortcuts Mod+O/Mod+S/Mod+E through the application menu, Save to `.dsl` and reopen it, the `.dsl` suffix,
  Export with the format select and the extension following it, Replace on an existing file, Browse with the
  native save dialog stood in by `open`'s `modules` (`nsh/desktop.pickSavePath`) and its title, button,
  name, folder and filters checked, cancel, a failing write in the progress card and Dismiss, the empty
  path, and "Save captured data?" with Cancel, Don't Save and Save….
- Headless tests cannot read the disk: an app without `capabilities` is refused `fs` in `nsh test`
  ("filesystem read … is not granted by capabilities.fs.read"). So the tests check a save by opening the
  file again and an export by the core's success; the export's content is covered by
  `ext/pxstudio-core/tests/chain.rs`. `exists` is stood in by Storage `fake.exists` in the fixture.
- Not driven: the real native save dialog, the system's `openFiles` event, the progress bar mid-write (the
  demo's writes finish within one frame), the success card's 4 s self-clear.
- The demo device is not hardware, so the fixture asks "Save captured data?" for it (`promptFor`); the app
  asks only for hardware, as PXTOOL.
- Runtime debug warnings: tests that show a toast log one "a signal was written in a component body" (and
  the reopen one "… in an effect") without a target; tests without a toast log none, so they come from the
  nsh-shadcn Toaster, not from this feature's code. Not fixed here.

## Trigger (P5, step 6)

The Trigger sidebar panel (`trigger` in `src/shell/panels.tsx`, icon `flag-triangle-right`) and the trigger state while capturing (status bar). PXTOOL reference: `pv/dock/triggerdock.*` (logic), `pv/dock/dsotriggerdock.*` (oscilloscope), `pv/toolbars/trigbar.*` (when the trigger is offered), `pv/view/viewport.cpp` (`paintProgress`: "Waiting for Trigger!", "Triggered!", "Trig'd", "Auto"), `pv/model/logicsignal.cpp` (`commit_trig`: the simple trigger per channel).

- Capture > Clear Trigger (added at merge) sets the simple trigger to no condition. A "Trigger Settings…" item was not added: View > Trigger (`mod+alt+2`) shows the panel.

### Bridge

- `Session.trigger()`: an accessor of `TriggerState { capabilities, logic, dso }`, refreshed on device, mode and signal changes and on the new `TriggerChanged` core event (so every JS realm sees a change).
- `Session.setLogicTrigger(LogicTrigger)`: `enabled`, `position` (percent before the trigger), `mode` (`simple` / `advanced` / `serial`), `simple` (one symbol per channel, channel 0 first: `0 1 X R F C`), `stages` (advanced: two patterns, inverts, `or`/`and`, contiguous, count), `serial` (start, stop, clock flags, data channel, data value, bits). Applied through libsigrok's `ds_trigger_*` in TriggerDock's order; validated first, so a refused trigger leaves the old one in place. Refused while capturing (`captureInProgress`), outside logic mode and for a file (`invalidState`), advanced/serial without the capability or in stream mode (`configNotSupported`).
- `Session.setDsoTrigger(DsoTrigger)`: `position` (1–99 %), `source` (`auto`, `ch0`, `ch1`, `ch0AndCh1`, `ch0OrCh1`), `slope`, `channel`, `margin` (noise sensitivity 0–15), `holdoffNs` (0–10 s; the model converts to the device's 10 ns unit, as PXTOOL does). Allowed while the scope runs, as in PXTOOL; refused during an instant capture. A source whose channel is off is refused ("Disabled channels cannot be used for triggering").
- `TriggerCapabilities`: `logic` / `dso` (the device's mode), `editable` (not a file), `advanced`, `stream`, `channels`, `maxStages` (16), `minPosition`/`maxPosition` (1–90, less when the hardware depth is below the sample depth, 1 in stream mode, 1–99 in DSO), `dsoFields` (settings the device reports).
- `CaptureStatus.triggerPhase`: `none`, `waiting`, `triggered`, `auto` (DSO without a source).
- The trigger mark on the waveform was already drawn by the renderer from `ViewState.triggerSample` (`trigger` token); nothing new there.

### Motion inventory: trigger

| Change | Motion | Reduced motion |
|---|---|---|
| Mode switch (Simple / Advanced / Serial) | nsh-shadcn `Tabs`: the selection fill moves natively; the form below swaps in place | NSH jumps |
| Position slider drag | Follows the pointer; the number field updates without animation | Same |
| Stage added / removed | No motion: the stage list reflows at once (rows of a data list; nsh/base has no keyed enter/leave) | Same |
| Condition Select, source Select open / close | `ui/Select` popup transition (fade, scale, 150 ms) | NSH skips it |
| Pattern field invalid | Destructive border and ring appear without a transition; the error text appears in place | Same |
| Controls lock while capturing | Disabled opacity changes without a transition | Same |
| Status bar "Waiting for trigger" | The status dot breathes as for recording (`animate-pulse`); the text is replaced, never animated | Dot still |
| Icon buttons (add stage, remove stage, clear conditions) | `IconButton` press scale and wash | No scale |
| Error toast | Sonner's slide | NSH skips it |

### Parity with PXTOOL

| PXTOOL function | PXStudio status | Note |
| --- | --- | --- |
| Trigger offered in logic and DSO modes, hidden in analog (TrigBar `reload`) | done | The panel explains that analog mode has no trigger |
| Trigger dock locked while capturing (logic) | done | Logic controls disabled with a reason; the core refuses changes |
| DSO trigger editable while the scope runs (non-instant) | done | `setDsoTrigger` allowed while running |
| Trigger position 1 … 90 %, capped by hardware depth, 1 in stream mode | done | `capabilities.maxPosition` |
| Simple trigger per channel: X, 0, 1, R, F, C | redesigned | Channel list with condition Selects |
| Simple vs advanced mode | redesigned | Tabs |
| Advanced: 1–16 stages | redesigned | Stage cards, Add / Remove |
| Advanced: two patterns per stage, inverts, Or / And, contiguous, count | done | Per stage card |
| Serial trigger: start, stop, clock flags, data channel, data value, bits 1–16 | done | Serial tab |
| Serial data value as hex (`_serial_hex_lineEdit`, "Input hex") | not done | The data value is a pattern field only |
| 32-channel devices (ext32 pattern lines) | done | Patterns have one symbol per channel up to 32 |
| Advanced trigger refused in stream mode | redesigned | Tabs disabled with the reason; the core refuses too |
| Advanced trigger only where the device supports it | done | `capabilities.advanced`. **Update (P6 demo parity):** the demo no longer lists `SR_CONF_HAVE_ADVANCED_TRIGGER` (PXTOOL's demo does not), so it has the simple trigger only; see "P6 demo parity" for the coverage gap |
| Trigger settings saved in and restored from a session file (`get_session` / `set_session`) | needs core | The session file's `trigger` object is not written or read by the bridge; the trigger lives for the app run only |
| DSO: horizontal trigger position 1–99 % | done | |
| DSO: source Auto / CH0 / CH1 / CH0&CH1 / CH0\|CH1 | done | |
| DSO: refuse a source whose channel is off | done | Core refusal, toast |
| DSO: channel (`SR_CONF_TRIGGER_CHANNEL`) | done | Select of the DSO channels |
| DSO: slope rising / falling | done | |
| DSO: hold off time with unit | redesigned | NumberInput + unit Select |
| DSO: noise sensitivity 0–15 | done | Slider |
| DSO: position disabled for a file | done | `capabilities.editable` |
| "Waiting for trigger" / "Triggered" while capturing | redesigned | Status bar and panel, from `CaptureStatus.triggerPhase` |
| "n% Captured" after the trigger | done | The status bar's existing progress percentage |
| Trigger mark on the waveform | done | Drawn by the renderer (P4) from `ViewState.triggerSample` |
| Auto-trigger on a channel from the DSO view (`auto_trig`) | not done | A DSO view action; comes with the oscilloscope step |
| Trigger time shown in the time ruler / trigger-relative time | not done | Times are counted from the first sample (see the Measure notes) |

### Open points

- The demo device does not run a logic trigger: its captures report `triggered: false` and no trigger sample, and the "Triggered" phase shows once data arrives. The bridge tests check the configuration round trip, the phase while running and the refusals; a real trigger position needs hardware.
- The demo's DSO accepts the position, source and slope but not the channel, hold off or noise sensitivity; setting those on the demo returns `configNotSupported` and the panel shows the core's message. `capabilities.dsoFields` lists only what the device reads back (on the demo, `position`), so the panel does not disable by it.
- There is no enable switch: as in PXTOOL, a simple trigger with no condition is no trigger, and Advanced / Serial are always armed; the panel sends `enabled: true` with each change. An instant capture (`mod+shift+r`) starts with the libsigrok trigger off, as PXTOOL's `try_commit_trigger` does (`ds_trigger_set_en(0)`), and the next normal capture puts the stored trigger back; `Session.trigger()` keeps reporting the stored one.
- Test limits on the demo: it refuses hold off, so a successful hold-off change is covered by the Rust unit test of the 10 ns conversion and the UI test covers the refusal and the unit Select; it has no stream mode and no device-less state, so the stream notice and the "Open a device" text are not driven by a test (the simple-only notice is, through a file).
- Core race (not fixed here, outside the bridge): on the demo, a Stop pressed right after a DSO Start (before the first frame) can leave libsigrok's collect thread running, and the capture never ends. It is not caused by the trigger; `tests/trigger.rs` and `Trigger.test.tsx` wait for the first frame before stopping. Worth a core issue: `SigSession::stop_capture` against a collect thread that is still starting.
- Debug warnings: nsh-shadcn 0.1.3 `Tabs` logs "a signal was written in a component body" twice when it mounts (a window with only `<Tabs value="a">…</Tabs>` repeats it; `Slider` and the panel's own code log none). Same class as the known nsh/base Toolbar/DockArea/MenuBar warnings; worth adding to DESIGN.md's known issues.
- Not seen in a real window: `nsh run` in this worktree fails to build (`nsh-testing 0.10.0` against `nsh-dev 0.10.1`, E0004 `TestStep::PressButton`, as in the Measure step). Light and dark look, and the Tabs/Slider motion, are to be checked in the main checkout after the merge; everything else is covered headless (`Trigger.test.tsx`).
- Done (core gaps): trigger settings are saved in the `.dsl` session entry and restored on open; a file's saved trigger shows read-only.

## Search (P5, step 7)

The Search sidebar panel (`search` in `src/shell/panels.tsx`, icon `search`): find where the captured logic data matches a pattern, and move the waveform there. PXTOOL reference: `PXTOOL/pv/dock/searchdock.*` (the dock: per-channel pattern editor, Previous / Next, Search All, result table), `PXTOOL/pv/dialogs/search.*` (the older pattern dialog), `PXTOOL/pv/view/view.cpp` (`zoom_to_search_pos`), `PXTOOL/pv/data/logicsnapshot.*` (`pattern_search`, `pattern_search_all`).

- View > Find Next (F3) and Find Previous (Shift+F3), added at merge, show the Search panel and step there as its buttons do (`src/features/search/steps.ts`).

### Bridge

- `Session.search(from, forward, pattern)`: the next (`forward`) or previous sample where `pattern` matches, strictly after or before `from`; `null` when there is none. `pattern` has one condition per channel, channel 0 first, the symbols of the trigger: `0` low, `1` high, `X` any, `R` rising, `F` falling, `C` either edge. A hit is the sample where the levels hold, or where the edge is (the first sample after the change).
- `Session.searchAll(pattern, limit?)`: every match in order, at most `limit` (default 10000, as PXTOOL; 1 to 1,000,000), as `SearchResult { hits, truncated }`; `truncated` says there were more.
- Both are built on `LogicSnapshot::pattern_search`. `searchAll` calls it once per hit instead of using `pattern_search_all`, so two edges on consecutive samples are not missed. A channel without data is left out of the pattern, as the core does. Refusals: `noData` (no logic data), `captureInProgress` / `sessionBusy`, `invalidRequest` (a bad symbol, no condition on a channel with data, a bad limit).
- Both run on the core thread and finish before they answer. `pattern_search` cannot be interrupted, so there is no cancel; the limit and the cost of one pass over the capture bound the work. PXTOOL showed a modal progress dialog without a cancel button; the panel shows a "Searching" state on the button instead.
- Searching with the core's `from` strictly excluded means a level pattern that matches sample 0 is only found by a search that starts before it. The panel's first search starts at the left edge of the view; a hit at sample 0 shows in Search All.
- Core code is unchanged (`core/` has no edits), so no ctest case. `ext/pxstudio-core/tests/search.rs` covers it on the demo device.

### Motion inventory: search

| Change | Motion | Reduced motion |
|---|---|---|
| Condition Select open / close | `ui/Select` popup transition (fade, scale, 150 ms) | NSH skips it |
| Search runs | The button shows its busy state (disabled, label "Searching…"); no spinner on the result list | Same |
| Results appear / are cleared | No motion: the list is the rows of a data table; the count text is replaced | Same |
| Hit selected (Previous, Next or a result row) | The waveform jumps to the hit (`setScaleOffset`, no glide: a search may move across the whole capture); the row selection fill follows the hit (`DataTable` row transition, 120 ms) | Fill without the transition |
| Pattern edited | The result list is cleared at once (it answered another pattern); no motion | Same |
| Icon buttons (Clear) | `Button` press scale and wash | No scale |
| Error toast | Sonner's slide | NSH skips it |
No number here changes at the sample rate; hit times are shown as text and never animated.

### Parity with PXTOOL

| PXTOOL function | PXStudio status | Note |
| --- | --- | --- |
| Pattern per channel: `0 1 X R F C` | redesigned | Condition `Select` per channel |
| Only logic channels with data take part | done | The list shows the captured logic channels; the core leaves out the others |
| Previous | redesigned | Core `search` backwards; a miss is a line of text |
| Next | redesigned | Core `search` forwards |
| Search All, capped at 10000 | done | `searchAll`; "more exist" when truncated |
| Result count | done | "n results" |
| Result table: index, time, sample | done | Time uses the sample rate |
| Click a result to jump to it | done | Row selection moves the view |
| Jump to the first result after Search All | done | |
| Zoom to about 5 samples per pixel when zoomed out | done | See redesigns |
| "No Sample data!" / "Pattern not found!" messages | redesigned | Empty state; a line of text |
| Progress dialog while searching | redesigned | Busy button; no cancel (PXTOOL had none) |
| Pattern kept per session and restored when the device is back (`save_state`, `restore_state`) | redesigned | The pattern and answers outlive the panel while the app runs (`state.ts`); another device clears the pattern, a new capture clears the answers. Not kept per device |
| Search cursor drawn in the waveform at the hit | not done | Needs the waveform to draw a marker (an open point) |
| Search in decoder annotations (the Protocol list) | not done | PXTOOL's search dock did not have it either; the Protocol list is a separate feature |
| Search in analog or oscilloscope data | not done | PXTOOL's pattern search is logic only; it needs core work for other data |

### Open points

- A hit marker in the waveform (a line at the current hit, token `primary` or a new `search` token), drawn by the renderer from a sample the view state holds. It needs a field in the view state and the renderer; it is the one thing PXTOOL drew that the panel does not.
- The first search starts at the left edge of the view; PXTOOL started at sample 0 until a hit was found. If a user expects "from the start", a "From start" option is a small addition.
- Mixed patterns (an edge and a level together) search backwards with the level checked one sample before the edge's sample, as PXTOOL's core does; forwards it is checked at the edge's sample. The panel does not hide this; it matters only for patterns that mix both kinds.
- Search runs for as long as one pass over the capture takes and cannot be cancelled (a large capture with a pattern that never matches). A cancel needs an interruptible `pattern_search`.

### Edge arrows in the waveform

PXTOOL reference: `PXTOOL/pv/view/edge_nav_button.*`, `PXTOOL/pv/view/viewport.cpp` (`update_edge_nav_buttons`, `navigate_to_edge`), `PXTOOL/pv/view/sampleconversion.h`. Code: `src/features/waveform/EdgeNav.tsx`, drawn as children of `Waveform`.

- While the mouse is over a logic lane of a stopped logic capture, a 24 pt outline `IconButton` (chevron left / right) sits at each side of the waveform, level with the lane. Previous / Next move the search marker to that channel's previous or next edge (either direction: pattern `X…XC` through `Session.search`), so no bridge change was needed.
- With a marker, a step starts from it; the Search panel's Previous / Next now also start from the marker, so both step on from each other.
- An edge outside the view or within 10% of a side scrolls the view at the same zoom: a quarter in going forward, three quarters in going back (PXTOOL's numbers).
- Each arrow is off when there is no edge that way; the check is two `search` calls while the pointer rests (a drag keeps the last answer, since the view moves every frame).
- A new capture ends the marker and the Search panel's answers for good: the search scope in `src/features/search/state.ts` includes the core's per-session capture count (`CaptureStatus.captures`, added in P6; a first version counted in TSX and missed captures under load). Before, the scope was only "device | running", so the old marker came back on the new data once the capture stopped (and `Marker.test.tsx` passed only by catching the running moment).

| Change | Motion | Reduced motion |
|---|---|---|
| Arrows appear / follow the lane under the pointer / go | None: they are placed at once, as a hover affordance (PXTOOL's show/hide too) | Same |
| Arrow press | `IconButton` press scale and wash | No scale |
| Step to an edge | The marker moves; the view jumps when it scrolls (`setScaleOffset`, no glide), as the Search panel's steps | Same |

| PXTOOL function | PXStudio status | Note |
| --- | --- | --- |
| Previous / next edge buttons on the hovered logic trace, stopped capture only | done | `IconButton` outline, chevrons; token colors instead of PXTOOL's fixed ones |
| Step from the search cursor | done | The marker is the Search panel's hit |
| Step without a search cursor | redesigned | PXTOOL looked past the view's sides (Next after the right side, Previous before the left), so in a fitted view both buttons were off. Here Next finds the first edge from the left side and Previous the last one before the right side |
| Disabled when there is no edge that way | done | |
| Scroll when the edge is within 10% of a side: 25% / 75% in | done | |

### Waveform drawing parity: decode rows, lane tint, marks, hover measure
PXTOOL reference: `pv/view/decodetrace.cpp` (`paint_mid`, `draw_annotation`, `draw_range`, `draw_instant`,
`draw_nodetail`, `draw_unshown_row`), `pv/view/logicsignal.cpp` (`paint_mark`, `measure`),
`pv/view/viewport.cpp` (`paintChannelTint`, `measure`, `paintMeasure`), `pv/view/channeltint.cpp`, `pv/view/trace.cpp`
(`paint_back`). Code: `ext/pxstudio-wave/src/scene.rs` (`decode_lane`, `hint_row`, `mark`, `arrow`, lane tint and
midline), `ext/pxstudio-wave/src/gpu.rs` (shapes), `src/features/waveform/PulseHover.tsx`.
- The quad pipeline draws shapes as well as rectangles: each instance has a shape (rectangle, hexagon with pointed ends,
  rounded rectangle) filled in the fragment shader with an antialiased edge. Everything is still one instanced draw.
- Decode rows follow PXTOOL's rules. A row too zoomed out for its annotations (from the row's shortest and longest
  annotation, `DecoderStack::get_min/max_annotation`, now in `AnnSpans`) shows the "Zoom in for details" line instead of
  boxes. Annotations are hexagons with ends `min(width / 4, 5 pt)` long in `ann-N` by type, text in `ann-fg` (the longest
  text that fits, else the shortest cut with "…"); instants are rounded boxes; ones narrower than 2 pt are lines;
  dense runs are bands in the darker outline shade. A hidden layer's row says "Unshown".
- Data-bit annotations (type 2xx) wider than 20 pt mark the logic channels the decoder reads (`AnnSpans.probes`: channel
  and `srd_channel.type`): a dot at the bit's start (type 1xx channels) or middle (2xx), a small triangle on clock
  channels (0..99), with PXTOOL's matching rule. PXTOOL's marks came from its Python `1:UART`/`1:SPI`/`1:I2C`
  decoders, which number their channels and bit annotations; PXStudio runs only C decoders, so `uart_c`, `spi_c` and
  `i2c_c` now carry the same numbers (RX/TX 209/210 with their data bits 209/210; MISO/MOSI 107/109 with bits
  207/209, CLK 0; SCL 8, SDA 108 with bits 208). The numbers also set those bits' colors, as in PXTOOL; nothing
  else reads the channel types.
- Every trace's lanes are tinted with its color at 38/255 (dark background) or 24/255 (light), decoders with their
  `decode-N` color; DSO lanes are not tinted (PXTOOL's `channel_tint_accepts_signal_type`). Logic lanes have PXTOOL's
  dotted midline. Both are renderer props (`laneTint`, `midline`) that `Waveform` turns on.
- Hover measure: resting the mouse on a logic lane of a stopped capture measures the pulse under it
  (`Session.pulseAt`, stateless, unlike the measure point) and draws arrows along the lane's middle between its edges.
- The hover value on analog and DSO lanes reads the one sample under the pointer through the renderer's own
  `analog_columns` query (one column of one sample), so it needs no bridge call.
- Kept: decode row titles stay in the trace headers (PXTOOL also wrote them at the top of each row inside the
  waveform, which would show them twice here).

| Redesign | What | Why |
|---|---|---|
| Hover measure box drawn on the canvas in translucent blue with orange text, Width/Period/Frequency/Duty Cycle right-aligned | A popover card from the theme tokens (`bg-popover`, `border-border`, label in `text-muted-foreground`, value in tabular figures) beside the pointer, flipped at the right and bottom sides, with no pointer input; values formatted by the Measure panel's helpers | Same readings in the app's own card style, readable in both appearances; the arrows on the lane keep PXTOOL's colors (`measure`) |

| Change | Motion | Reduced motion |
|---|---|---|
| Pulse card appears, follows the pointer, goes | None: placed at once as a hover readout (PXTOOL's too) | Same |
| Floating measurement switch | `Switch`'s own thumb motion | NSH's reduced-motion variant |
| Annotation boxes, zoom hint, marks, tint | Redrawn with the waveform's frame; no motion of their own | Same |

| PXTOOL function | PXStudio status | Note |
| --- | --- | --- |
| "Zoom in for details" on rows zoomed out past their annotations | done | Same width thresholds, in points |
| Hexagon annotations, 16 colors by type, black text, best-fitting text | done | Text width is estimated (the scene does not shape text) |
| Instant annotations as rounded boxes | done | |
| "Unshown" row for a hidden decoder layer | done | |
| Data-bit marks on the decoder's logic channels | done | Needs the numbered C decoders above |
| Channel tint behind each trace, dotted midline | done | |
| Hover pulse measure: arrows and Width/Period/Frequency/Duty box | redesigned | Card style above |
| Row headings drawn inside the waveform | redesigned | In the trace headers only |
| Triangle under the annotation selected in the protocol list (`set_mark_index`) | done | `markedAnnotation` in `src/features/decoder/selection.ts`, renderer prop `annMark`; cleared when the list shows another decoder |
| Hover value on DSO and analog traces (dashed line, point, level, "/out") | done | On the lane under the pointer (PXTOOL's DSO traces share one area); needs the lane's value axis. Not on the math lane |
| "Enable floating measurement" check box (Measure dock) | done | A Switch at the top of the Measure panel, remembered (`pxstudio.hoverMeasure.v1`); turns off the pulse card, its arrows and the analog hover value |

## Core gaps (P5, step 8)

Bridge additions: `App.pickOpenPath(options)`; `SampleConfig.sampleDepths` and `hardwareDepth` (RLE set on `setSampleLimit` past the hardware depth); `Session.deviceOptions` and `setDeviceOption(id, value)` (one plain list from `SR_CONF_DEVICE_OPTIONS`, a `kind` per option); trigger settings in the `.dsl` session entry.

### Native Open dialog (item 1)

### Item 1: native Open dialog that returns a path

#### Motion inventory

None. The `Browse…` button only changes the text of the path field. It adds no
overlay, transition or animation, and reduced motion is unaffected.

#### Redesigns

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Open dialog that is the system file chooser itself | The Open dialog keeps its path field and recent files; `Browse…` (outline `Button`, icon `folder-open`) next to the field asks the system's open dialog for the path and fills the field. Same layout as Save and Export. | The field stays the one place that shows what will open, and the flow matches Save and Export. |

#### Parity

| PXTOOL function | Status | Note |
| --- | --- | --- |
| Browse for a `.dsl` file to open | done | `App.pickOpenPath`, filter "PXStudio data" (`.dsl`), starts in the folder of the field or the last open folder. |
| DESIGN.md Files "Open requests" 1 (core returns a path) | done | Rust only (`nsh_core pick_paths`), no C++. |

#### Open points

- The native dialog needs a window and a file chooser. Headless tests stub it through `FilesDeps.pickOpenPath` (the fixture answers from Storage `fake.open`). The real dialog was not shown in this run. On Linux without a file chooser portal it fails and the Open dialog shows the error in the field (`invalidState`).
- Awaiting `pick_paths` inside a `#[module]` async fn compiles; whether it runs correctly in the real app needs a look in `nsh run`.

#### Hardware

None.

### Sample depths and device options (items 2 and 3)

### Item 2: the device's own sample depths
#### Motion inventory
None. The sample depth `Select` only changes its list of items; it adds no overlay, transition or animation beyond the existing `Select` popup.
#### Redesigns
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Sample depth list is a 1-2-5 series of durations (`1 ms`, `10 ms`, ...) that is rebuilt whenever the sample rate changes | The list is a 1-2-5 series of sample counts (`1 K`, `2 K`, `5 K`, ...), the same for every rate. | The setting the core stores is a count. A count list does not change under the user when the rate changes, and needs no refresh on a rate event. The duration is still `count / rate`. |
#### Parity
| PXTOOL function | Status | Note |
| --- | --- | --- |
| Largest depth is `SR_CONF_HW_DEPTH`, else the current limit | done | `SampleConfig.hardwareDepth` (0 when the device does not say). The demo's protocol pattern reports none, so its list tops out at the current limit. |
| 1-2-5 ladder, each aligned up to 1024 samples, stops below 1 K | done | `sample_depth_list` in `bridge.cpp`; ascending, no duplicates. |
| Logic with RLE support: largest is `min(hw_depth * 1024, sw_depth)` | done, needs hardware | `SR_CONF_RLE_SUPPORT` is only on DSLogic devices. `sw_depth` is PXTOOL's 64-bit value (16 G samples logic, 100 M analog). |
| `SR_CONF_RLE` set when the limit is past the hardware depth | done, needs hardware | `set_sample_limit` sets it only when the device supports RLE; other devices skip it. |
| Stream mode: depth from the disk cache size | not done, needs hardware | Needs the disk cache settings and `SR_CONF_STREAM_BUFF`; the list uses the hardware depth. |
| Oscilloscope "depth" is a timebase | not in this step | DSO lists `SR_CONF_MAX_DSO_SAMPLELIMITS` as the largest count. The time-per-division list belongs to the oscilloscope step. |
| Depth not in the list (a loaded file) | done | `depthItems` adds the current limit so the `Select` shows the real value. |
#### Open points
- The RLE flag and stream-mode depth could not be exercised: the demo device has neither.
### Item 3: device options from the driver's SR_CONF description
#### Motion inventory
None. The Options group lists rows in place (no overlay, transition or animation). Choice options use the existing `Select` popup; the number and bool rows change in place. Reduced motion changes nothing.
#### Redesigns
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| A modal "Device Options" dialog with a form built from the driver's keys, opened from the toolbar | An "Options" group in the Device panel, always visible beside the channels. | Options are settings the user returns to while capturing and checking channels; a modal hides the traces and the panel. The core returns one plain list with a `kind` per option, so the UI renders a `Switch`, `Select` or `NumberInput` without knowing driver keys. |
| Each key has its own widget class chosen by `SR_CONF_*` | One list of typed data (`Bool`, `Choice`, `Number`) with ranges, units and choices; the UI knows no keys. | New drivers or keys need no UI change. |
| Options apply on a dialog Apply, and a failed set is silent | Each change is applied at once and a refusal shows as a toast through `act`. | Same behaviour as the sampling bar controls. |
#### Parity
| PXTOOL function (`DeviceOptions` binding) | Status | Note |
| --- | --- | --- |
| `SR_CONF_VTH` (double, 0 to 5 V, step 0.1) | done, needs hardware | **Update (P6 demo parity):** the demo's test affordance is gone (PXTOOL's demo has no VTH); the number control is tested on a stand-in list (`Options.test.tsx`). |
| `SR_CONF_CLOCK_EDGE`, `RLE`, `RLE_SUPPORT`, `CLOCK_TYPE`, `TRIGGER_OUT`, `INSTANT`, `PWM0_EN`, `PWM1_EN` (bool) | done, needs hardware | **Update (P6 demo parity):** the demo's `CLOCK_EDGE` affordance is gone; the bool control is tested on a stand-in list (`Options.test.tsx`). |
| `SR_CONF_MAX_HEIGHT`, `MAX_HEIGHT_VALUE`, `BUFFERSIZE`, `ZERO`, `STREAM`, `TEST`, `STATUS` (choice from a GVariant list) | done | Demo has `MAX_HEIGHT`; others need hardware. A choice's id is the string itself, or the number in decimal. |
| `OPERATION_MODE`, `BUFFER_OPTIONS`, `THRESHOLD`, `FILTER`, `EX_TRIGGER_MATCH` (choice from an `sr_list_item` list) | done, needs hardware | Ids are the item id as a decimal string. The code path has no demo coverage. |
| `BANDWIDTH_LIMIT` (only while `SR_CONF_BANDWIDTH` is on) | done, needs hardware | |
| `PWM0/1_FREQ` (0 to 1 MHz), `PWM0/1_DUTY` (0 to 100 %), `STREAM_BUFF` (1 to 128 GB), `CAPTURE_RATIO` (int, 0 to 100 %) | done, needs hardware | `CAPTURE_RATIO` is written in the device's own integer type. |
| `SAMPLERATE`, `TIMEBASE`, `PROBE_*`, `TRIGGER_SOURCE` | not listed here | The sampling bar, the oscilloscope step and the trigger panel own them. |
| `PATTERN_MODE` | not listed here | The Device panel keeps its "Demo pattern" Select. |
| Option labels translated through `LangResource` | not done | Labels are the driver's English names; the i18n step can map them. |
#### Open points
- Option ids come from a table in `bridge.cpp` (`kOptSpecs`), because `sr_config_info` has no id string. Keys not in the table are skipped, not an error.
- Choices from GVariant lists use the printed value as id and label; a list of tuples (such as timebase) would need its own label, which is why those keys stay with their owners.
- An option is `locked` when the device is a file.

### Trigger in session files (item 4)

### Motion inventory

None. A file's trigger fills the existing form in place; the lock message text changes, nothing animates.

### Redesigns

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| `session.trigger` written by `TriggerDock::get_session`: an object shaped like the dock's widgets (`advTriggerMode`, `triggerPos`, `stageTriggerValue0<i>`, `serialTrigger*`) | The core writes its own `pxstudioTrigger` object under the same `session` entry: `{version: 1, logic: {enabled, position, mode, simple, stages[], serialStart, serialStop, serialClock, serialData, serialChannel, serialBits}}` or `{version: 1, dso: {position, source, slope, channel, margin, holdoff}}`, for the current work mode only | One shape (`LogicTriggerRaw` / `DsoTriggerRaw`) for the bridge, the model and the file. A different key means PXTOOL never misreads it, and PXStudio ignores PXTOOL's object. |
| A file's trigger panel said "A file has no trigger." | "The trigger saved with this file, read-only." | A file now carries a trigger; the form shows it locked. |

### Parity

| PXTOOL function | Status | Note |
| --- | --- | --- |
| Trigger settings saved with the file (`gen_config_json`) | done | `genSessionData` writes `pxstudioTrigger` (logic or DSO of the current mode). A file opened without a trigger writes none. A file opened with one writes it back. |
| Trigger settings restored on open (`set_session`) | done | `open_file` reads the `session` entry and fills the bridge's copy. The same checks as `apply_logic_trigger` (position, symbols `01XRFC`, 1 to 16 stages, serial 1 to 16 bits); an invalid or missing object keeps the defaults without an error. Nothing is armed (a file has no trigger hardware). |
| Reading a PXTOOL-written trigger | not done | PXTOOL's object is a different shape; a `.dsl` from PXTOOL opens with default trigger. |
| Opening a device after a file | done | A file-loaded trigger is dropped; the device's trigger starts at the defaults again. |

### Open points

- DSO restore is covered by the code path, not by a test: the demo's DSO mode has no saved file in the tests. For a DSO file `Session.trigger()` still reads the values the device reports where it reports them, so those win over the saved ones.
- PXTOOL files do not carry `pxstudioTrigger`, so they show the defaults.
- Hardware: none needed.

### Integration

Cross-item notes for the p5-core-gaps branch (items 1 to 4 have their own
NOTES.md in `src/features/files`, `src/features/capture` and
`src/features/trigger`).

### Known flaky test (not this branch's)

`src/shell/Shell.test.tsx` "the application menu's shortcut starts a capture
(Mod+R)" loses the first Mod+R pressed right after `setWorkMode("dso")`
resolves: `toggleCapture` never runs although Start Capture shows enabled; a
press about 50 ms later starts the capture. "the zoom actions drive the view"
fails as its knock-on, because the demo is left in oscilloscope mode.

- It also fails with every `src/` file at base 5a9aa64 (current Rust): the full
  Shell file failed in 1 of 2 runs, and the Mod+R test failed run alone.
- Likely cause, not confirmed in the nsh-testing source: the headless runner
  picks the shortcut from an application menu the app has just replaced.
- `src/shell/**` is outside this branch. Request to the orchestrator: fix the
  test on nsh-build after the merge (wait for the mode to show, plus a frame,
  before Mod+R), and check whether a real user can lose the same shortcut right
  after a mode switch.

### Integration run (iteration 1)

`nsh check` clean; `nsh build` no warnings; `cmake --build core/build` ok;
`ctest --test-dir core/build` 8/8; `cargo test` (ext/pxstudio-core) all
binaries pass; `nsh test` 156 tests: 153 passed, 2 failed (the two above),
1 skipped. No seam between the items was found.

## Settings, log, MCP and about (P5, step 9)

Shortcut defaults: this step kept the app's `mod+…` defaults; parity decision B5 (F1–F10 with PXTOOL's meaning, Find on ⌘G) was applied in the waveform-interaction step, and Settings > Keyboard's defaults follow it. Every command can already be rebound in Settings > Keyboard.

### Settings

The Settings dialog (`src/features/settings/`), opened by File > Settings… (`Mod+,`). PXTOOL reference:
`pv/dialogs/applicationpardlg.cpp` (Display options), `shortcutdlg.cpp`, `pv/config/appconfig.h`.

### Motion inventory

| Change | Motion | Reduced motion |
| --- | --- | --- |
| Dialog opening and closing | nsh-shadcn's Dialog (fade and scale) | NSH skips it |
| General / Keyboard tab switch | NSH's Tabs indicator slide | NSH jumps |
| Appearance choice | The theme switches at once (`setColorScheme`); the ToggleGroup's selected fill changes with `motionClass.state` | No transition |
| Shortcut refused | The row shows its message under the field: no motion | Same |
| Filtering the shortcut list | No motion: rows are added and removed | Same |

### Redesigns

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| A "Display options" dialog with OK and Cancel | One dialog whose changes apply and are saved as you make them | Preferences with an immediate effect (appearance) need no commit step; one rule for both tabs. |
| A table whose shortcut cell is edited by double click, with a modal warning on a duplicate | A list of commands, each with a keystroke field (Enter applies) and the refusal shown under the field | No modal for a typo; the refusal says why (not a keystroke, kept by the system, used by another command). |
| Qt style themes (atom, ayu, cards …) | Appearance: System, Light, Dark | The app is themed by the NSH tokens; View > Appearance stays and writes the same key. |
| Shortcuts are F-keys by default (F1 start, F8 zoom in …) | The app's `mod+…` shortcuts stay the defaults; every command can be rebound | PXTOOL's defaults are not adopted: they collide with the platform's (F11, macOS function keys). Reset restores the app's own. |

### Parity

| PXTOOL function | Status | Note |
| --- | --- | --- |
| Appearance / style | redesigned | System, Light, Dark; saved in `pxstudio.appearance.v1` (prefs.ts) as before; View > Appearance stays. |
| Keyboard shortcuts: edit, duplicate warning, reset defaults | done | Per command; saved in `pxstudio.settings.v1` as `{ shortcuts: { [commandId]: keys } }`; `""` is "no shortcut", as PXTOOL's empty cell. Reset one and Reset all. Menu items, toolbar hints and the activity bar follow. |
| Shortcut recording by pressing the keys | not done | NSH has no raw key event for a field; the field takes the keymap's spelling (`mod+shift+k`, `f5`) and shows the platform's label (`⇧⌘K`). |
| Language | done (UI gaps and i18n) | System, English, 简体中文 in Settings > General. |
| Font size | not done | The density is fixed by tokens (`src/ui/density.ts`). |
| Profile in bar (`displayProfileInBar`) | not done | The app has no equivalent bar. |
| Quick scroll, abort data (`originalData`), auto scroll to latest data, trigger position in the middle | needs core | Options of the capture and the view in the core; the bridge has no accessor. |
| `warnofMultiTrig`, `signalHeightMultiple`, `triggersVisible`, `transDecoderDlg` | needs core | Same, or owned by the trigger, decoder and waveform features. |
| Log options (`ableSaveLog`, `appendLogMode`, `logLevel`) | needs core | See the Log notes. |
| Window geometry, dock state | done elsewhere | The shell keeps the layout and the sidebar (`prefs.ts`). |

### Open points

- The Settings item is in File on every platform, with `Mod+,`. NSH builds the macOS app menu itself and takes no custom item there; if a later NSH lets the app add one, move it.
- Decision for the orchestrator: whether to adopt PXTOOL's F-key defaults for users coming from PXTOOL; they can set them now in Keyboard.
- Reserved keystrokes (`mod+q`, `alt+f4` …) are refused by a short list in `settings.ts`; the keymap refuses the same ones when binding.

### Log

The bottom Log panel (`src/features/log/`). PXTOOL reference: `pv/dock/logdock.cpp`, `logsearch.cpp`.

### Motion inventory

| Change | Motion | Reduced motion |
| --- | --- | --- |
| A message arrives | No motion: a row appears in a virtualized table that changes as fast as the core reports | Same |
| Level select opening | The Select popup (`src/ui/Select.tsx`, nsh-shadcn's 150 ms popup) | NSH skips it |
| Clear, search typing | No motion: the list changes at once | Same |
| Clear button disabling | `motionClass.state` color change from the Button | Button's own `motion-reduce` |

### Redesigns

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| A plain-text log with a Level combo (Error, Warning, Info, Debug, Verbose) | A table (time, level, source, message) with a level Select ("All records", "Debug and above", "Info and above", "Warnings and errors", "Errors only") | Rows can be filtered, selected and copied; the levels are the log file's five. See "Log panel shows the log file; channel names". |
| Search with Exact, Previous, Next and a match counter | Filter as you type | A narrowed list shows every match at once; stepping through matches in a long text is not needed. |
| Time as a log-file prefix | The record's own time (`HH:MM:SS.mmm`, local) | The core's records carry their time; the panel no longer stamps arrival. |

### Parity

| PXTOOL function | Status | Note |
| --- | --- | --- |
| Show the core's messages | done | `Core.messages()` (the last 100); the panel keeps its own buffer of 1000, made when the shell mounts, so it holds messages from the start, shown or not. |
| Level filter | redesigned | Error, Warning, Info (the core's levels), threshold semantics as PXTOOL's combo. Saved in Storage `pxstudio.log.v1`. |
| Debug and Verbose levels | needs core | The core reports only info, warning and error. |
| Search | redesigned | Filter as you type, case-insensitive. |
| Exact match, previous / next match, match counter | not done | Replaced by the filter. |
| Clear | done | Clears the panel's buffer only: the core has no clear, so `Core.messages()` keeps its list. |
| Time stamps | redesigned | Arrival time in the panel. |
| Save log to a file, append mode (`ableSaveLog`, `appendLogMode`) | needs core | The log is the core's (`pv/log.cpp`); the bridge exposes no log file option. |
| Toasts for messages | done | The shell already shows them (`showMessages`). |

### Open points

- Requests for the orchestrator: levels Debug and Verbose, a timestamp and a clear in `App.messages`, and the log-file options in the bridge.
- The Fixture replaces `messages` with a signal the test adds to; the real core emits messages only from device events a test cannot cause on demand.

### MCP
The MCP sidebar panel (`src/features/mcp/`) and the MCP server in `ext/pxstudio-core/src/mcp/` (spec
`.kiro/specs/pxstudio-mcp/`). PXTOOL reference: `pv/dock/mcpcontroldock.cpp`, `pv/api/mcp_transport.cpp`,
`pv/api/rpc_dispatcher.cpp`, `docs/superpowers/specs/2026-06-15-pxtool-mcp-design.md` (DSView repo).

The server (`tiny_http`, `127.0.0.1:10110`, JSON-RPC 2.0, protocol `2025-03-26`, `POST /` and `/mcp`) starts
with the app, like PXTOOL's, and calls the same `api` functions as the UI, so an agent and the user share one
session. It checks `Origin` and `Host` (local only, 403 otherwise), has no token (user decision), and refuses
bodies over 4 MB. The 17 PXTOOL tools keep their names and input schemas
(`ext/pxstudio-core/tests/fixtures/pxtool-tools.json` is the contract). One deliberate difference in a result
(user decision): `get_analyzer_results` moves a decoder's point-marker text `color:#rrggbb` (UART, I2C, SPI) out
of `texts` into the entry's `color` field; PXTOOL passes it through as text, which an agent reads as noise.
`wait_capture` streams progress as SSE when asked. Files are written only to absolute paths; an existing file needs `overwrite: true` and is replaced through
a temporary sibling, so a failed write keeps the old file. Every `tools/call` and every server event goes to the
structured log (source `mcp`) and to the panel's list of recent calls. The headless `nsh test` runner does not
start the server (the test processes would fight for the port).

#### Tools, jobs, sessions and logs
Beyond the 17 PXTOOL tools the server has PXStudio's own: 96 tools and 3 prompts in all. Per-tool detail (arguments,
results, error codes) is in `ext/pxstudio-core/src/mcp/tools/README.md`; the groups are:
| Group | What it covers |
| --- | --- |
| Devices, channels | device options, open device, channel and sample configuration, collect mode, demo pattern |
| Trigger, glitch filter | logic and oscilloscope trigger, apply and clear the glitch filter |
| Sessions, files | list, create and activate sessions; load, store and reset the configuration; `export_data` |
| Data reading | `read_edges`, `read_samples`, `count_edges` (paged, read-only) |
| Measurements, cursors, view | measurements, X and Y cursors, measure points, zoom, region, scale and offset |
| Decoders, search, math, display | update and stack decoders, decode range, annotation format, search, protocol export, pattern search, math, FFT, XY, display options |
| Analysis | `analyze_signal`, `find_glitches`, `find_stalls`, `find_jitter`, `measure_delay`, `check_setup_hold`, `estimate_baud_rate`, `analyze_protocol`, `analyze_dso`, `locate`, `get_job`, `cancel_job` |
| Logs | `list_log_files`, `query_log`, `log_summary`, `group_log_errors`, `log_around`, `compare_log_runs` |
| Prompts | `check_signal_quality`, `check_protocol_errors`, `analyze_last_run_errors` (they name the tools above) |
**Jobs.** A scan over about 50 million edges, or one called with `background: true`, answers `{job_id, state: "running"}`
and runs on its own thread. `get_job` gives progress and, when done, the result the call would have returned;
`cancel_job` stops it. At most 4 run at once; a finished job is kept 10 minutes. `export_data` is a job too (`wait: true`
returns the result directly).
**Sessions.** Tools that run in a session take an optional `session_id`. When it is not the active session, the call makes
it active, as a click on its tab does, which stops the capture of the session that was active. `open_device`,
`create_session` and `activate_session` switch the active session as well. View, cursor and measure-point tools move what
the user sees.
**Logs.** The log is JSON Lines, one `logs/<start time>.jsonl` file per start of the app. `module` is one word in the form
of the core's `LOG_PREFIX`: a lowercase letter, then lowercase letters, digits, `_`, `-` or `/` (`dslogic`, `input/csv`).
A prefix that is a sentence (`got decoder info: 3`) stays in `msg` (user decision), so `module` is a short list of
components and `group_log_errors` groups by module and message template.
#### Connecting a client
Start PXStudio (the server starts with it; the MCP sidebar panel shows the address and has Copy buttons), then:
```sh
claude mcp add --transport http pxstudio http://127.0.0.1:10110
codex mcp add --url http://127.0.0.1:10110 pxstudio
opencode --mcp http://127.0.0.1:10110
```
Kiro: add this to `mcp.json` (workspace `.kiro/settings/mcp.json` or the user file):
```json
{ "mcpServers": { "pxstudio": { "url": "http://127.0.0.1:10110/mcp" } } }
```
`scripts/mcp-smoke.sh [url]` checks a running app end to end (initialize, tools, open the demo device, capture, UART decode,
signal analysis, CSV export, log queries, prompts) and exits non-zero at the first failing step. It changes the live
session and writes its exports to a temp directory.
Verified client run: Codex (`-c mcp_servers.pxstudio.url="http://127.0.0.1:10110/mcp"`) called get_devices, open_device,
get_channels, start_capture, wait_capture, get_analyzer_options, estimate_baud_rate (114014 estimated, nearest 115200,
confidence 0.98), add_analyzer, wait_analyzers, get_analyzer_results, analyze_signal, find_glitches and log_summary with no
tool error. Pending: a run with Claude Code (not installed here), and the question whether 96 tools hurt a model's tool
choice; if they do, per-group switches are the follow-up.
#### What was redesigned, and why

| PXTOOL / the old panel | PXStudio | Reason |
| --- | --- | --- |
| An on/off switch plus a Restart button | Three buttons: Start, Stop, Restart. Start is on while the server is off, Stop while it runs, Restart always. | A switch cannot say "it tried and failed". When the port is taken the switch would snap back; with Start the user fixes the cause and presses it again. |
| A badge ("Running"/"Stopped") | A status dot (success, muted, destructive) with the state, and the address under it | The dot reads at a glance; the address is the thing the user copies. |
| Port conflict: a message box or nothing | A destructive `Alert` in the panel: "Port 10110 is in use", what to do, and the system's text as details | The reason stays on screen while the user acts on it. It is the status, not a toast. |
| "Open Web Console" button | Removed | The web console is out of scope (decision 5): a button that does nothing is worse than none. |
| No call history | A table of the last 50 calls: time, tool, result (OK or the error code), milliseconds | The user can see what an AI tool did to the session without opening the log. The core keeps the list; the table is the shared `DataTable`. |
| Connect commands | Kept, with their Copy buttons | Unchanged. |

The core reports `reasonCode` (`portInUse`, `bindFailed`, or empty) and the system's English text as `reason`; the panel translates the code and shows the text only as details.

#### Motion inventory

| Where | What moves | How | Reduced motion |
| --- | --- | --- | --- |
| Status dot | Colour changes between muted, success and destructive when the state changes | `motionClass.wash` (colour transition, 120 ms, ease-out) | No transition |
| Start / Stop / Restart | The pressed button shows a spinner in place of its icon and reads as busy; the other two are disabled meanwhile | The shared `Button` `busy` state and press scale (`motionClass.press`) | No scale, the spinner stays (it is state, not decoration) |
| Failure alert | Appears and disappears with the state; no animation of its own | none | none |
| Copy | The icon becomes a check and the label "Copied" for 1.5 s | Same as before the redesign | unchanged |
| Calls table | A new call is a new top row; the table does not animate rows | none | none |

### About

The About dialog (`src/features/about/`), opened by Help > About PXStudio. PXTOOL reference: `pv/dialogs/about.cpp`.

### Motion inventory

| Change | Motion | Reduced motion |
| --- | --- | --- |
| Dialog opening and closing | nsh-shadcn's Dialog (fade and scale) | NSH skips it |
| A link pressed | The link Button's press settle | Button's own `motion-reduce` |

### Redesigns

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| A dialog with rich text, HTML links and a changelog | A dialog with labelled rows (version, system, website, GitHub, copyright), thanks and a License section in a scroll area | Links are buttons with names a screen reader reads; the license is part of the dialog. |
| The platform About | A custom dialog, not the `about` menu role | The role shows the native panel, which cannot show the license text or links. The menu has Help > About PXStudio on every platform (macOS also keeps its own app menu entry, which shows the native panel with the version). |

### Parity

| PXTOOL function | Status | Note |
| --- | --- | --- |
| Name, version, build | done | `appInfo()` (nsh.json: 1.0.0, build 1); a "Development" badge in dev builds. |
| Operating system | done | `platform.os` and `platform.version`. PXTOOL shows the CPU architecture instead. |
| Architecture | not done | No accessor in NSH or the bridge; a core accessor would give it. |
| Website, GitHub, copyright, special thanks | done | The same texts and addresses as PXTOOL; links go through `openUrl`. |
| Changelogs | not done | PXTOOL reads `NEWS25` / `NEWS31`; this repo has none. |
| License | done | GPL version 3 or later notice, link to the license, and the libraries built on. The full COPYING text is embedded (`copying.ts`, copied from COPYING) and shown in a scroll area. |

### Open points

- `openUrl` needs no capability while `nsh.json` declares none; if capabilities are added later, allow `https`.
- Request for the orchestrator: a version and architecture accessor on the core (`App.version()`), and a NEWS file to show.

## Oscilloscope foundations (P5, step 10)

Fixes parity B1: in DSO mode zoom, wheel zoom and fit step the timebase (`hori_knob`). Bridge additions: the timebase and its choices in `SampleConfig` with `Session.setTimebase`; `Session.channelConfigs` / `setChannelConfig` (V/div, offset, coupling, probe factor, enable); `DsoTrigger` level and `Session.dsoAutoSet`; `Session.dsoMeasurements`.

Not done yet: the menu labels "Zoom In/Out" stay as they are in DSO mode (they step the time per division there); a vertical axis and zero line in the lane (parity row 124); calibration (hardware).

### Bridge and Scope panel

### Bridge: timebase (FEAT-001)

- `sampleConfig()` has `timebaseNs` and `timebases` (ns, longest first, 1-2-5 steps from
  `SR_CONF_MAX_TIMEBASE` to `SR_CONF_MIN_TIMEBASE`). Both are empty/0 outside DSO mode.
- `Session.setTimebase(ns)` takes one of `timebases`. It sets the sample rate to
  `sample limit * 1e9 / (timebase * 10)` (capped by `SR_CONF_MAX_DSO_SAMPLERATE` per DSO
  channel), then `SR_CONF_TIMEBASE`, applies the rate when there is no data, and the view scale
  becomes `timebase * 10 / width` (PXTOOL `commit_hori_res`, `View::timebase_changed`).
  Rejected: outside DSO mode (InvalidState), during an instant capture (CaptureInProgress),
  a value not in the list (InvalidRequest). Allowed while a capture runs, as in PXTOOL.
- `ViewState::hori_knob` is installed in `init_core`: `viewZoom(+1)` selects the next shorter
  timebase, `viewZoom(-1)` the next longer one; the ends of the list stay put. Steps below 0.5
  do nothing (a wheel notch is whole steps).
- `viewFit` in DSO mode keeps scale = timebase*10/width and offset 0 (fix B1: it used the whole
  capture span before, which has no meaning for a scope).
- Pump: `DSV_MSG_DEVICE_DURATION_UPDATED` (6004) marks only config and view dirty.

### Tests

`ext/pxstudio-core/tests/dso.rs` covers the list, `setTimebase`, rejections, zoom steps, fit.
No ctest case: `test_session_headless.cpp` has a headless ViewState, but its demo session runs in
logic mode and a DSO zoom needs the bridge's `hori_knob`, so `dso.rs` is the test.

### Open points

- Hardware timebase limits (`MAX_DSO_SAMPLERATE`, channel sharing) need a real device.

### Bridge: channels, trigger level, auto set, measurements (FEAT-002)
All of these are plain data on `Session`; none is shaped after a panel.

#### `channelConfigs()` / `setChannelConfig(index, patch)`
- `channelConfigs()` is an accessor: one `ChannelConfig` per DSO or analog channel, empty in
  logic mode. Fields: `index`, `kind` (`dso`/`analog`), `enabled`, `vdivMv` + `vdivsMv` (mV per
  division, ascending), `offset` + `offsetMin`/`offsetMax` (the zero line in device offset
  counts, 1 to 255 on the demo; the middle is the middle of the screen), `coupling` +
  `couplings` (`dc`/`ac`/`gnd`, the list the driver offers: DC and AC on the demo),
  `factor` + `factors` (probe attenuation), `autoSet` (an auto set runs on the channel).
- `setChannelConfig(index, {vdivMv?, offset?, coupling?, factor?})` takes only what changes.
  Every given value is checked before one is applied. Allowed while capturing (PXTOOL changes
  vdiv while the scope runs). Rejected: logic mode (`invalidState`), no such DSO/analog channel
  (`channelNotFound`), a channel that is off (`invalidState`), an instant capture
  (`captureInProgress`), a save running (`sessionBusy`), a value not offered (`invalidRequest`).
- Core: `DsoSignal::set_vdiv` (step like `go_vDialPre/Next` but by value, ends a running auto
  set of the vertical scale), `DsoSignal::set_zero_offset`, `AnalogSignal::set_zero_offset`.
  Coupling and factor go through `DsoSignal::set_acCoupling/set_factor`; analog channels write the
  device config directly (`AnalogSignal` has no setters, and its `_volts_per_div` belongs to the
  float-data display range, not to `SR_CONF_PROBE_VDIV`, so it is left alone).
- `SessionService::get_probe_config/set_probe_config` are not used: their double/int32 types do
  not match the core's uint64/byte configs.
- Probe factor list: no driver gives one (PXTOOL lets the user pick), so the bridge offers
  1, 2, 5, 10, 20, 50, 100, 200, 500, 1000 and accepts those. The demo starts at **1000**
  (`SR_V(1)` in `demo.h`; real devices start at 1), which scales every displayed voltage by 1000:
  a demo quirk, not a bridge bug.
- Pump: new `Dirty.probes` set by `ProbesChanged`, `SignalsChanged`, device messages and every
  `FrameEnded` (an auto set moves vdiv between frames; the same event also marks `trigger`).

#### Trigger level and auto set
- `DsoTrigger.level` is the level in **mV at the probe input of `channel`**, with 0 the channel's
  zero volts (`hw offset`, the zero the measurements use): `(hwOffset - triggerValue) *
  vdiv * factor * 10 / (refMax - refMin)`. `levelMin`/`levelMax` (read only) are the levels the
  trigger value can take (6 % to 94.5 % of the screen, as `set_trig_ratio` clamps). The device
  resolves one offset count, so a level reads back within `vdiv * factor * 10 / 254`.
- `setDsoTrigger` applies `level` only when it differs from the level read last, so a form that
  sends back what it read (also after switching `channel`) leaves it alone; to move the level
  and switch the channel at once, send both with a level that differs. It is range-checked
  with the other fields before anything changes: out of range is `invalidRequest`, not clamped.
- `.dsl` files: `pxstudioTrigger.dso.level` is written; a file without it (older) keeps the
  device's level, and a file with it shows the saved level.
- `Session.dsoAutoSet(channel)` is `DsoSignal::auto_start` (PXTOOL's "Auto" button): while the
  scope runs it steps vdiv, the timebase (through `hori_knob`) and the trigger level after each
  frame until it settles or 10 s (`DsoSignal::AutoTime`) pass. `ChannelConfig.autoSet` is true
  meanwhile. Rejected: not DSO mode / channel off (`invalidState`), not running
  (`captureNotStarted`), instant capture (`captureInProgress`), no such channel
  (`channelNotFound`). On the demo the test saw it run until the 10 s limit.

#### `dsoMeasurements()`
- Accessor: one `DsoMeasurement {channel, kind, value}` per enabled DSO channel and
  `DsoMeasurementKind`; `value` is `null` where PXTOOL shows `--`. Units: volts, seconds, hertz,
  percent, pulse count. Refreshed per frame (`DataUpdated`/`FrameEnded` mark `measures`);
  empty outside DSO mode.
- The list is the 20 types between `DSO_MS_BEGIN` and `DSO_MS_END` (the brief said 21): frequency,
  period, positive/negative duty, pulse count, rise, fall, positive/negative width, burst width,
  amplitude, high, low, rms, mean, peak to peak, max, min, positive/negative overshoot.
- Core: `DsoSignal::measure_value(type, double&)` mirrors the `get_measure` switch, so the text
  and the number cannot drift. ctest (`pxcore_session`, headless demo DSO capture) parses every
  `get_measure` text back and compares it with `measure_value`.

#### Tests
`tests/dso.rs`: channel config (defaults, round trips, rejections without change, a channel
that is off, a change while running, analog mode, logic mode), trigger level (round trip, range
errors, other fields untouched on rejection, while running, saved in a `.dsl`), auto set (runs,
ends, refused when stopped / no channel / logic mode), measurements (20 per channel,
`peak to peak = max - min`, `frequency * period = 1`).

#### Needs hardware / open
- Real vdiv and offset ranges, calibration and `hw offset` behaviour (the demo moves `hw offset`
  with the offset only at 200 mV/div and below), real `measure_valid` and measurement values.
- Hardware-logic devices use another trigger value range (`is_hardware_logic()`): the level
  mapping there is untested.
- The analog channel's `_volts_per_div` (display range for float data) is not tied to vdiv.
- A `.dsl` without a `level` key is handled in code (the key is read only when present) but is not
  tested on its own: the existing "old file" test removes the whole session entry.
### UI (FEAT-003)
Files: `ScopePanel.tsx` (sidebar panel "Scope", after Search, `mod+alt+6`; MCP follows it), `ChannelCard.tsx`,
`MeasureTable.tsx`, `format.ts`. The time per division lives in
`src/features/capture/CaptureControls.tsx`, Level and Auto set in
`src/features/trigger/DsoTriggerForm.tsx`. State stays in Rust: `core.channelConfigs()` and
`core.dsoMeasurements()` read `Session.channelConfigs()` / `dsoMeasurements()`; the controls call
`setChannelConfig`, `setTimebase`, `setDsoTrigger`, `dsoAutoSet`.
#### Motion inventory
| Control | Motion |
| --- | --- |
| Time per division, V/div, Coupling, Probe Selects | The `Select` popup's own open/close; no extra motion. |
| Offset, Trigger level NumberInputs | Step buttons and focus ring of `NumberInput`; the value changes at once. |
| Auto set Button | Press feedback of `Button`; enabled/disabled only. |
| Measurements table | None. The numbers change every frame, so they are not animated; tabular numerals keep the columns steady. |
| Scope panel empty state | None (`Empty`). |
| Zoom in DSO mode | The existing 240 ms view transition; the toolbar's timebase text changes at once. |
#### Where each control lives and why
- Time per division: capture toolbar, where PXTOOL's sampling bar had it. In DSO mode it replaces the
  sample-rate Select; the rate follows the timebase, so it is read-only text.
- Vertical settings per channel: the Scope panel, one card per channel, labelled "V/div of channel N".
- Measurements: a table in the Scope panel (DSO only), rows = the 20 kinds, columns = enabled channels.
- Trigger level and Auto set: the Trigger panel, next to slope and source.
#### Redesign
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| dsldial knob for V/div and timebase | Select (V/div, time per division) and NumberInput (offset) | A list is readable and keyboard-operable; a knob needs a drag and has no value text. |
| Timebase combo in the sampling bar | Select bound to `sampleConfig` in the capture toolbar | Same place, same list, from the core. |
| DSO measure dock / dialog | Table in the Scope panel | One panel with the channel settings; no modal. |
| Trigger level dragged on the waveform | NumberInput in mV in the Trigger panel | Exact values and keyboard input; the drag stays a parity gap. |
| Auto button in the DSO trigger dock | "Auto set" Button in the Trigger panel | Disabled until the scope runs, as the core requires. |
#### Parity
| PXTOOL function | Status | Note |
| --- | --- | --- |
| Time per division | done | Select; zoom and wheel step it (`hori_knob`). |
| V/div, offset, coupling, probe factor | done | Per-channel card; offset is in device counts. |
| Auto measurements | done | 20 kinds, `--` where the scope has none. |
| Trigger level, Auto set | done | Level in mV at the probe input. |
| Vertical axis and zero line in the lane | open | Parity row 124. |
| Calibration | open | Needs hardware. |
#### Open points
- The demo's probe factor is 1000, so its voltages read 1000x until a card sets 1x.
- Auto set runs up to 10 s on the demo; its button does not show progress (`ChannelConfig.autoSet` is
  available if a state is wanted).
- Coupling is a Select, not a segmented control, as the device can offer a third value (ground).
- Look in a real window (`nsh run`, light and dark) was not done in this step: no display in the
  automated session. The headless tests cover the controls.

### Time per division in the capture toolbar

### Time per division (FEAT-003)
- In DSO mode `CaptureControls` shows a "Time per division" Select (`capture:timebase`, values
  `sampleConfig().timebases`, formatted like `500 ns/div`) in place of the sample-rate Select, and the
  sample rate as read-only text (`capture:rate-text`), since it follows the timebase.
- The Select is enabled while the scope runs (the core allows it) and disabled in an instant capture.
  The other sampling controls stay locked while a capture runs.
- Motion: the `Select` popup's own.
#### Redesign
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Timebase combo plus sample-rate combo in DSO mode | One timebase Select, rate as text | The rate is derived; two controls for one setting could disagree. |
#### Open points
- Hardware sample-rate caps (`MAX_DSO_SAMPLERATE`) need a real device.

### DSO trigger level and Auto set

### DSO level and Auto set (FEAT-003)
- `DsoTriggerForm` has a Level `NumberInput` (mV at the probe input of the trigger channel, range
  `levelMin`..`levelMax`, step = one device offset count) and an "Auto set" Button.
- Level is sent through `setDsoTrigger({ ...trigger, level })` only when it differs from the level read.
- Auto set calls `dsoAutoSet(channel)`; it is enabled only while a capture runs (not an instant one) and
  the channel is on. The core runs it for up to 10 s.
- Motion: none beyond the controls' own feedback.
#### Redesign
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Trigger level handle dragged on the waveform | Level NumberInput in mV | Exact input and keyboard use. |
#### Open points
- Dragging the level on the waveform is not done (parity row for the trigger line).

## Waveform interaction (P5, step 11)

Trace header column (`src/waveform/TraceHeaders.tsx`), scroll bars (`ui/WaveScrollBar`, renderer `scrollY`), cursor navigation and the PXTOOL keyboard (parity decision B5). Two keys differ from PXTOOL because of the platform and of B5: Add Cursor is Ctrl+H on macOS (⌘H hides the app), and Measure is Ctrl+G on macOS and Ctrl+Alt+G elsewhere (Ctrl+G is Find Next off macOS).

### Motion inventory
Written before the scroll bar code (FEAT-003); the header and picker rows are from FEAT-002.

| Element | Motion | Token | Reduced motion |
| --- | --- | --- | --- |
| Scroll bar thumb | color wash on hover (`bg-border` to `bg-muted-foreground/50`) | `motionClass.wash` (instant, ease-out) | `motion-reduce:transition-none` |
| Scroll bar thumb while dragging | none: it follows the pointer 1:1 with no easing, so it never lags the content | – | – |
| Scroll bar track press (page) | none: the view jumps one page | – | – |
| Scroll bar thumb appears or disappears (content fits or not) | none: a state, not a transition | – | – |
| Lanes and headers scrolling | none: the renderer's `scrollY` and the header offset change in the same frame, so the two cannot drift apart | – | – |
| Trace header colour swatch | wash on hover, `pressClass.icon` on press (ColorPicker) | `motionClass.wash` | `motion-reduce:` counterparts |
| Trace header rename field | appears in place of the name, no transition | – | – |
| Height change | lanes and header rows move to their new size at once | – | – |

### Redesign
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Channel name and colour changed through a header menu and a colour dialog | A header row per lane: the colour swatch opens a popover of swatches and a hex field; the name renames in place (double click, Enter or menu) | One place for what a channel looks like; no modal dialog for a colour |
| Row height as a menu of 1X..8X plus Auto, remembered per channel | Same choices in the header's context menu with a check on the current one; Auto fills the free height | Same function, the current choice is visible |
| Scroll bars with arrow buttons | Slim track and thumb from theme tokens, no arrow buttons; arrow keys, Page Up/Down, Home and End scroll when the bar has focus | The arrows repeat what the wheel, the drag and the page keys do; the bar stays narrow (12 pt) |
| One vertical bar over everything | The vertical bar starts below the ruler and scrolls only the lanes and their headers | The ruler and cursor flags stay visible |
| Wheel scrolls lanes when they overflow | Wheel keeps zooming; Alt + wheel and the bar scroll the lanes | The wheel zooms in every waveform view; a mode that depends on content height surprises |
| Keys known from a help page only | Settings > Keyboard lists every key with Reset; menu items show the accelerator | One command list drives menu, keys and settings |

### Parity
Row numbers are those of `docs/parity-matrix.md` (not edited here).

| PXTOOL function | status | note |
| --- | --- | --- |
| 22 Change channel colour | done | Header colour picker, `Session.setTrace({color})` |
| 23 Row height Auto, 1X, 2X, 4X, 8X, reset one, reset all | done | Header context menu; stored in `Storage` (`waveform.rowHeights`), not in the session file (needs core). Auto is simplified: equal share of the free height, clamped 1X..8X |
| 24 Drag to reorder channels | needs core | `TraceInfo` has no view index |
| 25 Trace header strip | done | `TraceHeaders`: colour, name, V/div on dso and analog lanes, decode row titles |
| 41 Page up/down | done | `view.pageLeft` / `view.pageRight`, one view width through `setScaleOffset` |
| 42 Jump to zero (F7) | done | `view.jumpZero` |
| 43 Horizontal and vertical scroll bars | done | `WaveScrollBar` over `viewState` (horizontal) and a TSX `scrollY` with a renderer prop (vertical) |
| 49 Bare keys S I T D M R O, Left/Right, 0/1 + Up/Down | done | `bindCommandKeys`, `when: "notEditing"`. 0/1 + Up/Down step the V/div of channel 0 / 1 through `setChannelConfig` |
| 51 Add cursor at view centre | done | Ctrl+H on macOS, Mod+H elsewhere |
| 54 Delete cursor with Delete | done | Deletes the active cursor (last added, jumped to, or dragged) |
| 55 Previous / next cursor (F3 / F4) | done | Centres on it at the same zoom |
| 62 Cursor times typed in | not done | Not part of this step |
| 140-142 Session tabs, F5 / F6 | needs core | `session.prev` / `session.next` reserve the keys, disabled |

### Keys
Menu accelerators are the modified keys and F-keys; the rest go through `keymap.bind`. Every key can be changed in Settings > Keyboard.

| Key | Command |
| --- | --- |
| F1 / F2 | Start / Stop capture |
| F3 / F4 | Previous / next cursor |
| F5 / F6 | Previous / next session (disabled, needs core) |
| F7 | Jump to start |
| F8 / F9 / F10 | Zoom in / zoom out / fit (also Left / Right, Mod +, Mod -, Mod 0) |
| S, Mod+R | Start or stop (toggle) |
| I, Mod+Shift+R | Instant capture |
| Ctrl+H (macOS), Mod+H | Add cursor at the view centre |
| Delete, Backspace | Delete the active cursor |
| Ctrl+G (macOS), Ctrl+Alt+G | Measure panel |
| Mod+F | Search panel |
| Mod+G / Mod+Shift+G | Search next / previous |
| Page Up / Page Down | Pan one view width |
| T D M R O | Trigger, Decoders, Measure, Search, Device panels |
| 0 / 1, Up / Down | Pick channel 0 / 1's V/div; step it |
| Alt + wheel | Scroll the lanes (wheel alone zooms; Shift + wheel pans) |
| Arrows, Page Up/Down, Home, End on a focused scroll bar | Scroll that bar |

### Scroll bars (FEAT-003)
- Horizontal: `WaveScrollBar` under the waveform, aligned with it (a spacer as wide as the header column). Content is
  `width * maxScale / scale` pixels, the view `width`, the offset `viewState.offset`; a drag calls
  `Session.setScaleOffset(scale, offset)` with the zoom unchanged. It has no thumb when the whole capture is in view.
- Vertical: right of the waveform, below the ruler. `scrollY` is a signal in `WaveformPanel`, clamped to the lanes' end
  minus the view height (and again whenever the lanes get shorter). The headers translate by `-scrollY` inside a
  clipping view under the ruler space; the renderer gets `scrollY` as a prop.
- Renderer: lanes are built at their unscrolled y (the lane cache key does not change while scrolling), then moved up
  by `scrollY` and cut to the rows below the ruler; labels that would leave that band are dropped.
- The thumb is its own responder (1:1 drag from its position at the grant); the track is a second responder that pages.

### Open points
- Channel reorder (row 24) and persisted heights need core.
- F5 / F6 do nothing until the bridge has several sessions.
- Add Cursor (Ctrl+H on macOS) and Measure (Ctrl+G on macOS, Ctrl+Alt+G elsewhere) differ from PXTOOL because Cmd+H
  hides the app on macOS and Mod+G is Find Next; the orchestrator should confirm.
- Row heights are per channel index, not per device; switching device keeps them.
- The vertical scroll position is a view preference and is not stored.
- The scroll bar's arrow keys and track paging have no headless test (the runner has no focus call and a track press
  is not a press); the thumb drags do.

### Needs core

- F5 / F6 (previous / next session tab): the bridge has one session. `session.prev` and `session.next` are defined
  (disabled) so the keys are kept and can be rebound; they do nothing until the core has several sessions.

- Channel reorder (drag a header to a new row): `TraceInfo` has no view index, so the order cannot be stored or
  drawn differently. Not done (matrix row 24).
- Row heights are a TSX view preference in `Storage` (`waveform.rowHeights`); saving them in the session file needs
  core (a per-channel height in the session).
### Trace headers (FEAT-002)
- `TraceHeaders` is a column left of the renderer, rows from the same `layoutLanes` result (same y and height).
  Rename: double click, Enter, or the context menu's Rename (`Session.setTrace({name})`); Escape or leaving the
  field cancels. Color: `ColorPicker` (`setTrace({color})`). Height: context menu > Height (Auto, 1X, 2X, 4X, 8X),
  Reset Height, Reset All Heights. V/div (read only) on dso and analog lanes from `core.channelConfigs()`.
- Auto: the free viewport height (below the ruler and decode lanes, minus fixed channels) shared equally by the Auto
  channels, clamped to 1X..8X of the lane's base size. Simplified: each Auto channel gets the same share, not a
  multiple of the base.
### Keyboard (FEAT-001)

- Menu accelerators: modified keys and F-keys of commands the menu lists. `bindCommandKeys` binds the rest with
  `keymap.bind`: bare keys with `when: "notEditing"`, the extra keys, and the keys of commands the menu does not
  list (`keymapOnly`).
- Add Cursor is Ctrl+H on macOS (Cmd+H hides the app), Mod+H elsewhere. Measure is Ctrl+G on macOS, Ctrl+Alt+G
  elsewhere (Mod+G is Find Next).
- DSO: `0` / `1` pick (again to let go) channel 0 / 1's V/div dial; Up / Down step it to the next larger / smaller
  `vdivsMv` through `setChannelConfig`. Up / Down do nothing while no dial is picked, so the arrows keep their
  other uses.
- Cursor jumps keep the zoom: they set the left edge with `setScaleOffset` (`showRegion` may widen the region).

## Post-processing and export options (P5, step 12)

The Filter sidebar panel is the eighth (`mod+alt+8`; its View menu item comes from the sidebar list). Not done: a File menu item for the protocol list export (it is a popover in the Protocol panel, not a command yet).

The step had converted `core/pxcore/pv/data/logicsnapshot.{cpp,h}` and `pv/storesession.h` from their CRLF line endings to LF; the merge put the original line endings back so the files differ from DSView only by the code change (27 lines).

### Repeat interval (B3)

### Motion inventory

| Element | Motion |
| --- | --- |
| Interval popover (open, close) | The nsh-shadcn `Popover` defaults (fade and scale in, out). No custom animation. |
| Interval button (appears when Repeat is on) | None. It is present or absent with the mode. |

### Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Modal "Interval(s)" dialog (spin box and slider) shown when Repeat is chosen | A popover on an "Interval" button beside the Capture-mode select. Choosing Repeat opens it; OK sets the interval and the mode. The button stays while Repeat is on so the interval can be edited later. | One modal fewer, and the interval is editable after the mode is chosen. |
| Demo and stream mode: interval fixed at 0.1 s without any UI | Same behaviour. No button. | A fixed value needs no control. |

### Parity

| PXTOOL function | Status | Note |
| --- | --- | --- |
| Repeat interval (parity matrix row 9, §4 B3) | Done on the demo. The non-demo path (popover, OK sets interval and mode, Cancel/Escape leaves the mode) is built but needs hardware to run. | The core rounds to 0.1 s and accepts 0.1 to 10 s, as PXTOOL's spin box. |
| PXTOOL's slider (0 to 10, whole seconds) | Done | Kept in sync with the number field; the slider's 0 maps to the 0.1 s minimum. |
| Demo pattern flips to `protocol` (Single) or `random` (Repeat, Loop) on a mode change | Done (P6 demo parity) | In the bridge's `set_collect_mode`; see "P6 demo parity". |

### Open points

- The interval popover's hardware path cannot run in the headless tests (the demo is fixed).

### Glitch filter and signal invert (Filter panel)

Where it lives: a new sidebar panel, id `postproc`, title "Filter", icon `funnel`. Reason: PXTOOL gives
it its own dock, a per-channel table does not fit the Device panel, and the filter edits the captured
data rather than a device setting.

### Motion inventory

| Element | Motion |
| --- | --- |
| Status line text (Not applied, Applying, Applied, ...) | Text swaps in place, no animation. |
| Applying state | The nsh-shadcn `Spinner` beside the status text while the core runs the filter. |
| Apply, Clear | The `Button` press scale (`motionClass.press`). |
| Threshold and mode controls enabling when removal is switched on | The controls' own state wash (`motionClass.state`). |
| Rows | None. They are plain list rows. |

No raw timings are written; all come from `src/ui/motion.ts` through the `ui` components.

### Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| "How it works" group box | One help line under the header. | A box of text the user reads once does not need to be a titled group. |
| Channel grid with the columns Ch, Polarity, Glitch filter, Invert, Enable, Threshold, Mode | One compact row per channel: the name and index, an Invert switch, a "Remove glitches" switch, then threshold and mode that are disabled until removal is on. | A grid with two header rows and 7 columns does not fit a 320 pt sidebar. |
| Spin box with the suffix " smp" | `NumberInput` with the unit `smp`. | The shared control. |
| Apply and Clear in a button row below the grid | The same two buttons in a footer that stays visible while the rows scroll. | The result and the buttons stay together. |
| Rows only for channels with data | One row for every logic channel the device has, named as in the Device panel. | Same as PXTOOL; the panel lists the channels the filter can address. |

### Parity (docs/parity-matrix.md rows 87 and 88)

| PXTOOL function | Status | Note |
| --- | --- | --- |
| Glitch filter per channel: threshold 1 to 9999 samples, mode Both / High only / Low only (row 87) | Done | `Session.applyGlitchFilter`, `clearGlitchFilter`, `glitchFilter()`. |
| Signal invert (row 88) | Done | Part of the same config: one Apply covers both. |
| Status strings "Not applied", "Applying...", "Applied (n region(s) flipped)", "No glitches found", "No data", "Capture is running", "Filter unavailable for loop captures" | Done | |
| "No channels selected" | Done as a disabled Apply | |
| Nothing selected with a filter applied: Apply undoes it | Done | |
| Apply on a loop capture | Refused, as PXTOOL. | Differs from PXTOOL in one case: a loop-flagged capture that has not wrapped (the demo and loaded files count as stream captures) is filterable, see below. |

### Findings and open points

- `SessionService::set_glitch_filter`, `set_signal_invert` and `clear_signal_invert` return `ConfigNotSupported`;
  the parity matrix lists them as existing. The bridge calls `SigSession` and `data::GlitchFilter` directly, as PXTOOL's dock does.
- The demo device and loaded files are stream captures, so their snapshots are flagged "loop" and the filter
  would never run on them (it never does in PXTOOL). `LogicSnapshot::is_linear()` (not a loop capture, or one that has not wrapped)
  now gates the filter instead of `is_loop()`. Verified on the demo by `tests/glitch.rs` (invert swaps the edge lists, Clear restores them).
- The filter runs synchronously on the core thread. A very large capture blocks the core until it ends. PXTOOL uses a worker thread.
- The filter does not re-run decoders or the search results on its own: the decoders refresh on the data update, a search must be run again.
- Needs hardware: filtering a real buffer-mode capture.

### Export options and cancel

### Motion inventory

| Element | Motion |
| --- | --- |
| Export dialog sections (Range, Channels, Rows, format options) | None of their own: they are part of the dialog and open with it (the nsh-shadcn `Dialog` defaults). The format options section appears or goes with the chosen format, without animation. |
| Range error and channel error lines | The `FieldError` text appears in place, no animation. |
| Progress card Cancel button | The `Button` press scale (`motionClass.press`); the card leaves as before. |
| "Export cancelled" | An nsh-shadcn info toast (its defaults). |

### Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| `StoreProgress`: start and end cursor `ComboBox`es and an Original / Compressed radio, in the progress modal before the write | One Export dialog with sections: Range ("From" and "To" selects listing "Start/End of capture" and each cursor with its time), Channels (a checkbox per logic channel that is on), Rows (a select: "Only where the data changes" / "Every sample", CSV only). | One dialog instead of a dialog then a modal; the choices sit with the format they apply to. |
| A second "format options" modal (`InputOutputOptionsDlg`) for ascii, bits, hex, analog, wav | The format's own options render inside the Export dialog under the format select, a control per kind (Switch, NumberInput, Select, Input) with the module's description. | No second dialog. |
| Channel subset | Added (PXTOOL has none). | Asked for by the task; the core builds a channel subset of the device instance for the output module. |
| The progress modal's Cancel | A Cancel button on the progress card; a cancel shows a neutral "Export cancelled" toast and no error card. | The card is already the write's place in the UI. |
| "Data range error" message box | The same text inline under the range, and Export is off. | No modal for a mistake the dialog can show. |

### Parity (docs/parity-matrix.md rows 95 and 97)

| PXTOOL function | Status | Note |
| --- | --- | --- |
| Export range between cursors (row 95) | Done | `ExportOptions.startSample` / `endSample`. The core now cuts at the sample (it used to send whole blocks). |
| Original / compressed rows (row 95) | Done for CSV | A per-export flag on `StoreSession`, not PXTOOL's persisted global. Only CSV reads it, so the control shows only for CSV. |
| Per-format options (row 95) | Done | `ExportFormat.options`; only the formats PXTOOL asks options for (ascii, bits, hex, analog, wav). The core's own options (csv `type`, srzip `filename`) are refused. |
| Channel subset (row 95) | Done | Logic only; not in PXTOOL. |
| Cancel a save or export (row 97) | Done | `Session.cancelTransfer`; the call rejects with code `cancelled` and the partial file is removed (also when Cancel lands while the core finishes the write). |
| Remember the last choices | Done | Original and each format's option values are kept in Storage (`pxstudio.files.export-choices.v1`). The range and channels are per capture and not kept. |

### Needs hardware

- DSO and analog exports: the range, channels and rows controls are hidden (logic only); the format options still apply. Not run on hardware.

### Open points

- A cancel that arrives after the core has fully finished (its 300 ms tail ended) cannot be taken back; the export then reports success.

### Shared with the decoder feature

- `Files.writeExternal(request)`: another feature's file (the protocol list) goes through the system save dialog in its own remembered folder (`dirs.protocol`) and the same progress card, with Cancel. `Files.capturedAt()` gives the capture's time for default names.

### Protocol list export

### Motion inventory

| Element | Motion |
| --- | --- |
| Export popover (open, close) | The nsh-shadcn `Popover` defaults (fade and scale). No custom animation. |
| Export button disabled and enabled | The button's own state wash. |
| Progress | The files feature's progress card (unchanged), with its Cancel. |

### Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| `ProtocolExp` modal: a checkbox per row and a format combo, then the save dialog, then a progress modal | An "Export" button in the Protocol panel header opens a popover with the row checklist (with counts) and a format select; "Export…" opens the system save dialog; the write shows on the files feature's progress card with Cancel. | No modal, the export sits where the list is, and every write shares one progress card. |
| Rows pre-checked: the first | The row the panel shows, or every row with annotations when it shows all rows. | The list the user looks at is what they mean to export. |
| "No data to export" message box | The button is disabled, its accessible name says why ("No data to export", "The decoder is still decoding"). | No modal for a state the button can show. |
| Default name `decoder--yyMMdd-hhmmss` (PXTOOL's double dash) | `decoder-yyMMdd-hhmmss` | PXTOOL's double dash is a slip. |

### Parity (docs/parity-matrix.md row 77)

| PXTOOL function | Status | Note |
| --- | --- | --- |
| Protocol list export to CSV or TXT (row 77) | Done | `Session.exportProtocol`, written in Rust (`ext/pxstudio-core/src/protocol_export.rs`), the same header `Id,Time[ns],<rows>`, merge by start sample and time with 2 decimals as PXTOOL's `save_proc`. |
| CSV escaping | Changed on purpose | PXTOOL writes cells unquoted, so a comma in an annotation breaks the columns; cells with a comma, quote or line break are now quoted. |
| Cancel | Done | `Session.cancelTransfer`; the `.part` file is removed. |
| Remembered folder | Done | Its own key (`protocol`) in the files feature's remembered folders. |

### Open points

- Headless tests cannot read the disk (no `fs` grant): the UI test checks the save dialog's title, name and filter and the "Exported" toast; the file's content is checked by `ext/pxstudio-core/tests/protocol_export.rs`.
- The disabled Export button (no annotations, still decoding) has no headless test of its own.

## UI gaps and i18n (P5, step 13)

Every user-visible text of the shell, `src/ui` and the features (except waveform, DSO and math, routed after the math step merges) comes from `t()` (`src/i18n`); English and 简体中文 resources; Settings > General > Language (System, English, 简体中文). Open requests: the core sends message ids and parameters (today its texts are final English), and a zh-TW pass by a native writer (`src/i18n/glossary/zh-TW.json` is the seed).

### i18n

### How it works
- `src/i18n/index.ts` is the one place text comes from: `t(key, params?)` wraps `nsh/i18n`'s `t`, with the keys of `en.ts` as its type (a key that is not there does not compile). `addTranslations({ en, "zh-CN": zhCN })` registers the resources when the module loads, so `t` also works at the top level of a module.
- `en.ts` is the source (`as const`); `zh-CN.ts` is `Record<keyof typeof en, string>`, so `nsh check` fails when a text has no Chinese. Keys are `area.what` (`settings.title`, `trigger.conditionOf`) and `%{name}` is filled from the params. No key may be another key followed by a dot (nsh nests the dictionary by dots): `files.save` and `files.task.save.running` are fine, `files.save` and `files.save.running` are not.
- Resources are TypeScript modules, not `locales/` files. The two are equivalent for `t`; `locales/` would also type the keys from `.nsh/types/nsh/translations.d.ts` and warn on missing keys, but the app needs the key type in its own modules (`keyOf`, `TextKey`) and the design doc (6.5) names `addTranslations`.
- A text that is shown must be read where it is shown. A module-level `const items = [{ title: t(...) }]` is read once; use a function (`items()`), a getter (`Command.label`, `PanelSpec.title`) or an expression in the JSX.
- Dynamic keys (`panel.${id}`, `command.${id}`, `appearance.${id}`, `collect.${mode}`, `files.task.${kind}.${phase}`) go through `keyOf`; their keys are all in `en.ts`.
### The language
- `language.ts`: `system | en | zh-CN`, saved in `Storage` as `pxstudio.language.v1` (absent means system). `loadLanguage()` runs in the shell's `prefs` resource before the first frame; `setLanguage()` applies (`setLocale`) and saves. `system` calls `setLocale(null)`: nsh shows the first of the user's preferred languages the app has text for, else English.
- Settings > General > Language lists System, English and 简体中文 (each language in its own name). The choice applies at once, as the appearance does.
### Tests
- The default is `system`. The headless runner's user language is English, so every existing test that matches English text keeps passing without pinning anything.
- A test of another language sets it through the saved choice (`storage: { "pxstudio.language.v1": "zh-CN" }` in `open`) or through Settings (`id:language:zh-CN`). The Settings fixture calls `loadLanguage()` at start, so each window starts from its own storage and a language chosen by one test does not leak into the next.
### Routed
`src/shell/**` (menu, commands, panel titles, toolbar, status bar, title bar), `src/ui/**` (the app-owned labels: More, Resize, Hex color, Color, No rows; the Gallery is a development page and is not routed), `src/store/core.ts` (the no-channels toast) and the features measure, files, decoder (panel, editor, protocol list, export), search, settings, trigger (logic and DSO forms), capture (controls, device panel, repeat interval), postproc, log, mcp and about. Accessibility labels are routed with their visible text. Native dialog titles and filters (open and save) are routed.
### Not routed (by design)
- Text from the core and the decoders: message texts (`core.messages()`, toasts of failures, `messageOf(e)`), device option names and choices, decoder names, channel and option descriptions, annotation rows and texts, export format names and options. The core writes them in English. PXTOOL translates decoder strings with `lang/*/dec/*.json`; that needs the core to send ids (request below).
- Units and numbers (`MHz`, `µs`, `1,024`): `formatRate`, `formatTime`, `formatCount` write the same everywhere. The Intl-based formatting of numbers by region is a later pass.
- Search notes (`No later match.`) and the log's entries are kept as the string they had when they were made; they do not change with the language afterwards.
- The GPL text in About stays English (the license text of record); the paragraphs around it are translated.
- Test fixtures' own debug lines (`Appearance: dark`, `Fit keys: F10`).
### To route after the merge (outside this branch's files)
- `src/features/waveform/**`: the waveform panel, trace headers and their context menu, lane labels (`src/waveform/lanes.ts`, `Session` status text).
- `src/features/dso/**`: the Scope panel (channel config, measurements table `MeasureTable.tsx`, math), `formatTimebase` in `dso/format.ts` (units only), `measureSpecs[k].title`.
- `src/features/math/**` and whatever the parallel workflow adds.
- Each routed string needs its key in `en.ts` and `zh-CN.ts`; run `node scripts/i18n-glossary.mjs --check` to see which keys have a PXTOOL id.
### zh-TW
Not offered. The converter (`scripts/i18n-glossary.mjs`) turns PXTOOL's `lang/tw` into `src/i18n/glossary/zh-TW.json` (843 ids incl. decoders), but only 67 of the app's 452 keys map to a PXTOOL id (the app's dialogs are redesigned), so a zh-TW resource built from it would be mostly English. Writing zh-TW from zh-CN by character conversion is not accepted for UI text (the terms differ: 文件/檔案, 软件/軟體, 信息/資訊). Open: a zh-TW pass by a native writer, with the glossary as the seed; add `"zh-TW": zhTW` in `index.ts` and a `Language` value.
### Glossary
`node scripts/i18n-glossary.mjs [DSView/lang] [--check]` (Node 22.6+; chosen over Python because the repo's tooling is TypeScript/JS and AGENTS.md keeps Python out) writes `src/i18n/glossary/{en,zh-CN,zh-TW}.json` (PXTOOL id to text, Qt `&` mnemonics removed), and `pxtool-ids.json` (app key to PXTOOL id where the English text is the same). `--check` lists each mapped key with the app's Chinese and PXTOOL's. A difference is a decision, not an error: PXTOOL's "Capture" (IDS_TOOLBAR_FILE_CAPTURE) is a screenshot, and its themes are 清新/暗黑, where the app says 采集 and 浅色/深色. `languages/*.ts` (Qt) are not converted: their strings are Qt widget texts of the old UI.

### Cursor times typed in

### Motion inventory: cursor time field

| Element | Motion |
| --- | --- |
| Cursor time field | None of its own: the Input's focus ring. A time that does not parse turns the border to the destructive colour at once. |
| Cursor moving after Enter | The cursor line in the waveform jumps to the new sample; no transition. |

### Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Cursor time is a label; a cursor moves only by dragging | The time in each Measure row is a field: type a time and press Enter | A cursor can be placed exactly. |

### Parity

| Row | Status |
| --- | --- |
| 62 Cursor times typed in | done: `CursorTime` in `MeasurePanel.tsx`, `Session.moveCursor`, `parseTime` in `format.ts` |

### Behaviour

- Accepts `40 µs`, `40us`, `1.5 ms`, `2e-5 s`. A bare number takes the unit the field showed. Without a sample rate the field takes a whole number of samples.
- The time rounds to the nearest sample and is limited to the last sample of the capture.
- Text that is not a time changes nothing. Leaving the field puts the cursor's time back.

### Open points

- The Distance rows (Δ) are still read-only.

### File > Export Protocol List…

### Motion inventory: Export Protocol List… from the File menu

| Element | Motion |
| --- | --- |
| Lists dock | If it is closed it opens as it does for the Lists command; no motion of its own. |
| Export popover | The existing Popover enter and exit; it opens as the dock shows. |

### Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Protocol list export is a button of the protocol dock only | The same export is also File > Export Protocol List…, which shows the Protocol panel and opens the export popover; the panel's Export button stays | Every export is found under File, next to Export Data. |

### Parity

| Row | Status |
| --- | --- |
| Post-processing and export options: File menu item for the protocol list export | done: command `file.exportProtocol`, `exportRequest.ts` |

### Behaviour

- The command is off when no decoder is listed, the listed decoder is still decoding, has no annotations, or a file is being written. These are the conditions that disable the panel's button.
- It acts on the decoder the Protocol panel lists, with the rows the popover starts with.
- It has no default shortcut. Settings > Keyboard lists it, so the user can bind one.

### Open points

- None.

### Zoom labels in oscilloscope mode

### Motion inventory: zoom hints in oscilloscope mode

| Element | Motion |
| --- | --- |
| Zoom menu items and toolbar hints | None. The text changes with the mode; the hint uses the existing tooltip enter and exit. |

### Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Zoom buttons act on a "time base" knob in oscilloscope mode, with the same names as in logic mode | In oscilloscope mode the View menu items and the toolbar hints read `Zoom In: shorter time per division`, `Zoom Out: longer time per division` and `Zoom to Fit: fits 10 divisions at the current time per division` | The command does something else there (parity B1), so its name says so. |

### Behaviour

- `Command.hint` is set by the command from the work mode. `describe(command)` joins it to the label for the menu; the toolbar passes it as the tooltip text.
- The toolbar button's accessible name and the Settings > Keyboard name stay `Zoom In`, `Zoom Out`, `Zoom to Fit` in both modes, so a shortcut keeps one name.
- Zoom to Fit does not change the time per division: it shows the ten divisions at the current one (`ext/pxstudio-core/tests/dso.rs`). Its hint says that, not that it changes the time per division.

### Open points

- The task text asked for Fit to say it changes the time per division. The core's fit keeps it, so the hint states what fit does.
### i18n
- Command labels are the texts `command.<id>` (a getter on `Command.label`, set after the definitions in `createCommands`), panel titles are `panel.<id>` (a getter on `PanelSpec.title`), so the menu, the toolbar, the activity bar and the dock tabs follow the language when it changes. The application menu is rebuilt by its effect because `t` is read in it. Details: `src/i18n/NOTES.md`.

### Settings > Language

### Redesign
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Language is a menu (Help > Language) that applies on restart | A Language row in Settings > General: System, English, 简体中文; it applies at once and is saved | Same as the appearance row: a setting changes what you see when you change it. System follows the operating system. |
### Parity
| Row | Status |
| --- | --- |
| 137 Language | partial: English and 简体中文 and System. 繁體中文 is not offered (see `src/i18n/NOTES.md`). |
| 144 Window menu: Themes, Language | partial: Appearance in View and the Settings rows. |
### Motion inventory: Language row
| Element | Motion |
| --- | --- |
| Language toggle group | The toggle group's own press state. The text of the whole window changes at once, with no transition. |
### Open points
- Keyboard-tab command names follow the language; the shortcut text typed is always the keymap's (`mod+shift+k`).

### About

The dialog's text is routed through `t()` (`about.*`); the GPL text stays English and the notice paragraphs are translated. No behaviour change. See `src/i18n/NOTES.md`.

## FFT, Math and Lissajous (P5, step 14)

The Function sidebar panel (the ninth, `mod+alt+9`). Its texts, and those of the waveform and Scope panels, are still English literals: routing them through `t()` is part of the next UI step.

Written before the UI code. DESIGN.md and docs/parity-matrix.md are not edited by this
work; the lines they need are under "Requests".

### Motion inventory

| Surface | Motion | Decision |
| --- | --- | --- |
| Spectrum view | none | The data changes at the capture rate. The renderer draws every frame from the core's data, so nothing is animated. |
| XY view | none | Same reason as the spectrum. |
| Math lane and its data | none | Same reason. The lane's header appears with the lane, without a transition. |
| Spectrum view appearing or disappearing | none | A fade or slide would resize the render surface every frame (the time view above it changes height). It appears and disappears at once. |
| XY view replacing the time view | none | The same swap without a transition: the surface changes size and content together. |
| Cards of the Function panel | the components' own motion | Switch, Select, Slider and Button use the nsh-shadcn motion. The cards add none. |
| Enable switch and disabled controls | the components' own motion | Controls turn disabled at once when their function is off or unavailable. |

### Redesigns

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Modal Math, FFT and Lissajous dialogs with OK and Cancel | Three cards in one Function sidebar panel; every control applies at once | A modal hides the waveform it changes. Live controls show the effect while the user chooses, and the core validates each change. |
| FFT window picture hint | A text list of the five windows | The picture explained little and needed a custom drawing. The names are the same as in PXTOOL. |
| Entry in the trigger bar's Display menu | Sidebar panel with an activity bar icon | One place for the three functions instead of a menu entry that opens a dialog for each. |
| Math sources and operation in a dialog | Select controls that list only the enabled oscilloscope channels, from the bridge | The user cannot pick a channel that is off. The lists come from the core, not from constants in the UI. |
| FFT enable that turns the other channels' FFT off silently | One source Select; moving it moves the FFT | The state is visible and there is one control for it. |
| Lissajous percent slider with a text label | Slider with a number readout between `percentMin` and 100 | The bridge states the minimum. |

### Where state lives

Decision 2 of the plan: Math, FFT and XY settings live in the pxcore model and are read through
`Session.functions()`. The FFT zoom (`scale` and `offset`) is an attribute of the spectrum trace
and is read in the same accessor; the renderer reads the data and the zoom itself every frame.
The UI keeps no copy of them. This deviates from "viewport in Rust" only in that the zoom is
the trace's, not the session viewport's. The one UI-owned value is whether the Function panel is
open, which is the shell's.

### Parity

| PXTOOL function | Status | Note |
| --- | --- | --- |
| FFT: enable, length, interval, source, window, DC ignored, Y mode, dBV range (matrix row 119) | done | All eight settings in the FFT card. The spectrum view sits under the time view at 40% of its height (at least 160 points). Zoom: wheel, Shift + wheel pan, drag pan, double click or the Reset zoom button fits. |
| Math channel: add, subtract, multiply, divide, two sources (row 120) | done | Math card. The lane follows the traces and is as tall as an analog lane. |
| Lissajous: X, Y, percent (row 121) | done | Lissajous card. The XY view replaces the time view, as in PXTOOL. |
| FFT viewport measure cursors (the frequency and amplitude cursors of the spectrum viewport) | not done | The spectrum view draws a delta-frequency label and a hover readout; there are no cursors on it. |
| Math V/div dial and zero drag in the lane | partial | The V/div is a Select in the Math card. `setMath` accepts `zero`, but dragging the zero line in the lane is not wired. |
| FFT hover readout | done | The spectrum view draws it from the pointer position; `Waveform` passes the pointer's x for every view. |
| Math, FFT and XY in logic mode | not applicable | They need oscilloscope mode. The panel shows an empty state otherwise. |

### Open points

- Hardware only: no DSO hardware was available. All tests run on the demo oscilloscope.
- FFT measurements (peak frequency, THD) are not in the bridge.
- The math lane's envelope at wide zoom is the renderer's analog envelope; its accuracy at the
  widest zooms was not checked against PXTOOL.
- The spectrum's split size is fixed at 40% and cannot be dragged.
- Dragging the math zero line and a V/div dial on the lane are not built (see Parity).
- While Lissajous is on, the time view's trace headers, scroll bars and cursors are hidden.

## UI polish (P5, step 15)

All texts of the waveform, Scope and Function panels now come from `t()`. `nsh.json` has `"singleInstance": true`, so a second launch on Windows and Linux hands its file to the running app (row 139).

Done at the sessions merge: mount `<QuitGuard core={core} />` in `Shell.tsx` next to `FilesHost` (and drop the wrapper in `panels.tsx`); the title bar's device switch goes through `guardOf(core).requestDeviceSwitch(id)` (row 19); the DSO measurement picker goes in the status bar (row 114); the search hit becomes a module-level `searchHit()` signal so the waveform's marker clears at once.

Stopped: row 58 (floating measurement tooltip) needs `Session.hitTest` to return the lane's value; row 46 (Y cursors) needs core.

### Help menu, save prompts, command-line open, zoom to selection

### Motion inventory (P5 shell gaps)

| Screen | Motion | Source |
| --- | --- | --- |
| Help menu | The menu's own open and close; no custom motion | nsh menu |
| "Save captured data?" on quit and on device switch | Enter and exit of the alert dialog: the `AlertDialog` fade and scale from `src/ui`, no custom curve | `src/ui` AlertDialog |
| Command-line open | None (it reuses the Open flow and its dialogs) | |

### Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Help menu: Manual, Report Issue, Update, Log Options, About, each its own action | One Help menu with Manual, Report a Bug, Check for Updates, Log, About | Same destinations; Log shows the Log tab of the bottom dock instead of opening a log file |

### Parity rows

(Numbers are rows of `docs/parity-matrix.md`.)

| Row | PXTOOL | State |
| --- | --- | --- |
| 136 | Help > Manual | Built: `app.manual` opens the vendor download page, where the user guide is |
| 145 | Help > Report issue, Update, Log options | Built: `app.bugReport`, `app.update`, `app.logOptions` |
| 101 | Save captured data? on quit | Built: `QuitGuard` (src/features/capture) answers `Application.on("quitRequest")`; Save opens the Save dialog and quits after the write, Don't Save quits, Cancel calls the quit off. Also asked for system quit requests (logout, shutdown) on macOS and Windows |
| 19 | Save captured data? on device switch | Partly built: `guardOf(core).requestDeviceSwitch(id)` asks and then opens the device. The only call site, the title bar's device menu (`TitleBar.tsx:46`, `core.openDevice`), is outside the boundaries and still switches without asking. See requests |
| 139 | Open a file named on the command line | Built: `listenForLaunch` (src/shell/launch.ts) opens the first non-option argument of `Application.launch()` and of each `secondInstance`, relative to its `cwd`, through `filesOf(core).requestOpen` (so the "Save captured data?" question and the `.dsl` check apply) |
| 91 | Drop a file on the window | Not built: NSH 0.10 has no window drop event (`drop` appears only in `test.d.ts`) |
| 100 | Screenshot | Not built: NSH 0.10 has no window capture API (no `capture` or `screenshot` in `desktop.d.ts` or `index.d.ts`); the test harness's `screenshot` is headless only |

### Open points

- PXTOOL opens a local `ug.pdf` for the manual. PXStudio ships none, so Manual opens the vendor download page (`help.manualUrl`; the .cn page in zh-CN). Replace the address when a manual is published.
- PXTOOL's Log Options opens the log file; PXStudio shows the Log panel.
- The quit question has no host in the shell yet: `<QuitGuard core>` is mounted inside the waveform panel's render in `panels.tsx` so it has the core. It is a dialog (portal), so it does not take layout.
- Row 139 is tested for the argument rule and the wiring with a stand-in `Application`; the headless harness cannot send a `secondInstance` event. A later launch only reaches the app on Windows and Linux with `"singleInstance": true` in `nsh.json`, which is not set.

### Search hit marker and analog value axis

### i18n parity

Every user-visible text here goes through `t()` with `en.ts` and `zh-CN.ts` keys: trace header labels and menu, lane labels (Math), the default waveform label, height choices (Auto). English text equals the former literals. `src/i18n/Panels.test.tsx` pins zh-CN and checks the header menu, waveform menu, Scope and Function labels.

#### Open points

- Units stay as written (V, mV, µs, Hz, dB, %); only the `/div` suffix is routed (`wave.perDiv`).
- Math operation symbols (+ − × ÷) are language independent.

### Motion inventory (FEAT-003)

| Element | Motion |
| --- | --- |
| Search hit marker (line and ruler triangle) | None. It appears and moves like a cursor line: a frame draws it where the hit is. |
| Value axis labels and ticks, Out of range label | None. Drawn by the renderer in the lane; they follow the lane's V/div and offset on the next frame. |
| Measurement tooltip (row 58) | Not built (see Open points). |

### Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Search cursor line and hit marker (rows 48, 84) | One marker for the search hit: a line in a tint of the cursor color and a small triangle in the ruler. It is not a numbered cursor, so it does not take a cursor slot, and its state is the Search panel's hit. | PXTOOL draws the search position as a second kind of cursor. A tinted line with a ruler triangle reads as a hit and cannot be confused with the user's cursors. |

### Parity

| Row | What | Status |
| --- | --- | --- |
| 48 | Search cursor line and hit marker | Done: `marker` prop (a sample) drawn by `scene.rs`; `WaveformPanel` passes the Search hit. Pixel test `search_marker_line_lands_on_its_column_and_is_absent_when_null`; headless test `src/features/waveform/Marker.test.tsx`. |
| 84 | Search cursor marker in the waveform | Done with row 48. The waveform's accessibility value says `Search hit at sample N` (`wave.searchHit`). |
| 124 | Value axis, "Out of range" label | Done: a lane's `axis` (`{ min, max }` volts at its bottom and top, from `channelAxis` of the channel's V/div and offset) gives tick labels (`0 V`, `500 mV`) at the lane's left edge; the `outOfRange` prop (`wave.outOfRange`, en and zh-CN) is drawn at the lane's top right, in the trigger color, when a column reaches either end of the channel's range. Pixel test `analog_lane_value_axis_and_out_of_range_label`, unit tests in `axis.rs`, `src/waveform/Axis.test.tsx`. |
| 58 | Floating measurement tooltip toggle | Not built: see Open points. |

### Open points

- Row 124: the axis range assumes ten vertical divisions and the zero line at `(offset - offsetMin) / (offsetMax - offsetMin)` of the lane, from `ChannelConfig`. It is not checked against a real scope's data (only the demo device was available). The core's columns are fractions of the channel range, not volts, so a wrong assumption shifts the labels, not the trace. "Out of range" shows when any column reaches the first or last value of the range (a saturated sample), which also happens for a signal that only touches the end.
- Row 58: the hover answer (`Session.hitTest`) carries the sample and the cursor under the pointer, not the value of the lane under it. A tooltip with the lane's value needs it from the core (below), so no toggle, command or menu entry was added.

### Waveform panel

### i18n parity

Every user-visible text here goes through `t()` with `en.ts` and `zh-CN.ts` keys: the waveform context menu, scroll bar labels, Spectrum and XY plot labels. English text equals the former literals. `src/i18n/Panels.test.tsx` pins zh-CN and checks the header menu, waveform menu, Scope and Function labels.

#### Open points

- Units stay as written (V, mV, µs, Hz, dB, %); only the `/div` suffix is routed (`wave.perDiv`).
- Math operation symbols (+ − × ÷) are language independent.
### Parity (P5 FEAT-004)
| Matrix row | Status | Notes |
| --- | --- | --- |
| 47 zoom to selected region | Done | View > Zoom to Selection (`view.zoomRegion`) and the waveform context menu item call `zoomRegion` (`features/measure/cursors.ts`): `Session.showRegion` between the active cursor and the next one (the one before it when the active is the last; the first pair when none is active). Disabled with fewer than two cursors. Tested through the menu in `Shell.test.tsx`; the context menu is a native popup the harness cannot open, so its item shares the same function and `disabled` rule untested. |
| 46 context menu cursor variants | Partial (stopped) | The menu already has Add Cursor Here (an X cursor) beside Remove Cursor, Clear Measure Point, Zoom to Selection and Zoom to Fit. Add Y cursor is not built: the session has no Y cursor API. |
#### Requests
- `ext/pxstudio-core`: a Y (voltage) cursor API on `Session` (add, move, remove, listed in `ViewState`) and the renderer's drawing of it. Then the waveform context menu gets "Add Y Cursor Here" (row 46).

### Log search

### Motion inventory

The search row gains a checkbox, two icon buttons and a text. They use the ui layer's press feedback; the selected row's fill is the DataTable's own. No new motion.

### Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Log search dialog with Find Next / Previous | The filter field of the panel gets Exact, Previous, Next and an "n of m" position | One place; the filter and the stepping share one query |

### Parity

| Matrix row | Status | Notes |
| --- | --- | --- |
| 86 log keyword search, previous/next, exact | Done | The matches are the rows `log.shown()` keeps. Exact is case-sensitive and whole word. Enter in the field goes to the next match; the Previous button goes back. F3/F4 stay the cursor keys (shell), so the match keys are not F3. |

### Cursor distance in samples

### Motion inventory

The cursor distance gains a second text beside the time (panel and status readout). Numbers are never animated; no new motion.

### Parity

| Matrix row | Status | Notes |
| --- | --- | --- |
| 56 cursor distance in samples | Done | `Δ time (n samples)`: the time stays one text, the count is a muted text after it (`deltaSamplesText`). Without a sample rate the time already is the count, so nothing is added. |

### Serial trigger hex input

### Motion inventory

One more text field under the serial Data value field. It has no motion of its own; the error text is the Field's.

### Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Hex field, read-only until its "Input hex" checkbox is ticked | An always editable "Data hex" field under Data value | The checkbox only guarded the field; the pattern field above keeps the other symbols (X, R, F, C) |

### Parity

| Matrix row | Status | Notes |
| --- | --- | --- |
| 30 serial trigger data as hex | Done | `parseHex` / `showHex` in `pattern.ts`: channel 0 is the highest bit (PXTOOL's 16 channels are four digits), shorter hex is padded with zeros, a value too big for the channels is refused. The field shows the hex only while the pattern has just 0 and 1. It sends the same `serial.data` pattern the Data value field does. |

### DSO measurement picker

### i18n parity

Every user-visible text here goes through `t()` with `en.ts` and `zh-CN.ts` keys: channel cards, measurement table, scope empty state, coupling and measurement titles (getters in format.ts, read on use). English text equals the former literals. `src/i18n/Panels.test.tsx` pins zh-CN and checks the header menu, waveform menu, Scope and Function labels.

#### Open points

- Units stay as written (V, mV, µs, Hz, dB, %); only the `/div` suffix is routed (`wave.perDiv`).
- Math operation symbols (+ − × ÷) are language independent.
### Measure picker (P5 FEAT-004, row 114)
#### Motion inventory
`MeasurePicker` is a menu trigger and a line of numbers. The menu's open and close are the ui layer's; the numbers are not animated.
#### Parity
| Matrix row | Status | Notes |
| --- | --- | --- |
| 114 measure item picker shown in the status area | Partial | `MeasurePicker.tsx` (ticked kinds kept in `pxstudio.dsoMeasure.v1`, `picker.ts`) with tests in `Picker.test.tsx`. It is not placed in the status bar yet (request below). |
#### Requests
- `src/shell/StatusBar.tsx` (not editable here): render `<MeasurePicker core={core} />` from `src/features/dso/MeasurePicker` in the status bar while the work mode is oscilloscope (`core.dsoMeasurements().length > 0`), then set row 114 to done in `docs/parity-matrix.md`.

### Function panel texts

### i18n parity

Every user-visible text here goes through `t()` with `en.ts` and `zh-CN.ts` keys: Math, FFT and Lissajous cards, operation, window and Y-mode titles (getters in format.ts), empty state. English text equals the former literals. `src/i18n/Panels.test.tsx` pins zh-CN and checks the header menu, waveform menu, Scope and Function labels.

#### Open points

- Units stay as written (V, mV, µs, Hz, dB, %); only the `/div` suffix is routed (`wave.perDiv`).
- Math operation symbols (+ − × ÷) are language independent.

## Sessions, session configuration and decoder enhancements (P5, step 16)

Wired at merge: File > New Session (`mod+t`), Close Session (`mod+w`), Session Configuration > Load / Save / Restore Default; View > Previous / Next Session (F5 / F6). The UI-polish items pending this merge are in place: `QuitGuard` in the shell root, the title bar's device switch asks to save first, the DSO measurement picker in the status bar (oscilloscope mode), and the waveform's search marker follows a module-level `searchHit()` (it clears at once on Clear or a new pattern). libsigrok's `session_driver.c` `dev_destroy` now returns `SR_OK`.

### Several sessions

Several sessions, one per tab, as PXTOOL's session tab bar (parity rows 140, 141,
142, 103). The C++ bridge owns the sessions; Rust's `Session` is the facade of
the active one, so every `core.session()` user and every `Session` accessor
follows the shown tab without changes.

### Motion inventory

| Element | Trigger | Motion | Token | Reduced motion |
| --- | --- | --- | --- | --- |
| A new tab | '+', a file opened, `App.createSession` | fades in (`createMotion({ enter: "fadeIn" })`) | `fast` (180 ms) | appears at once (NSH lands motions at their end) |
| The selected tab's fill | a press, F5/F6, a close that hands over | slides to the newly selected tab (the `Tabs` indicator, moved natively) | NSH's indicator spring | moves at once |
| A closed tab | close button, middle click, Mod+W | leaves at once; the indicator slides to the neighbour | none | same |
| Hover on a tab | pointer | text color wash | `instant` (`motionClass.wash`) | none |
| Close and '+' buttons | press | the icon button's press scale | `fast`, settle (`pressClass.icon`) | no scale |
| The running dot | a capture runs in the tab | breathes (`animate-pulse`) | Tailwind pulse | still (`motion-reduce:animate-none`) |
| Switching session | any of the above | no transition of the panels: the accessors refresh in one batch and the waveform repaints | none | same |

### Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| A tab bar under the toolbar, grouped by device, with "Session N" names | The sessions are document tabs in the title bar, named after their device or file (the file's name for a file) | The title bar already held the one device tab; a tab per session in the same place keeps one strip, and a name says what the tab holds, "Session 2" does not |
| Device groups: one device, several sessions of it | One flat list; a device menu (the chevron) in the shown tab switches that tab's device | The group level only mattered for hardware sharing; the bridge keeps one device per tab and the demo in as many tabs as wanted |
| "+" opens another session of the current device | "+" opens a session on the demo device | A second tab can never hold the hardware the first one has open (see Decisions); the demo is always there, the device menu switches it |
| Open replaces the current session's device, after "Save captured data?" | Open always adds a tab; the question moves to closing a tab that holds an unsaved hardware capture | Opening no longer destroys anything, so nothing needs asking; closing does |
| Close via the tab's x only | x on every tab when there are two or more, middle click (browser convention), Mod+W (requested) | The last tab has no close button instead of a refused click |

### Parity

| Row | What | State here |
| --- | --- | --- |
| 140 | Session tab bar with "+" and per-tab close | done (title-bar document tabs) |
| 141 | Previous / next tab (F5 / F6), close session (Ctrl+W) | functions done (`core.prevSession`, `core.nextSession`, `files.requestCloseSession(core.activeSessionId())`); the commands are requests below |
| 142, 103 | Open file in its own tab | done (`App.openFileInNewTab`, used by Open, recent files and the system's open event) |

### Decisions

- **One live device at a time.** libsigrok has one active device. The bridge keeps
  every session's `pv::SigSession` (data, decoders, view, channel names, trigger copy);
  activating one stops the outgoing capture (as PXTOOL's `switch_to_device`), saves its
  channel/option state (`save_channel_enabled_states`), makes the target current
  (`set_as_current`), reopens its device with `ds_active_device` when another tab held
  libsigrok's device, restores its channel/option state and re-points the signals'
  probes (`refresh_signal_probes`, as PXTOOL's `rebind_device`), then swaps the bridge's
  trigger copy (`g_logic`, `g_dso`, `g_trigger_from_file`) and re-applies the logic
  trigger to libsigrok's global for a live logic device.
- **Background sessions stream nothing.** A callback of a session that is not the
  active one pushes no event (and no view work runs against the active session); a core
  message of a background session pushes `SessionsChanged`, so the tabs' `running` and
  `haveData` refresh. In practice a background session never captures: its capture is
  stopped when it leaves.
- **Hardware is held by one tab.** `open_device` refuses a non-demo device that another
  tab has open (`DeviceError`, "the device is open in another tab"). '+' always starts on
  the demo device. Not testable without hardware; recorded here.
- **Two live demo sessions and file sessions coexist** (cargo test `tests/sessions.rs`:
  demo + file + demo, capture in one, switch, close). The narrow fallback (file sessions
  only) was not needed.
- **A closed file tab leaves its file device in libsigrok's device list**, as `open_file`
  always did. `ds_remove_device` is not called: libsigrok's session driver `dev_destroy`
  (`core/libsigrok/session_driver.c:1032`) has no `return`, so the removal can fail after
  freeing the device and leave a freed entry in the list (a headless test crashed in
  `ds_get_device_list`). Fixing it is a one-line core change, left as an open point.
- **Unsaved data per tab.** `files.unsaved` follows the shown tab (the controller keeps
  each tab's flag). Closing a tab with an unsaved hardware capture asks "Save captured
  data?" (shown first, as PXTOOL switches to the tab before saving); Save… writes the
  file and then closes the tab, Cancel or a cancelled Save keeps it.

### `core.session()` users

No user needed a change: they read through the accessors, which `SessionsChanged`
refreshes (`Dirty::all()`), or call the facade, which reaches the active session.
`src/features/files/files.ts` changed beyond the facade only for the per-tab unsaved
flag and for opening in a new tab.

### Open points

- `core/libsigrok/session_driver.c` `dev_destroy` should `return SR_OK;` (then file
  devices can leave the list with their tab).
- `files.unsavedDescription` now speaks of closing a session; the Open path no longer
  asks.
- The arrow keys inside the tab list are NSH's `Tabs` behaviour; the headless test could
  not give the tab list the keyboard focus (`Tab` reached no tab in the title bar), so
  keyboard movement is not covered by a test.
- Per-session `received_bytes` is not kept: it restarts from the active session's next
  capture.

### Session configuration (.dsc)

Load, Store and Default for the active session (parity row 99, PXTOOL
`gen_config_json`, `load_config_from_json`, `FileBar` Load / Store / Default).
The core does the work (`Session.storeConfig`, `loadConfig`, `defaultConfig`);
`files.ts` owns the dialogs and the toasts.

### Motion inventory
| Element | Trigger | Motion | Token | Reduced motion |
| --- | --- | --- | --- | --- |
| "Reset to defaults?" alert | `files.defaultConfig()` | the AlertDialog's own enter and exit (fade and scale of the overlay and content) | the library's dialog motion | appears at once |
| Result toast (stored, loaded, defaults, errors) | the action ends | the Toaster's slide-in and fade | the library's toast motion | appears at once |
Load and Store use the system dialogs, so they add no panel of their own.

### Redesign
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Load, Store, Default in the File button's "Session" submenu, no result shown | The same three actions as commands (requests below); a toast says what was applied and lists what was skipped, with the reason | PXTOOL shows nothing when a part of a file does not fit (a wrong device is a dialog, the rest is silent) |
| Default loads `<driver><mode>.def.dsc` from the firmware folder and does nothing for a device without one | Same file when there is one; otherwise decoders go, channels come back on under their index, the logic trigger is the default | The demo device has no shipped profile, so Default would never do anything on it |
| Default runs at once | Default asks "Reset to defaults?" first | It removes decoders and renames channels; PXTOOL's decoders went without a question as well, but the action is a menu entry next to Load |
| Store suggests `<driver><mode>.ses.dsc` in the profile folder | Store suggests `<driver><mode>.dsc` in the folder the last session file used (`pxstudio.files.dirs.v1`, key `session`) | PXTOOL's `ses` names are the automatic per-device profile; user files get the plain name |

### Parity
| Row | What | State here |
| --- | --- | --- |
| 99 | Session config `.dsc` Load / Store / Default | done in the core and in `files.ts`; commands and menu entries are requests below |

### Decisions
- **Format.** The keys are PXTOOL's `gen_config_json`: `Version` 3, `Device` (the driver name), `DeviceMode`, `Title`, `CollectMode` (hardware logic), the `SR_CONF_DEVICE_SESSIONS` values by their `info->name`, `channel` (index, type, enabled, name, colour, view_index, and vdiv, vfactor, coupling, zeroPos for oscilloscope and analog channels), `decoder`. The trigger is our own `pxstudioTrigger` object (DESIGN.md "Trigger in session files"); PXTOOL's `trigger` object is not read, and a file that has only that reports the trigger as skipped. The same function writes the `session` entry of a `.dsl` file (it carries `decoder` and `channel` now; the old `Channels` key had no reader).
- **Channels come from the device, not the signal list.** A disabled channel has no signal, so PXTOOL wrote only enabled channels and switched off every channel a file did not list. A file written here lists every channel; a PXTOOL file's missing channels still go off.
- **Not read from PXTOOL files:** measure, `strigger`, analog mapping and analog-to-logic keys, `row_height`, `Language`. Not written: the same.
- **Checks.** `Version` below 2 or missing and a file that is not JSON or not an object: `invalidRequest`. A file that does not exist or cannot be opened: `loadFailed`. Another driver or another mode: `invalidState` (PXTOOL checked this for hardware only; here for every device, because a mode mismatch would otherwise switch every channel off). A capture or a save running: `captureInProgress` / `sessionBusy`. Nothing changes before these pass. After them, a part that does not fit is skipped and reported: a channel the device does not have, an option the driver refuses, a trigger the device cannot run, decoders in a non-logic mode.
- **Order.** Decoders already on the session go first (PXTOOL's `del_all_protocol`), then collect mode (hardware logic), device options (the demo's pattern first, because it rebuilds the channels), channels (on/off first: switching a channel rebuilds the traces and drops their colours), trigger, decoders. A decoder needs data; switching channels drops the captured data, so the restored decoders decode the next capture.
- **Default without a shipped profile** does not reset device options (nothing says what their defaults are). The confirmation text promises decoders, channels and trigger only.
- **Files as devices.** A file's options and trigger cannot change; those parts are skipped with the reason.

### Open points
- Device options for devices without a default profile (the demo): a reset would need the driver's defaults, which libsigrok does not list.
- Hardware (`DSLogic`, `DSCope`) was not available: the collect mode, a shipped `.def.dsc` and an oscilloscope round trip are written after PXTOOL's code but not run on a device.
- The automatic per-device profile PXTOOL saves on exit and loads on open (`gen_config_file_path`, `load_device_config`) is not part of this step.

### Decoder enhancements

Parity rows 68, 69, 71, 74, 75 are done; row 70 is recorded as not done (below). The core
side is in `ext/pxstudio-core` (`cpp/bridge.cpp` decoder section, `src/model.rs`,
`tests/decoder_stack.rs`); the UI is `DecodersPanel.tsx`, `DecoderEditor.tsx`,
`ProtocolPanel.tsx`.
### Motion inventory
| Element | Trigger | Motion | Token | Reduced motion |
| --- | --- | --- | --- | --- |
| Inline "Stack on" Select in the New decoder card | choosing a decoder that does not read the channels | the card is the one that already opens inline (no extra transition); the Select's popup uses the library's Select motion (`PRESENCE`, 150 ms) | `fast` | appears at once |
| A stacked layer row on a card | a decoder is stacked on it | the card grows by one 28 pt row (no animation) | none | same |
| Removing a layer | the layer's x button | the row leaves at once; the annotations reload | none | same |
| Decode between cursors / Whole capture buttons | press | the button's press scale (`pressClass.button`) | `fast`, settle | no scale |
| Range text on the card | the decoder decodes a range | text appears with the card's state update, no animation | none | same |
| Search field | focus (pointer or Tab) | the field's focus ring (`focus-visible:ring-[3px]`), the Enter and Shift+Enter keys bind while it has the focus | `instant` ring | ring appears at once |
| Match counter `n / total` | typing, Next, Previous | text change, no animation | none | same |
| Selected row of the match | Next, Previous, Enter, Shift+Enter | the table's own row selection fill (`bg-muted`, 120 ms colour transition) and a scroll to the row | the table's `duration-120` | no transition (`motion-reduce`) |
| Waveform at the match | Next, Previous, Enter, Shift+Enter | `Session.showRegion` (the viewport's own scroll and zoom, `src/waveform`) | none added | same |
### Redesign
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Stacking: the "protocol" dialog adds a decoder and a second dialog stacks sub decoders with a drop-down of "stack on" | One New decoder card; a decoder that reads another's output (`DecoderInfo.inputs` has no `logic`) shows a "Stack on" Select of the session's decoders that can feed it, in place of channels. Add stays off until one is chosen. | One flow for both kinds; the card only offers parents that pass type checks, so a mismatched stack cannot be made |
| A stacked decoder is a row of the same list, removed with the decoder | The layers sit under the decoder they read, each with its own x. Removing a layer also removes the layers above it (they read its output). | A layer without its input would be an error row |
| Decode range is typed into the options dialog (two sample numbers) | "Decode between cursors" on the card, enabled with two cursors, and "Whole capture" to clear; the range shows on the card in time | The range is chosen on the waveform, never typed; the button says why it is off |
| Number format is a combo on each decoder row of the Decoders dock | A Select in the Protocol list header, shown only when the decoder has annotations the format changes | The format affects the list, so it sits there |
| Keyword search is a combo in the dock with a count label and two arrow buttons | A search field in the Protocol list header with `n / total`, Previous and Next buttons, Enter and Shift+Enter | One line of controls over the list it searches; the keys of a find bar |
| Protocol list lists one row, or the rows one by one | The all-rows view is merged by start sample | A decoder's rows are one conversation; a row-by-row list hides the order |
### Parity (docs/parity-matrix.md)
| Row | What | State here |
| --- | --- | --- |
| 68 | Stacked decoders | done: `DecoderSpec.stackOn`, `DecoderState.stack`, `Session.removeStackedDecoder`; survives `.dsl` save and open (cargo test `decoder_stack`) |
| 69 | Decode range from two cursors | done: `Session.setDecodeRange`, `DecoderState.range`, the card's buttons |
| 70 | Translate parameter names | not done, see open points |
| 71 | Annotation data format | done in the core (`Session.setAnnotationFormat`, `DecoderState.format`, `numeric`) and the list header; see decisions about `numeric` |
| 74 | Time-ordered list across rows | done: `AnnotationQuery.order: "time"`, used by the all-rows view |
| 75 | Annotation keyword search with count and prev/next | done: `Session.searchAnnotations`, the header's field and buttons |
### Decisions
- **Stacking is in the bridge, not in `SessionService`.** The `#if 0` body of `SessionService::add_decoder` stays as it was (CRLF/mixed file; the MCP service still answers `ConfigNotSupported`). `add_decoder(stack_on)` builds the layer's options with the types its option definitions declare (`option_variant`), checks that its `inputs` meet the top layer's `outputs`, appends it with `DecoderStack::add_sub_decoder`, copies the decoder's range onto it and decodes again. A layer reads the output of the top of its parent's stack, so stacking on a stacked decoder extends the chain. It returns the parent's instance id: a stacked decoder is not a decoder of the session.
- **Removing a layer removes the layers above it**, then decodes again. `Session.removeStackedDecoder(instanceId, index)`; 0 is the first layer above the decoder.
- **The range is held by `DecodeTrace` (cursors 1 and 2) and each `Decoder`'s region.** `frame_ended` keeps `_decode_end` only while cursor 2 is not 0, so `setDecodeRange` sets both; the whole capture is cursor 2 = 0. An explicit range may not end at sample 0. Refused while capturing (`captureInProgress`), without data (`invalidState`), for start after end or end past the data (`invalidRequest`). `DecoderState.range` is `null` when the region starts at 0 and reaches the end of the data.
- **`DecoderState.numeric` is stricter than `DecoderStatus::m_bNumeric`.** The C decoders attach a hex value to many annotations (`C_ANN_PUT_VAL`) but print the number into the text, so the format cannot change it. `Annotation::annotations()` reformats only text with a `{$}` slot (or a value with no text). `numeric` is true when such an item exists (read once the decoder is done), so the control is shown for decoders where it does something (ade77xx, nrf24l01, nrf905, rfm12 among the shipped C decoders) and not for I²C, UART and the like. The demo data has no such decoder, so the effect on text is tested in ctest (`test_annotation_format.cpp`) and the control with a stand-in core (`ProtocolPanel.test.tsx`).
- **The format is not saved.** `StoreSession::gen_decoders_json` writes no format, and PXTOOL keeps it in the app config per protocol. It starts as hex.
- **Time order is made once per decoder state.** A decoder's rows are in the order the decoder emitted annotations, which is not the order of their starts (an address annotation is emitted after the first bytes inside it), and a row cannot be searched by binary search. The bridge sorts every annotation's (start, row, index) into one index, kept while the per-row counts and first and last annotations are the same and the decoder is not running. `annotations(order: "time")` and `searchAnnotations` read it; the page is made with `list_annotation`.
- **Search results carry `positions`**: where each match is in the list of the same scope (the rank in time order for all rows, the place in the row for one row), so the list can select and scroll to the match row without asking for it.
- **Search limit.** At most `limit` matches (10000 by default, 100000 at most); `truncated` says there were more, and the counter then reads `n / 10000+`.
- **The search keyword is feature state** (`annotationKeyword` in `selection.ts`), not saved, cleared when the list shows another decoder. Searching waits while the decoder runs and runs again as the annotation count changes.
- **Keys.** While the field has the focus, `keymap.bind({ enter, "shift+enter" }, { when: "always", overFocused: true })` steps through the matches; the binding is released when the focus leaves and when the panel goes.
- **Stack on lists a decoder when the top of its stack feeds the new one.** `stackParents` in `spec.ts` compares `DecoderInfo.inputs` of the new decoder with the `outputs` of the parent's top layer.
### Open points
- **Row 70, translate parameter names, is not done.** Option names and descriptions come from the C decoder definitions (`srd_decoder_option.desc`, with the Chinese gloss that `plainDesc` strips). Translating them needs a per-decoder, per-option table, and the i18n design has static `t()` keys only. A table could live next to the decoders (a generated JSON per decoder id); not started.
- `numeric` reports false while a decoder runs (the annotation table is not read during a decode), so the control appears when the decode ends.
- The number format and the search keyword are not part of a saved session.
- Editing a stacked layer's options is not in the card: remove the layer and add it again with the options. The core reads the options (`DecoderState.stack[].options`).
- Sorting the time index is O(n log n) after every change of a decoder; a decoder with millions of annotations would pause the list for a moment while it is rebuilt.

## Last core gaps (P5, step 17)

Trigger-relative time (View > Time from Trigger), edge counts between cursors, Y cursors and X/Y pairs on analog and DSO lanes, log file options in the Log panel, the display options the core acts on (Settings > General > Display), and per-format export options.

Behaviour change: the core had never loaded PXTOOL's app settings, so `AppConfig::appOptions` was uninitialised. The bridge now sets PXTOOL's defaults at startup (follow newest data on, trigger in the middle on, keep aborted data off). Quick scroll is dropped: the waveform has no inertia by design.

### Trigger time, edges, Y cursors

### Time origin (item 1, parity row 35)

#### Motion inventory

None. The origin control is a Select that changes text; times and the ruler labels are numbers and
are not animated (tabular numerals). The ruler's `T` flag appears and disappears with the choice,
without a transition.

#### Behaviour

- The user chooses **Capture start** or **Trigger** in the Measure panel (Select `measure:origin`)
  or with View > Time from Trigger. The choice is a UI preference kept in Storage
  (`pxstudio.measure.v1`).
- The origin in use is the trigger only when the capture has one (`viewState().triggerSample`);
  without a trigger the Select is disabled, reads "Capture start", and a note says why.
- From the trigger, times are `(sample - trigger) / rate`, negative before it with a real minus sign.
  Applies to cursor times, the pulse card's "At" time, the status readout (it shows
  "Times count from the trigger" next to the numbers) and the ruler labels.
- Distances between cursors do not depend on the origin and are unchanged.
- Typed cursor times are read with the origin (negative values allowed from the trigger).
- Renderer prop `timeOrigin` (`"start"` | `"trigger"`) shifts the ruler and draws a `T` flag on the
  trigger line, using the trigger palette token.

#### PXTOOL UI | Redesign | Reason

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Times shift by the trigger implicitly in DSO mode (`cursor.cpp has_hoff`) and `T` marks the ruler (`ruler.cpp:558`) | An explicit origin choice in the Measure panel and the View menu, with a note | The user sees and picks what zero means |

#### Parity

| Row | State |
| --- | --- |
| 35 Trigger-relative time in ruler and cursors | Done for logic captures: ruler, cursor times, pulse time, status readout |

#### Open points

- DSO `trig_hoff` (the horizontal trigger offset) is not part of the origin; the origin is the
  trigger sample (`trig_index`). Needs a DSO device to check against PXTOOL.
- The headless tests run on the demo device, which gives no trigger sample. The enabled path
  (switching to Trigger) is covered by the pure formatting tests and the renderer pixel test; the
  Measure test exercises the switch when the capture has a trigger. A hardware capture with a
  trigger is needed to see it end to end.

### Edges card (item 2, parity row 59)

#### Motion inventory

None. The card's numbers change with the cursors and are not animated (tabular numerals).

#### Behaviour

- The Measure panel has an Edges section: a logic-channel Select (its own, apart from the pulse
  channel) and a card with rising, falling and total edge counts between the cursor pair
  `cursorRegion` picks (the active cursor and the next one; the previous one for the last).
- Counted by `Session.countEdges(channel, start, end)`, which calls `pv::model::count_edges`
  (PXTOOL `LogicSignal::edges`, `get_nxt_edge` loop). Either order of the two samples gives the same
  result. An edge is counted at the sample where the new level starts, after the earlier sample and up
  to the later one. `valid` is false when the range goes past the last sample or the channel has no
  data; the card shows "—".
- Counted again when the channel, either cursor or the capture changes. Not counted while a capture
  runs (the core refuses; the card shows "—").
- The card's description gives the two times with the chosen time origin.

#### PXTOOL UI | Redesign | Reason

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Edge rows with two cursor buttons each, a channel combo and a `r/f/total` text (`measuredock.cpp`) | One Edges card on the active cursor pair with labelled Rising, Falling and Total rows | No cursor-picking popups: the pair is the one the waveform already highlights; labels replace the slash-separated text |

#### Parity

| Row | State |
| --- | --- |
| 59 Edges between cursors on a channel | Done on logic captures. One card for the active pair; PXTOOL's several rows (up to its limit) are not kept |

#### Open points

- Several edge rows at once (PXTOOL allows a list) is not built; the card follows the active pair.
- Tests: `ext/pxstudio-core/tests/edges.rs` checks counts against the pattern search's rising and
  falling hits; the ctest `pxcore_session` compares `count_edges` with a raw sample scan. No
  hardware needed.
### Y cursors and X/Y pairs (item 3, parity rows 46, 60, 117, 125)
#### Motion inventory
None. Y cursor lines appear, move and go with the data they mark, without a transition. A drag on
a level line moves it 1:1 with the pointer, with no inertia and no easing; the Measure panel's
levels, ΔV, Δt and 1/Δt are numbers that change in place (tabular numerals, not animated).
#### Behaviour
- Naming: X cursor = time (vertical line, the existing cursors), Y cursor = voltage (horizontal
  line on an analog or oscilloscope lane). PXTOOL uses the opposite words (its "Add Y-cursor" is the
  time cursor, "Add X-cursor" the voltage pair, `xcursor.cpp`).
- State is Rust's (`ext/pxstudio-core/src/ycursor.rs`): `(key, channel, volts)` in
  `ViewState.yCursors` and the renderer's `RenderView.y_cursors`. Session methods `addYCursor`,
  `moveYCursor`, `removeYCursor`, `clearYCursors`. `addYCursor` refuses a channel that is not an
  enabled analog or oscilloscope channel. Every change wakes the renderer and the view state.
- Cleared at the start of a capture, on a device change or detach, and on a mode change; a change
  of the signal list drops the cursors whose channel is gone or changed kind (oscilloscope ↔ analog).
- The pointer: `hitTest(x, y, lanes)` and `dragStart(x, y, lanes)` take the analog lanes with a value
  axis as TSX lays them out (`yLanes` in `src/waveform/lanes.ts`, scrolled). The volts at a row follow
  the renderer's mapping (the lane less a 10% pad at both ends). A Y cursor within 5 points of the
  pointer's row on its own lane is picked up; when a time cursor is in reach too, the nearer wins (a
  tie goes to the time cursor). `dragMove(dx, dy)`: the level moves `dy` points 1:1 and stops at the
  axis' ends. Over a pad, the pointer's volts stop at the axis' end.
- The renderer draws each Y cursor on its channel's lane (only lanes with an axis): a dashed line in
  the `cursor` token and a flag at the right edge (`Y1 1.25 V`, background-token text), clipped and
  scrolled with the lane. A level outside the axis is not drawn.
- Waveform context menu: "Add X Cursor" (was "Add Cursor Here"), "Add Y Cursor" only over an analog or
  oscilloscope lane with an axis (at the pointer's volts), "Remove X Cursor" / "Remove Y Cursor" when one
  is under the pointer. A Y cursor added or picked up becomes the active cursor; Delete (and Backspace)
  removes the active cursor, time or voltage (`activeCursor` / `activeYCursor` in `cursors.ts`, at most
  one set).
- Measure panel, shown while an analog or oscilloscope channel is on: a "Y cursors" section (add at
  0 V, or the middle of the range when 0 V is outside it; clear), one row per cursor (`Y1`, channel
  name, a typed level field that takes `1.25`, `250 mV`, `-0.5 V`, a bare number in the unit shown,
  kept inside the channel's range; remove), "Voltage distance" rows (ΔV of each cursor and the next
  higher one on the same channel), and a "Cursor pair" card: ΔV of the pair `yPair` picks (the active
  Y cursor and the next one up, else the first channel with two) with Δt and 1/Δt of the time cursor
  pair `cursorRegion` picks, "—" for a missing half. Same in oscilloscope and analog (DAQ) mode.
- The status readout adds `ΔV 1.25 V` while a Y pair exists.
#### PXTOOL UI | Redesign | Reason
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| "Add Y-cursor" adds a time cursor, "Add X-cursor" a voltage pair (`viewport.cpp`, `xcursor.cpp`) | X = time, Y = voltage, in the menu and the panel | The axis a line measures names it; PXTOOL's names are swapped against that |
| An X-cursor is a pair of levels with a per-channel ladder of labels beside the trace, dragged by its handles | Single Y cursors per channel with a flag at the lane's right edge; ΔV between neighbours in the Measure panel | One line is one value, like the time cursors; the numbers sit in one place instead of over the trace |
| Voltage read-outs only in DSO mode | The same rows and pair card in oscilloscope and analog (DAQ) mode | Both modes have volts per division |
| Δt and frequency of a cursor pair and ΔV live in separate places | One "Cursor pair" card with ΔV, Δt and 1/Δt | The X/Y pair is read together |
#### Parity
| Row | State |
| --- | --- |
| 46 Context menu Add X / Add Y cursor | Done: Add X Cursor, Add Y Cursor over analog/DSO lanes, Remove X / Y Cursor |
| 60 Y cursors (voltage), X/Y pairs | Done in Rust (not pxcore's `XCursor`); single cursors, pair read-out in the panel |
| 117 X/Y cursors with voltage and frequency | Done: ΔV, Δt, 1/Δt card |
| 125 Cursor measurement X and Y | Done for DSO and analog (DAQ) mode |
#### Open points
- Y cursors are not saved with a session file (PXTOOL does not save its X-cursors either).
- A Y cursor keeps its volts when the channel's volts per division or offset change; it may then
  leave the axis and is not drawn until it is back in range (the panel still lists it).
- The math lane has no value axis, so it takes no Y cursors.
- Hardware: true oscilloscope vertical values need a scope; the demo DSO and the demo data logger
  are the headless stand-ins (`YCursors.test.tsx`, `ext/pxstudio-core/tests/ycursor.rs`).

### Waveform

### Y cursors in the context menu (FEAT-002 item 3, parity row 46)
#### Motion inventory
None. The context menu is the platform's; the cursors it adds appear without a transition.
#### Behaviour
- The menu reads the hit test at the pointer (`Waveform.tsx` passes `x`, `y` and the analog lanes
  with a value axis, scrolled): "Add X Cursor" always; "Add Y Cursor" only over an analog or
  oscilloscope lane with an axis, at the pointer's volts; "Remove X Cursor" / "Remove Y Cursor" when
  one is within 5 points; then Clear Measure Point, Zoom to Selection, Zoom to Fit as before.
- A drag picks up a Y cursor near the pointer's row (`onYCursorPick`, the active cursor for
  Delete) or else the time cursor near its column; see `src/features/measure/NOTES.md`.
#### PXTOOL UI | Redesign | Reason
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| "Add Y-cursor" (time) and "Add X-cursor" (voltage) everywhere on the view | "Add X Cursor" (time) everywhere, "Add Y Cursor" (voltage) only over a lane with volts | Names follow the axis; a voltage cursor is offered only where a voltage exists |
#### Parity
| Row | State |
| --- | --- |
| 46 Context menu Add X / Add Y cursor | Done |
#### Tests
`src/features/measure/YCursors.test.tsx` (menu items over DSO, analog and logic lanes, Delete,
drag), `src/i18n/Panels.test.tsx` (Chinese labels).

### Log options

### Log options (FEAT-003 item 4, parity row 133)
#### Decision: Log panel, not Settings
The options sit in a popover on the Log panel's toolbar ("Log options"). They act on the log the
panel shows (what is written, where the file is, clearing and opening it), and PXTOOL keeps them
in its log bar (`logobar.cpp`). Settings keeps no copy: one place, and the user finds them where
the log is. The Help-menu command `app.logOptions` ("Log") shows the panel.
#### Motion inventory
Only the popover's open and close (the nsh-shadcn Popover default). The file size is a number and
is not animated (tabular numerals). The Select and the checkboxes change at once.
#### Behaviour
- Level 0 to 5 (none, error, warning, info, debug, detail) is the core's xlog level: what the core
  records. It applies to the log file; the panel's own filter (error, warning, info) keeps filtering
  the messages the core sends the app.
- "Save log to file" attaches the file receiver (`dsv_log_enalbe_logfile`); off detaches it and keeps
  the file. "Add to the existing file" is PXTOOL's append mode and applies when saving starts (off
  starts the file empty). Changing it while saving takes effect the next time saving starts.
- "Clear file" empties the file while it is written (`dsv_clear_log_file` resets it) and deletes it
  otherwise. "Open file" opens it with the system's program (`open`, `explorer`, `xdg-open`), from
  Rust: nsh's `openUrl` refuses `file:` URLs. Both are disabled until the file exists.
- The panel's own Clear still empties the panel's list only.
- The settings are kept in Storage (`pxstudio.log.file.v1`) and applied again when the log starts;
  the core keeps no state across runs. Bad saved data is ignored.
- The core had no log context in PXStudio (`dsv_log` was never made, so nothing was logged). The
  bridge now makes it at startup without the console receiver (the app has no console), so the file
  is the only place it writes.
- File path: PXTOOL's (`<app data>/PXTOOL.log`). `PXSTUDIO_LOG_FILE` overrides it (the tests use it).
#### PXTOOL UI | Redesign | Reason
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| A log bar with a level combo, save and append check boxes and Open and Clear buttons | One "Log options" popover on the panel's toolbar, the controls named, the file's path and size shown | The bar is a second strip; the options belong with the panel and the file's state is useful beside them |
| Level combo: 0 to 5 as numbers | Named levels (None, Error, Warning, Info, Debug, Detail) | Numbers say nothing |
#### Parity
| Row | State |
| --- | --- |
| 133 Log options: level 0-5, save to file, append, open, clear | Done: popover on the Log panel; level, save, append, open, clear. Open launches a program, so it is covered by the disabled and enabled state only |
#### Open points
- The panel lists the messages the core sends the app (error, warning, info). Debug and detail lines
  go to the file only; showing them in the panel needs the core to deliver them (`dsv_take_ui_logs`
  is not drained by the bridge). Not done.
- `xlog_remove_receiver_by_index` does not close the file it detaches; the handle stays open until
  exit. Harmless; it is in `core/common/log/xlog.c`.
#### Tests
- `ext/pxstudio-core/tests/log.rs`: real file in a temp folder (defaults, bad levels, write, level,
  append against empty, clear while written and not).
- `core/pxcore/test/test_log.cpp`: the same on pv/log.cpp (ctest `pxcore_unit`).
- `Log.test.tsx`: the popover shows the core's state, saving creates the file and a level change
  grows it, Clear file empties it, settings are saved and applied at startup, bad saved data, Chinese.
#### Needs hardware
None. Pressing Open file launches the system's program; not pressed in tests.


#### Update (MCP spec phase 1): one JSONL file per start
The log moved to one structured file per start of the app (spec `.kiro/specs/pxstudio-mcp/`, R1, R2). Each line
is a JSON object (`ts`, `level`, `source`, `module`, `session`, `msg`, extra fields); the core's xlog lines,
the user's operations (`log_op!` in `api.rs`) and MCP calls share the file. Files live in `logs/` of the user
data folder; the newest 20 starts and 100 MB at most are kept, a file stops at 100 MB. This supersedes the
behaviour above where they differ:

- **No "Add to the existing file".** Every start of the app writes a new
  `logs/<start time>.jsonl`, so there is nothing to append to. PXTOOL's option
  (`logobar.cpp`) is gone from the options popover and from `LogSettings`. A
  saved `pxstudio.log.file.v1` that has `append` is still read; the field is
  ignored (`parseFileSettings`).
- **Save to file is on by default** (level info). PXTOOL's default was off.
  A user who changed any log option before this change has `saveToFile: false`
  saved (the first version saved all three fields); that value is kept, so
  they keep what they had until they turn it on.
- **"Open file" is "Open log folder".** The log is one file per start and the
  useful action is to see all of them (and the newest 20 kept, 100 MB at
  most), so the button opens `logs/` in Finder / Explorer.
- **"Clear file" empties this start's file** (and writes its first line again)
  instead of deleting it when saving is off: the file always exists now.
- The popover shows the path of this start's file and its size, as before.

Motion: none new (one checkbox and its help text were removed from the popover).
Findings: xlog calls receivers with its lock held, so the receiver only queues; libsigrok logs through the same
xlog context (domain `sr`), so one receiver gets both; libsigrokdecode's own `srd:` lines go to stderr and are not
in the file; no exit record is written.

### Display options

### Display options (FEAT-003 item 5, parity rows 45, 118, 129)
PXTOOL's Display options dialog (`applicationpardlg.cpp`) has these options for the logic view. Each
was read against its use in PXTOOL and against PXStudio's design.
| PXTOOL option | State | Why |
| --- | --- | --- |
| Quick scroll (`quickScroll`, a fast drag released keeps the view moving) | Dropped | DESIGN.md (waveform motion inventory): "Drag pan, cursor drag: none: follows the pointer, no inertia on release". The option names that inertia, so there is nothing for it to switch |
| Auto scroll latest (`autoScrollLatestData`) | Kept: Settings > General > Display "Follow the newest data" | While a loop or stream capture runs in logic mode, the core scrolls the view so the newest data is at the right edge (`ViewState::scroll_to_logic_last_data`, on the 30 Hz real-time refresh). Off leaves the view where it is |
| Used abort data (`swapBackBufferAlways`) | Kept: "Keep an aborted repeat capture" | In Repeat mode, stopping while a later capture runs normally drops that capture and keeps the last complete one; on, the running capture's data is shown. This is the core's own code path (`sigsession.cpp`), which now reads a defined value |
| Trig pos in middle (`trigPosDisplayInMid`) | Kept: "Trigger in the middle" | When the trigger arrives (`ViewState::set_trig_index`), the view centres on it |
| Profile in bar (`displayProfileInBar`) | Dropped | PXStudio has no such bar; the device and configuration live in the title bar and the Session menu. Row 129's fifth option, which the row's own note leaves out ("bridge for the first four") |
| Font size, warn on multiple triggers, translate decoder dialog | Not display options of the core; font size is the shell's density, the others are other rows | Out of this item |
#### Motion inventory
None. Three switches that change at once; the dialog's own open and close are nsh-shadcn's.
#### Behaviour
- Defaults are PXTOOL's: follow on, trigger in the middle on, aborted data off. The core had never
  loaded PXTOOL's settings, so `AppConfig::Instance().appOptions` was uninitialised memory; the
  bridge now sets all of it at startup (`init_app_options`).
- The values live in the core (`App.displayOptions()`, `App.setDisplayOptions()`); the dialog reads
  them back after a change. The three are kept in Storage (`pxstudio.display.v1`) and applied again
  when the settings controller starts (at launch, with the commands).
#### PXTOOL UI | Redesign | Reason
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| A "Display options" dialog of its own, grouped Logic and Scope, with a restart note | A "Display" group on Settings > General, a switch and a line of help per option; a change applies and is saved at once | One Settings dialog; no OK/Cancel; each option says what it does |
| Terse labels ("Used abort data", "Auto scoll latest") | Labels that say the effect | The names meant nothing without the manual |
#### Parity
| Row | State |
| --- | --- |
| 45 Quick scroll, auto scroll latest data, used abort data | Auto scroll and used abort data done; quick scroll dropped (no inertia by design) |
| 118 Trig pos in middle | Done |
| 129 Display options dialog | Done for the first four as the row says: three kept, quick scroll dropped; profile in bar dropped |
#### Open points
- The trigger centring and the aborted-data option cannot be seen on the demo device in a Rust test:
  the demo gives no trigger sample and its repeat captures finish in milliseconds, so a stop never
  lands inside one. Centring is covered by `pxcore_session` (ctest) on `ViewState::set_trig_index`;
  the flag's round trip by `tests/display.rs`.
#### Tests
- `tests/display.rs`: defaults, round trip, auto scroll on and off against a loop capture on the demo.
- `core/pxcore/test/test_session_headless.cpp`: trigger centring on and off.
- `Settings.test.tsx`: the switches show the core's values, send each change and save it, saved
  values apply at start, bad saved data, Chinese names.
#### Needs hardware
- Aborted repeat capture with real data (a slow device so a stop lands inside a capture).
- Auto scroll on a stream-mode device (the demo's loop mode stands in for it).
- Trigger centring from a real trigger event.

### Per-format export options

### Per-format export options (FEAT-003 item 6, parity row 96)
#### Verified: already done
Row 96 ("needs core, none") is stale. The path was in the code before this item:
`bridge.cpp format_options` reads `sr_output_options_get` for each output module, `ExportFormat.options`
lists them (id, name, description, kind bool/number/choice/text, defaults, choices), `ExportOptions.options`
carries the user's values back and the bridge applies them (`sr_output_new` options), refusing an
unknown id, a value of the wrong kind, a fraction for a number that takes whole numbers, no value and
two values (`ext/pxstudio-core/tests/export.rs`). The dialog shows them in `ExportOptionsFields.tsx`
(`files:format-options`, one control per option, `files:option:<id>`); values equal to the default are
not sent.
Formats with options on the demo build: ascii (width, charset), bits and hex (width), wav (scale),
analog (digits, a choice). No libsigrok format has a bool option today; the control exists and is
covered by the pure tests.
#### What this item added
- The option names and sentences come from libsigrok in English only. The options the formats have
  today (width, charset, scale, digits and the two digits choices) are translated
  (`optionName`, `optionHelp`, `choiceTitle` in `exportChoices.ts`; keys `files.opt*`); another option
  keeps the core's words.
- Tests: `exportChoices.test.tsx` (bool, choice, option of another format, translated names with the
  fallback); `Files.test.tsx` (each format with options shows its own and the others none; a text
  option is typed, kept, put back to default and sent; a number the core refuses fails the export
  with "Could not export" and writes nothing; a choice option in analog mode lists the core's
  choices and sends the pick; Chinese labels and help).
- The files test fixture now loads the saved language, as the shell does at launch.
#### Motion inventory
None added. The option controls change at once.
#### PXTOOL UI | Redesign | Reason
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| A separate input/output options dialog (`inputoutputoptionsdlg`) opened from the export dialog | The options are fields in the Export dialog itself, under the format, shown only for a format that has them | One dialog, no second step; the format's choice and its options sit together |
#### Parity
| Row | State |
| --- | --- |
| 96 Per-format options (`sr_output_options_get`) | Done (stale in the matrix): list, edit and send per format; labels translated |
#### Open points
- The dialog refuses nothing itself: a fraction in a whole-number option is sent and the core's
  error shows on the task card. A min/step per option would need the core to say so; libsigrok
  gives none.
- A bool option has no dialog-level test: no format in libsigrok has one.
#### Needs hardware
None.

## Parity decisions (P5)

The full PXTOOL → PXStudio parity matrix (147 rows, behaviour differences B1–B11, gap classes and a suggested order) is `docs/parity-matrix.md`, rebuilt from both code bases at 5a9aa64. Decisions taken with the user on its behaviour differences:

| Item | PXTOOL | Decision | Status |
|---|---|---|---|
| B4 file names | `<device>-<la/osc/daq>-<yyMMdd-hhmmss>` from libsigrok's lower-case acronyms and the capture's time (`storesession.cpp:2023-2100`) | Follow PXTOOL: lower-case `la`, `osc`, `daq`, and the capture's time, so existing files sort the same | Done (`names.ts`; the time is the capture's start, as the bridge reports no trigger time) |
| B5 shortcuts | F1 start, F2 stop, F3/F4 previous/next cursor, F5/F6 previous/next tab, F7 jump to zero, F8/F9/F10 zoom in/out/fit, Ctrl+H add cursor, Ctrl+G measure, Ctrl+F search, Delete removes the active cursor (`appconfig.h:149-168`) | Keep PXTOOL's meaning of F1–F10 and its other keys. Find Next / Find Previous move from F3 / Shift+F3 to ⌘G / ⇧⌘G (Ctrl elsewhere), the platform's find keys. PXStudio's own keys (⌘R, ⌘+/−/0, ⌘B, ⌘J, ⌥⌘1…5) stay as extra keys | Done (waveform interaction; key table there) |
| B6 collect mode names | Single, Repetitive, Loop | Single, Repeat, Loop ("Rolling" described something else) | Done (`options.ts`) |
| B3 repeat interval | 0.1 s on the demo device and in stream mode; asked otherwise | Match PXTOOL | Done (an Interval popover where PXTOOL asks) |
| B7 time text | `+1.250us` | Keep PXStudio's `1.25 µs` (four significant digits, unit with a space): a deliberate redesign; copied numbers differ | Recorded |
| B8 trackpad zoom | Each event zooms a full 1.5× step | Keep PXStudio's proportional zoom (one step per three lines or 100 points): smoother on a trackpad, the same per mouse notch | Recorded |
| B1 DSO zoom | Zoom steps the timebase | A bug in PXStudio (`ViewState::zoom` had no `hori_knob`) | Done (oscilloscope foundations) |

## The core without Qt (design P7, done early)

`core/pxcore` and the bridge no longer use or link QtCore; the macOS bundle went from 110 MB to 67 MB. The core needs glib, libusb, fftw3, zlib, Boost headers and nlohmann_json (no Qt install). `pxcore_no_qt` (ctest) fails the build if a Qt include comes back.

pxcore, the bridge (`ext/pxstudio-core/cpp`) and their tests no longer use Qt. The core links no
Qt, ICU or libpython; the ctest `pxcore_no_qt` checks the test binaries with `otool -L` / `ldd`.
Nothing is left unfinished: all five stages are done.

### What replaced each Qt facility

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

### JSON

nlohmann_json 3 (MIT) was already a dependency (`rpc_dispatcher`) and is header-only, so no new
dependency. Session files (`.dsc`, the decoders entry of `.dsl`) and the bridge's JSON strings
were written by `QJsonDocument::toJson`, and the bytes matter. `util::dump_compact` and
`util::dump_indented` are a hand-written serializer that reproduces Qt's format (sorted keys,
4-space indent, `"key": value`, empty container forms, integral doubles without a fraction,
shortest round-trip doubles, Qt's exponent rule, `\u00xx` escapes, raw UTF-8). `util::parse` is
strict where Qt is lenient in five cases (see `json.h`, `kQtLenient` in `test_json_golden.cpp`);
this only affects malformed files.

### Dispatcher

`EventLoop` is owned by the core thread: FIFO tasks, timers ordered by (due time, sequence), tasks
run before due timers in a turn, `post`, `post_after`, `post_every`, `cancel`, `invoke`,
`invoke_and_wait`, `process_events` (re-entrancy safe), `run_until`, and a dispatch hook. The
bridge installs the hook that takes `g_render_lock` exclusively around every dispatch with the
`t_dispatch_depth` nesting rule (what `CoreApp::notify` did). `Signal<Args...>` has Direct and
Queued connections; a Queued slot is dropped when the loop is gone, when disconnected before
delivery, or when its guard (`weak_ptr<void>`, standing for Qt's context object) has expired.
Deviation from plan.md: the emit method is `fire()`, not `emit()`, from when QtCore headers were
still included. It can be renamed now. The Rust side (`core.rs`, `pump.rs`) only had comment edits.

### Settings

Measured on the base build: the bridge never set an organization name, so QSettings used
`~/Library/Preferences/com.trolltech.unknown-organization.<app>.plist`. Nothing in the shipped app
reaches `AppConfig::LoadAll`, `SaveApp`/`SaveHistory`/`SaveFrame` (only `SetProtocolFormat`, which
has no caller) or `DiskCacheSettings::load/save`, so no preference file was written or read before
and none is now. The code was converted for completeness: `Settings` writes an INI file with
`Group/key` keys (macOS `~/Library/Preferences/unknown-organization[.<app>].ini`, Linux
`$XDG_CONFIG_HOME|~/.config/Unknown Organization/<app>.conf`, Windows
`%APPDATA%\Unknown Organization\<app>.ini`), and writes nothing when nothing changed. Old plist
files are not read.

### Golden-file approach

The Qt build produced `test/golden/{json_cases,strutil_cases,timeutil_cases}.txt`, `session.dsl`
and `session.dsc` once (FEAT-001). The generator is deleted with Qt; the data stays. Tests:
`test_json_golden`, `test_strutil`, `test_timeutil` compare the new helpers with the corpus;
`test_file_compat` (ctest `pxcore_file_compat_save`/`_load`) saves a deterministic session and
compares it with the golden `.dsl` entries (only the `trigger time` header line is masked) and
re-saves the sample chunks of a loaded golden file. To regenerate the data you would need the
base commit 690c63e with Qt installed and `-DPXCORE_GOLDEN_GEN=ON` (the option existed up to the
FEAT-001 to FEAT-003 commits).

### Behaviour notes for later work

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

### Size

PXStudio.app: 110 MB (113052 KB) before, 67 MB (68108 KB) after (`du -sh` / `du -sk`).
Removed: QtCore.framework 6.4 MB, libicudata 32 MB, libicui18n 3.0 MB, libicuuc, libpcre2-16,
libdouble-conversion, libb2, libzstd. `Frameworks/` now holds glib, intl, pcre2-8, libusb, fftw3 and
`c_decoders` (13 MB). `otool -L` of the executable and every bundled library and plugin shows no
Qt, ICU or Python; `find` for `*Qt*` and `libicu*` in the app finds nothing.

## Development notes (parallel worktrees)

- Cargo is the stock rustup cargo (`~/.cargo/bin/cargo` → `rustup`). Until 2026-12-22 the machine had huacnlee/cargo, a fork that NSH's docs recommend: it shares one build directory per crate across every checkout (`~/.cargo/targets/pxstudio-*-7c96004d`) and ignores `CARGO_TARGET_DIR`, so a core rebuild in one worktree broke another's tests. The user replaced it with the stock cargo; its launchd guard (`com.github.huacnlee.cargo-guard`, which put the fork back whenever `~/.cargo/bin/cargo` changed) was unloaded. Backups are in `~/.cargo/huacnlee-backup/`.
- With the stock cargo each checkout builds in its own target directory, so worktrees are isolated without extra settings. `CARGO_TARGET_DIR="$HOME/.cargo-targets/<worktree>"` still works and is fine to keep in workflow prompts.
- Never point a checkout at another checkout's target directory: `ext/pxstudio-core` bakes the development lib and resource paths in at compile time (`env!("PXSTUDIO_DEV_LIB_DIR")`, `PXSTUDIO_DEV_RESOURCE_DIR` in `src/paths.rs`). A build from a removed worktree points at its deleted `core/resources`, and the demo device starts without its defaults (1 MHz, 1 M, `random`), which fails a dozen tests.
- A freshly built test runner's first core start takes about a minute; the first test of a file waits up to 150 s for it.

## Bridge surface (P2)

`pxstudio-core` exports plain data and events, not dialog- or dock-shaped calls, so the backlog's
directions have their data ready:

- Session state is accessors Rust keeps (`capture`, `sampleConfig`, `traces`, `viewState`,
  `decoders`, `App.devices`, `App.device`, `App.messages`); TSX reads them and calls methods.
- Decoder panel: `Decoders.list()` gives channels and typed options; `DecoderState` and
  `DecoderLoadResult` carry `missingChannels` and errors for an inline state.
- Messages from `IMessageSink` are a log signal (`App.messages`) for toasts or banners; no call
  opens a modal.
- Save and export take a path and a format id (`App.exportFormats`); the file dialog and default
  names belong to the UI.
- Measurements are numbers with a kind (`Session.measurements`); cursors and the viewport are
  `ViewState` with methods (`zoom`, `showRegion`, `setScaleOffset`, cursor calls).

Added in P5: `Session.setCollectMode`; `Session.setTimebase`, `channelConfigs`, `setChannelConfig`, `dsoAutoSet`, `dsoMeasurements`; `App.pickOpenPath`; `SampleConfig.sampleDepths`, `hardwareDepth`; `Session.deviceOptions`, `setDeviceOption`; `Session.updateDecoder`, `DecoderState.channels` and `.options`; `Session.trigger`, `setLogicTrigger`, `setDsoTrigger`, `CaptureStatus.triggerPhase` and the `TriggerChanged` event; `Session.search` and `searchAll`. Each is described in its feature's section above.

## Waveform (P4)

The waveform is the `pxstudio/waveform` GPU renderer (`ext/pxstudio-wave`) inside
`src/waveform/Waveform.tsx`. Rust owns the viewport: TSX sends intents to `Session` methods,
the core's `ViewState` changes, and the renderer reads the exact view (u64 sample offsets) from
a Rust mirror each frame. Colours come from the `palette` prop, which TSX builds with `token()`
from `wave-bg`, `wave-grid`, `wave-fg`, `cursor`, `trigger`, `selection` and `decode-1..8`;
channel colours come from trace data.

### Motion inventory

| Change | Tool | Tokens |
|---|---|---|
| Zoom In / Zoom Out / Fit buttons, menu "Zoom to Fit" | Rust `AnimatedValue` `viewMix` timed in Rust; the renderer interpolates zoom geometrically, the centre linearly | 240 ms, ease-in-out |
| Wheel zoom and pan | None: each coalesced wheel burst is applied at once, so the view follows the wheel | — |
| Drag pan, cursor drag | None: follows the pointer, no inertia on release | — |
| Hover line | None: follows the pointer | — |
| Live capture data | None: new data is drawn as it arrives, never animated | — |
| Reduced motion | Animated zooms jump to their end | — |

### Bridge calls for the waveform

- `Session.wheel({x, dx, dy, lines, fine, pan})`: returns at once. Bursts coalesce into one core
  job. Three lines or 100 points is one ×1.5 step. `fine` (Ctrl/⌘) is a quarter step. `pan`
  (Shift), or a mostly sideways swipe, pans 40 points per line.
- `Session.dragStart(x)` → `{cursor}`. A cursor within 5 points is picked up; otherwise the drag
  pans. `dragMove(dx)` and `dragEnd()` follow it.
- `Session.hitTest(x)` → `{sample, cursor}`, for context menus.
- `Session.zoomFit(animate?)`, `Session.zoomAnimated(steps, anchor?)`, `Session.viewMix()` (the
  `AnimatedValue` the renderer gets as `viewMix`), `Session.renderHandle` (the `session` prop).
- The renderer queries samples on its own thread. It takes the core's render lock shared, with
  try-lock; while the core thread dispatches an event, the query reports busy, and the renderer
  keeps the last frame and draws again on the next frame.

## P6 parity: trace headers, capture toolbar and demo decoders

Two parallel workflows (p6-header-toolbar, p6-demo-decoders), merged into nsh-build. Their notes follow as they were written, with the edits outside each branch's files that the orchestrator allowed (Shell.tsx toolbar order, WaveformPanel.tsx scroll-bar spacer, RemoveDecoders.test.tsx moved to src/features/decoder).

### Trace headers and capture toolbar (p6-header-toolbar)

This workflow (`p6-header-toolbar`) cannot edit DESIGN.md or docs/parity-matrix.md, so this file holds the
following: the parity table, the motion inventory, the redesign and reversal notes, the decisions on the open
points, and the edits made outside the files this workflow owns. Fold them into DESIGN.md and the parity matrix
at merge.

#### Parity table

Reference sources: `DSView/PXTOOL/pv/view/logicsignal.cpp`, `view/header.cpp`, `view/trace.cpp`, `view/trace.h`,
`view/decodetrace.cpp`, `view/view.cpp`, `toolbars/samplingbar.cpp`, `dock/triggerdock.cpp`, `mainwindow.cpp`.

| PXTOOL function | What it does | PXStudio | Status |
|---|---|---|---|
| `LogicSignal::paint_type_options` (logicsignal.cpp:224-300) | Five 20px squares right of the name on every logic trace: rising, high, falling, low, either edge; the set one filled blue, the hovered one lighter | `TraceHeaders.tsx` `TriggerToggles`: five `IconToggle`s in the same order on each logic lane; the set one filled `primary`, hover `accent` wash | done (glyphs redesigned, see below) |
| `LogicSignal::mouse_press` (logicsignal.cpp:495-518) | A press on a square sets that condition; a press on the set one clears it (`NONTRIG`). One condition per channel | A press sets channel `i` of the simple pattern to `R`/`1`/`F`/`0`/`C`; a press on the set one sets `X` | done |
| `LogicSignal::commit_trig` + `TriggerDock::try_commit_trigger` (triggerdock.cpp:998-1048), called at `DSV_MSG_START_COLLECT_WORK_PREV` | The header conditions are the simple trigger: committed at start with `ds_trigger_set_en(true)` when any is set; ignored when the dock is on Advanced/Serial | The header writes the Rust simple pattern at once (`setLogicTrigger({...logic, enabled: true, simple})`, mode unchanged). The Trigger panel's Simple list reads the same pattern, so both always agree; on Advanced/Serial the simple pattern is kept and unused, as in PXTOOL | done |
| `Header::mousePressEvent` (header.cpp:284-287), `mouseMoveEvent` (header.cpp:473-477) | No trigger presses and no hover while a capture runs | The toggles are disabled while a capture runs, for a file (no trigger) and outside logic mode | done |
| `TriggerDock` warning "Trigger setted on multiple channels" (triggerdock.cpp:1018-1046) | A modal at start when more than one header condition is set | Not shown: the Trigger panel's count ("2 set") says it | redesigned (no modal, as DESIGN.md's trigger redesigns) |
| `paint_type_options` loop-mode grey (logicsignal.cpp:240-243) | Squares drawn grey in loop mode | Not done: the colour only; loop mode keeps the same toggles | not done |
| `Trace::paint_label` (trace.cpp:202-309) | A label at each trace's right: the channel index, `D` for a decoder, `M` for math, in the trace colour | `TraceBadge` at every row's right: the index, `D`, `M`; outlined in the trace (or decoder) colour | done |
| `DecodeTrace::paint_label` + `decoder_display_name` (decodetrace.cpp:99-115, 247-262) | The decoder's name (`1:I²C`) | The first row of each decoder shows `DecoderState.name` | done |
| `DecodeTrace::paint_type_options` (decodetrace.cpp:733-755) | The bound channel indexes right-aligned in the trigger area, as `0,1` / `3-0` | `decoderChannels()`: the same string algorithm (ported, including its order), over the channels in the decoder's own channel order (`Decoders.list()`) | done |
| `DecodeTrace` colour swatch (`DecodeColours`, decodetrace.cpp:139-143) | A swatch in the decoder colour | A swatch in the decoder's `decode-N` token | done |
| `SamplingBar::on_triggers_toggle` / `update_triggers_toggle_btn` (samplingbar.cpp:1854-1869), `View::set_triggers_visible` (view.cpp:1788-1797), `View::headerWidth` (view.cpp:1008-1013), `Trace::paint_label` collapsed branch | Leftmost toolbar button (`trigger-eye.svg` / `trigger-eye-off.svg`, "Show/Hide trigger settings"). Off: the header column collapses to the label strip (no swatch, name or trigger squares), the work-mode corner hides; saved in `AppConfig.appOptions.triggersVisible` (default on) | Leftmost toggle of the toolbar (`eye` / `eye-off`), the column collapses to the badge strip; saved in `Storage` (`waveform.triggersVisible`, default on). The work mode Select stays in the toolbar | done (work-mode corner: redesigned, it is not in the header here) |
| `LogicSignal::paint_type_options` collapsed dot (logicsignal.cpp:226-233) | A blue dot when a condition is set and the squares are hidden | Not drawn: in PXTOOL it lands at x = −8 of a 36px column, so it never shows | not done (invisible in PXTOOL too) |
| `SamplingBar` `_lbl_device`, `_lbl_smplrate`, `_lbl_buffer`, `_lbl_mode` (samplingbar.cpp:182-245, 329-338; `text-transform: uppercase` in themes/*.qss) | A caption left of each combo: DEVICE, SAMPLE RATE, BUFFER, MODE (设备, 采样率, 缓存, 模式) | A caption left of each Select (`t()`, upper case in English): Device, Work mode, Sample rate (Time/div in DSO), Buffer, Mode | done |
| `SamplingBar::_device_selector` (samplingbar.cpp:211-221) | Device combo in the toolbar | A Device Select in the Sampling group; switching asks to save first (`guard.requestDeviceSwitch`, as the title bar's device menu) | done |
| `_lbl_mode` visibility (samplingbar.cpp:1474-1500, 1689-1690) | MODE (and its combo) only in logic mode on a device (not a file) | Mode Select and caption shown in logic mode only, not for a file | done |
| `_instant_button`, `on_instant_stop` / `action_instant_stop` (samplingbar.cpp:259-274, 1342-1398) | "Instant" next to Start; in DSO "Single"; while its capture runs it reads "Stop" and stops it; disabled while a normal capture runs; hidden in analog mode | An Instant button after Start that runs `capture.instant` (shared with the menu and `i` / `mod+shift+r`). It reads Instant, Single in DSO, and Stop while its own capture runs, with the same enabled rules. It is left out in analog mode | done |
| Run/Instant button styles (samplingbar.cpp:397-424, 1747-1778: purple Start, red Stop, green Instant, grey disabled) | Coloured by state | Theme variants: primary Start, destructive Stop, secondary Instant, spinner while starting or stopping | redesigned (theme tokens) |
| `retranslateUi` Start label while an instant capture runs (samplingbar.cpp:380-387), `update_view_status` (1738-1746) | Start keeps "Start" and is disabled during an instant capture | Start/Stop stays the one Stop for any capture | redesigned (one Stop control; both stop the same capture) |
| Start/Instant at the right end of the capture strip (`lay->addStretch(1)` before them) | Right-aligned | Right after the settings (Sampling group), before File and View | redesigned (see "Toolbar order") |

#### Redesign and reversal notes (for DESIGN.md)

- **Reversal of DESIGN.md line 60** ("Simple trigger set per channel by clicking trigger icons ... A channel list
  in the Trigger panel"). The user asked for PXTOOL's header trigger icons back (2025-12, "左边栏 ... 颜色块的右边会有对应的边缘
  icon，同时要对齐它的点击逻辑"). The headers now carry the five toggles with PXTOOL's click logic, and the Trigger
  panel keeps its per-channel Select list. Both write the same Rust simple pattern, so the panel's overview and
  Clear stay. The old objection ("no keyboard model") is gone: every toggle is a focusable toggle button with a
  name ("Rising edge on D0") and a pressed state.
- **Header trigger glyphs.** PXTOOL draws step lines. Lucide has no step glyphs. An edge is a bare arrow and a
  level is an arrow against its rail: rising `arrow-up`, high `arrow-up-to-line`, falling `arrow-down`, low
  `arrow-down-to-line`, either edge `arrow-up-down`. Every toggle has a hint with the condition's name.
- **Collapsed headers keep the badge strip** as PXTOOL does. PXTOOL's work-mode corner overlay is not in the
  header column here (it is the toolbar's Work mode Select), so it does not hide.
- **Capture buttons with state** (the user asked for richer styling than black icon actions). Start and Instant
  are labelled `Button`s in the toolbar's Capture group (`CaptureButtons.tsx`), not icon actions:
  - Start is `default` (primary fill) while idle.
  - While a capture starts it shows a spinner and "Starting…", and it can still stop the capture. While the
    capture records it is "Stop" in `destructive`. While the capture stops it shows a spinner and "Stopping…" and
    is disabled.
  - Instant is `secondary` ("Instant", "Single" in DSO). While its own capture runs it becomes a destructive
    "Stop".
  - The busy states set `accessibilityState.busy` (Starting). A disabled nsh-shadcn Button reports only that it is
    disabled, so Stopping is announced by its text. The screen reader names stay the commands' names ("Start
    Capture", "Stop Capture", "Instant Capture"), so the menu, the hint and the button agree.
  - Disabled buttons use shadcn's 50% opacity over the same variant, so they keep their meaning.
  - `src/ui` `Button` gained `busy` and `hint`. No new colour token was needed: primary, secondary and
    destructive are NSH's default theme tokens.
- **Toolbar order** (the user said placement need not follow PXTOOL): eye, Device, Work mode, Sample rate, Buffer,
  Mode | Start, Instant | File | View. The eye stays leftmost, as the user asked. The run buttons come right after
  the settings they use, so the toolbar reads left to right as configure, then run. They are the first labelled
  buttons, so the bar's one primary action is easy to find, and they stay put when the window narrows (File and
  View fold into More first). PXTOOL's right-aligned Start/Instant would need a spacer that `ui/Toolbar` does not
  have. At the left end of the toolbar they would sit far from the settings they run with.
- **Toolbar captions** are `text-xs uppercase text-muted-foreground`, PXTOOL's
  `device_bar_label` look. Chinese is not transformed.

#### Open points decided

1. **Icon drawing (AGENTS.md icon rule).** Lucide glyphs from `nsh-icon-lucide`, listed in `src/ui/icons.ts`
   (`arrow-up-to-line`, `arrow-down-to-line`, `arrow-up-down`, `eye`, `eye-off` added) and drawn through `Icon`.
   They sit inside a new `src/ui` `IconToggle`: nsh/base `Toggle` with the toolbar toggle's classes, in two looks,
   `accent` (toolbar) and `primary` (the header's set condition, PXTOOL's blue fill). Drawing step lines out of
   bordered Views would be an app-made icon set, which the rule excludes.
2. **Where the eye state lives.** PXTOOL keeps it in the view and saves it in the app config
   (`View::set_triggers_visible` → `AppConfig::appOptions.triggersVisible`, `SaveApp()`; default `true`,
   appconfig.cpp:129). It belongs to the app, not to a session, a device or a session file, and the core never
   reads it. AGENTS.md's state-ownership rule covers device, session, capture, traces, viewport and cursors. This
   is a view preference like the row heights (`rows.ts`), so it is TSX state in `Storage`
   (`src/waveform/headers.ts`, key `waveform.triggersVisible`). No bridge call is needed.

#### Motion inventory (written before the code)

| Change | Motion | Reduced motion |
|---|---|---|
| Header trigger toggle hover | `accent` wash, `instant` (`motionClass.wash`) | Instant |
| Header trigger toggle press | Scale 0.95 on the soft settle, `fast` (`pressClass.icon`) | No scale |
| Header trigger toggle set / cleared | `primary` fill fades in or out, `fast` (`motionClass.press` covers colours) | Instant |
| Same condition set from the Trigger panel | The header toggle's fill fades the same way (it reads the same Rust pattern) | Instant |
| Eye toggle on/off | `accent` fill fades, `fast`; glyph `eye` ↔ `eye-off` replaced in place | Instant |
| Header column collapse / expand | No motion: the width changes in one frame with the waveform (an animated width would re-lay out the renderer every frame) | Same |
| Instant ↔ Stop Instant glyph and label | Replaced in place, as Start ↔ Stop | Instant |
| Instant appearing / leaving with the work mode (analog) | No motion: it follows a mode switch that re-lays the whole toolbar | Same |
| Toolbar captions | Static | Same |
| Device Select | nsh-shadcn Select popup, as the other Selects | NSH skips it |
| Start (primary) → Starting (spinner) → Stop (destructive) → Stopping (spinner, disabled) → Start | Fill and text colours cross-fade, `fast` (`motionClass.press`); label and glyph replaced in place; the spinner turns while starting or stopping | Colours change at once; the spinner's turn is shadcn's, which NSH stops under reduced motion |
| Instant (secondary) ↔ Stop instant (destructive) | Same cross-fade, `fast` | Instant |
| Capture buttons disabled ↔ enabled | Opacity 50% ↔ 100%, `fast` | Instant |
| Capture button press | Scale 0.97 on the soft settle, `fast` (`pressClass.button`) | No scale |

#### Edits outside the owned files (allowed by the orchestrator, check at merge)

- `src/shell/Shell.tsx`: the toolbar groups are now Sampling first (eye leftmost), then Capture
  (`CaptureButtons`: Start/Stop and Instant over `capture.toggle` and `capture.instant`), then File and View.
- `src/features/waveform/WaveformPanel.tsx`: the horizontal scroll bar's spacer is `traceHeaderWidth(...)` wide
  instead of a fixed `w-40`.
- `src/ui/`: `IconToggle`, and `busy` and `hint` on `Button` (Button.tsx; `IconToggle` is exported from
  index.ts, and both are shown in the Gallery's Buttons section). Five icons were added to icons.ts.
- `src/i18n/en.ts`, `src/i18n/zh-CN.ts`: new keys appended.

#### Requests (files this workflow does not own)

- `docs/parity-matrix.md` row 11: done (toolbar button, label follows the mode).
- `DESIGN.md` line 60: replace with the reversal note above.

#### Behaviour changes other tests see

- The Mode (collect mode) Select is hidden outside logic mode and for a file, as PXTOOL hides MODE. Capture.test's
  DSO lock check now looks at the Sample depth Select and checks that Capture mode is absent.
- The header column is 248pt wide with trigger toggles, 184pt without them (DSO, analog) and 36pt collapsed. Before
  this change it was always 160pt.
- Every header row ends in a badge (the index, `D`, `M`).

#### Tests

- `src/waveform/TraceHeaders.test.tsx`: the five toggles set, replace and clear the channel's condition, and the
  Trigger panel shows the same condition both ways (a); a decoder's header shows its name, "0,1" for I²C and a `D`
  badge, and the badge stays when collapsed (b); the eye collapses the column to its badges, is stored, and is
  read back at start (c). There are also unit checks of `channelList` / `decoderChannels` / `parseVisible`.
- `src/features/capture/Capture.test.tsx`: each caption sits left of its Select on the same line, the eye comes
  first, the Chinese captions are 设备 / 采样率 / 缓存 / 模式, and File and View still fit at 1280pt (d). Instant
  runs a capture, reads Single in DSO and is absent in analog (e). Start/Stop changes look while a DSO capture
  runs, and Instant waits during a normal capture.
- `src/features/capture/CaptureButtons.test.tsx` (fixture with a set capture state, because the demo's captures end
  too fast to be seen running): primary Start, busy Starting that can still stop, destructive Stop, disabled
  Stopping, secondary Instant, the Stop of an instant capture with Start waiting, Single in DSO, none in analog.

### Demo decoders and Decoders panel (p6-demo-decoders)

Working notes of the p6-demo-decoders workflow: what PXTOOL (`../DSView/PXTOOL`) does, what PXStudio does
instead, and what is left. DESIGN.md and docs/parity-matrix.md belong to another workflow while this one runs;
the orchestrator folds these notes into them.

#### Demo decoders

PXTOOL's `MainWindow::load_demo_decoder_config(pattern)` (`pv/mainwindow.cpp:3987`) opens
`<AppData>/demo/logic/<pattern>.demo`, hands its `decoders` entry to `StoreSession::load_decoders`
(`pv/storesession.cpp:1738`) and sets the channels' view order from the `session` entry
(`load_channel_view_indexs`). The `protocol` pattern brings `1:I²C` (sda 0, scl 1) with a stacked 24xx EEPROM,
`1:UART` (rx 5), `1:SPI` (clk 12, cs 13, miso 15, mosi 14) and `CAN-FD` (can_rx 9).

PXStudio does the same in the bridge: `load_demo_decoders()` in `ext/pxstudio-core/cpp/bridge.cpp` reads
`<resources>/demo/logic/<pattern>.demo` and goes through `load_decoder_array`, like `open_file`. The Rust and
TS APIs did not change: the decoders appear in `decoders()`.

#### When PXTOOL loads them

| # | Message / caller | When it fires | What runs for the demo |
|---|---|---|---|
| a | `DSV_MSG_CURRENT_DEVICE_CHANGED` (`mainwindow.cpp:3694-3705`), from `SigSession::set_device` | startup default device, device selection, a new tab on the demo, detach fallback to the demo (never on a tab switch) | logic mode: `del_all_protocol()`, `auto_set_max_scale()`, load unless `"random"` |
| b | `DSV_MSG_DEVICE_MODE_CHANGED` (`:3746-3757`), from `SigSession::switch_work_mode` | work-mode switch | `del_all_protocol()` in every mode; logic and not random: `update()`, load |
| c | `DSV_MSG_DEMO_OPERATION_MODE_CHNAGED` / `DSV_MSG_END_DEVICE_OPTIONS` (`:3869-3907`) | collect-mode change in the sampling bar (Single → `protocol`, Repeat/Loop → `random`) / Device Options dialog closed | only when the pattern differs from the last one: rebuild the channels, `del_all_protocol()`; unless random: collect mode Single, load, and for END_DEVICE_OPTIONS only `start_capture(false)` |
| d | File > Default (`filebar.cpp:268`) | Default | `del_all_protocol()`, then the demo has no default file: no reload |
| e | File > Load (`load_config_from_json`) | session configuration | the pattern is set without the broadcast: the file's decoders only |
| f | File device (`:3669-3693`) | a `.dsl` opened | the file's `decoders` entry |

#### Parity

| PXTOOL function | Status | PXStudio | Note |
|---|---|---|---|
| `load_demo_decoder_config`: `demo/logic/<pattern>.demo` `decoders` → `StoreSession::load_decoders` | done | `load_demo_decoders()` → `load_decoder_array` (`bridge.cpp`) | `<resources>/demo/logic` |
| Device changed (startup, device selection, new demo tab): demo, logic, not random | done | `slot_message` on `DSV_MSG_CURRENT_DEVICE_CHANGED` | core `set_device` clears decoders first |
| Mode changed: decoders go in every mode; back in logic the demo's load | done | `set_work_mode` | |
| Pattern changed (only when different): decoders go; not random: Single, load | done | `set_demo_pattern` (Device panel) | the pattern it has: nothing runs (channels, data and decoders stay) |
| END_DEVICE_OPTIONS auto `start_capture(false)` | not done | – | open point: no dialog close in PXStudio |
| Collect mode flips the demo pattern (Single → protocol, Repeat/Loop → random) | done (P6 demo parity) | `set_collect_mode` → `apply_demo_pattern` | see "P6 demo parity" |
| Default on the demo | done (unchanged) | `default_config` removes decoders | |
| Session config Load: the file's decoders only | done | `apply_device_options` uses the internal `switch_demo_pattern` | |
| File open: the file's `decoders` | done (unchanged) | `open_file` | |
| Tab switch: no reload | done (unchanged) | `activate_slot` | |
| Legacy ids `1:i2c`, `1:uart`, `1:spi`, `eeprom24xx`, `can-fd` → C ports | done (core) | `resolve_decoder_id` (`can-fd` → `can_fd_c` new) | |
| Channels, options, stacked decoders with options, label | done (core) | `load_decoders`; DSView `rxtx` → `uart_c` `rx` (new, `legacy_channel_id`) | options the C port lacks (`frame`, `parity_check`, `anno_startstop`, `num_*`) are ignored |
| Decoder `show` and row `show` flags | done (core, new) | saved-id keys matched by row title (`key_with_saved_id`) | rows whose title differs in the C port (`Address/Data` vs `Address/data`) keep their default (shown) |
| `view_index` of decoders and channels, `update_all_trace_postion` | needs core | values stored in the core (and saved); lanes not ordered | see below |

#### Trace order from `view_index` (decision: recorded, not built)

**Decision (user, P6):** keep PXStudio's lane order (channels by index, then math, then every decoder's rows). The `view_index` order and drag reorder below are not planned for now.

Evidence: the core stores the order (`model/trace.h:70-71` `get/set_view_index`; `storesession.cpp` sets a
decoder's on load and saves it; the bridge restores a channel's from a `.dsc` and saves it; `sigsession.cpp`
renumbers channels in `init_signals`). Nothing reads it for display: `TraceRaw` and `DecoderRaw` (`ffi.rs`) carry
no view index, no bridge call reorders traces, and `layoutLanes` (`src/waveform/lanes.ts`) puts enabled traces in
index order, then the math lane, then every decoder's rows.

PXStudio applies the `view_index` values to the core only, as `load_channel_view_indexs` does, so a stored `.dsc`
keeps PXTOOL's order. Building the order needs:

- the bridge: `TraceRaw.view_index`, `DecoderRaw.view_index` and a reorder call;
- the Rust model fields;
- `layoutLanes` merging traces, the math lane and decoder lanes by view index;
- renumbering decoders together with channels (PXTOOL `View::update_all_trace_postion`);
- drag reorder in `src/waveform/TraceHeaders.tsx` (p6-header-toolbar's file).

#### Open points

- No automatic `start_capture(false)` after a pattern change (PXTOOL does it only when the Device Options dialog
  closes; PXStudio's pattern Select applies at once and has no dialog close).
- The collect-mode → pattern flip is done (see "P6 demo parity").

#### Decoders panel
PXTOOL's decode dock (`pv/dock/protocoldock.cpp`, `protocolitemlayer.cpp`) and its options dialog
(`pv/dialogs/decoderoptionsdlg.cpp`, `pv/widgets/decodergroupbox.cpp`), against the Decoders panel
(`DecodersPanel.tsx`) and the Protocol panel (`ProtocolPanel.tsx`).
#### Parity
| PXTOOL function | Status | PXStudio | Note |
|---|---|---|---|
| Add decoder (+, keyword list, Both/C/Py filter) | redesigned (existing) | Command popover | no Python |
| Remove all with confirmation | done (existing) | | |
| Item gear / delete | redesigned (existing) | card settings and trash buttons | |
| Item format combo | redesigned (existing) | Protocol panel's Number format, shown when it changes text | |
| Item progress `NN%` green/red | redesigned (existing) | state badge and progress bar | |
| `Out of Memory` on the item | done (new) | card error line from `DecoderState.outOfMemory` | **Update (P6 demo parity):** a flag, worded by `t("decoder.outOfMemory")` (内存不足), no longer the bridge's English |
| Item label = top-of-stack name | redesigned | card title = decoder label (`1:I²C`), layers listed under it | the stack reads bottom-up |
| Channels only in the dialog | redesigned (new) | channel line on the card (`decoder:<id>:channels`) | the user asked to see the decoder's info |
| Options dialog: root channels and options | redesigned (existing) | inline editor | |
| Options of stacked layers (`DecoderGroupBox`) | done (new) | layer settings on the card, `Session.updateStackedDecoder` | |
| Layer show/hide eye, per-row show/hide eyes (gshow) | redesigned (new) | Rows popover on the card: a Switch per layer, a Checkbox per row, applied at once | visibility is a view setting, not a decoder setting |
| Decode range from cursors | done (existing) | | |
| Translate parameter names | not done | | row 70 |
| Waveform rows: shown gshow rows with annotations; hidden layer = "Unshown" row | done (new) | lanes from `DecoderState.lanes` | hidden layer lane is empty, no text |
| Protocol table, decoder chooser, lshow rows (`ProtocolList`) | redesigned (existing) | Protocol panel decoder Select and row filter | |
| Table click → show region | done (existing) | | no mark index |
| Nav: jump to the row at the view's left edge | done (new) | Protocol panel Locate button (`protocol:locate`) | the view does not move |
| Search prev/next with count; export | done (existing) | | |
| Map zoom (fixed / fit) | not done | | row 76 |
#### Redesigns and why
- Channel line: PXTOOL shows a decoder's channels only inside its options dialog. The card lists them under its
  title (`SDA → 0 · SDA`, in the decoder's channel order), so what a decoder reads is visible without opening
  anything; the user asked for the decoder's information in the panel.
- Rows popover instead of eye buttons in the options dialog: showing a row is a view setting that applies at once,
  so it does not belong in a dialog with Apply. A `list-filter` button on the card opens a popover with a section
  per layer (a Switch for the layer, a Checkbox per waveform row with its annotation count). A hidden layer's rows
  are disabled, as PXTOOL draws a hidden layer as one row whatever its rows' flags are. There is no `eye` icon in
  `src/ui/icons.ts` (owned by the other workflow), and a switch and checkboxes say on/off more plainly than eyes.
  Its trigger is a `DropdownMenuTrigger` drawn like the card's icon buttons, as every popover trigger in the app is.
- Stacked layer settings: PXTOOL stacks one `DecoderGroupBox` per layer in the dialog. Each layer row on the card
  has its own settings button that opens the same inline editor as the decoder's, under that row, with Cancel and
  Apply. One editor is open per card: opening a layer's closes the decoder's and the other way round; while a
  required channel is missing the decoder's editor stays open and the layer buttons are off.
- Locate: PXTOOL's nav button scrolls the protocol table to the row at the view's left edge. Locate selects the
  first annotation that starts at or after the left edge (in the list's order: time for All rows, the row's own
  order for one row) and scrolls the table to it; it does not move the waveform (`DataTable.select` does not call
  `onSelectionChange`, so the row's show-region does not run).
#### Motion inventory
| What moves | Motion |
|---|---|
| Rows popover opens and closes | nsh-shadcn's popup transition; NSH skips it with reduced motion |
| Switch and Checkbox toggles | the controls' own state transitions |
| Lanes appearing and disappearing on the waveform | none: the lanes relayout at once |
| Layer settings editor appears and leaves | in place, no height animation |
| Locate | the table scrolls at once and the selection fills without animation |
| Channel line text | replaced without animation |
#### Requests for the orchestrator

- `src/shell/RemoveDecoders.test.tsx` moved to `src/features/decoder/RemoveDecoders.test.tsx` and rewritten for
  the demo's four starting decoders. Its old header said it lived in `src/shell` only because the decoder folder
  was not editable then. This is the only `src/shell` change of this workflow.
- FEAT-002 makes small planned edits to `src/waveform/lanes.ts` (`shownRows` reads the decoders' waveform lanes)
  and to the `DecoderState` stand-in of `src/waveform/TraceHeaders.test.tsx`.
- Tests elsewhere that assumed the demo starts without decoders may need the same fix as the Rust tests
  (remove the demo's decoders first); a failing one in a file this workflow does not own is listed here.
- Integration run (`nsh test`, all files), iteration 1: `src/shell/Shell.test.tsx` aborted with `Assertion failed:
  (list_empty(&rt->gc_obj_list)), function JS_FreeRuntime, file quickjs.c` and reported 0 tests. Fixed in
  iteration 2 without touching `src/shell`: the cause is the Protocol panel (mounted at startup, now with the demo's
  decoders) reading signals in its `DataTable`'s `onVisibleRowsChange`. nsh/base's DataTable calls that handler from
  inside its own reactive effect (`data_table/controller.rs` `report`); any signal read there (even `untracked`, even
  a module signal) leaves a JS object alive when the window is closed right after, and QuickJS asserts when the
  engine is freed. Bisection: no decoders in the store, no `DataTable`, no `onVisibleRowsChange`, or a handler that
  reads no signal all pass; `() => { page(); }` alone aborts; the same read in a `queueMicrotask` passes. The panel
  now does its page check in a microtask after the report (`ProtocolPanel.tsx` `follow`). The engine bug itself is
  in nsh 0.10 (nsh-base DataTable / nsh-js), worth reporting upstream; `src/shell/Shell.test.tsx` needs no change.
- `src/features/waveform/EdgeNav.test.tsx` failed once in three full runs of iteration 1 (it passes alone): after the
  second capture the waveform still showed the old "Search hit at sample …". `src/features/search/state.ts` counted a
  capture only when a reader saw `core.running()` true; under the full run's load the app could read the capture
  only after it stopped. Fixed in iteration 2: the core counts the captures it starts (`CaptureStatus.captures`, from
  `DSV_MSG_START_COLLECT_WORK_PREV` per session) and the search scope uses that count.

## P6 demo parity: collect mode, demo driver, decoder errors, Select and Buffer labels

Workflow `p6-demo-parity`. Reference: `DSView/PXTOOL/pv/toolbars/samplingbar.cpp`, `pv/mainwindow.cpp`,
`pv/dock/protocoldock.cpp`, `pv/dock/triggerdock.cpp`, `DSView/libsigrok/hardware/demo/*`, `libsigrok/device_source.c`.

### Parity

| PXTOOL function | What it does | PXStudio | Status |
|---|---|---|---|
| `SamplingBar::on_mode_changed` (samplingbar.cpp:1518-1555) | On the demo, Single sets `SR_CONF_PATTERN_MODE` `protocol`, Repeat and Loop `random`, then broadcasts `DSV_MSG_DEMO_OPERATION_MODE_CHNAGED`. The combo is shown in logic mode only and fires only for another mode | The bridge's `set_collect_mode`: when the mode changes on the demo in logic mode, it calls `apply_demo_pattern("protocol" / "random")`. It is in the core because PXTOOL ties it to the core message and the pattern, channels and decoders are core state | done |
| `MainWindow` `DSV_MSG_DEMO_OPERATION_MODE_CHNAGED` / `DSV_MSG_END_DEVICE_OPTIONS` (mainwindow.cpp:3868-3907) | Only when the pattern differs from the last one: rebuild the channels, `del_all_protocol()`; unless random, collect mode Single and `load_demo_decoder_config` | `apply_demo_pattern`, shared by the collect mode and the Device panel's pattern Select (`set_demo_pattern`). The same pattern changes nothing | done |
| Pattern chosen in the Device Options dialog afterwards (`DSV_MSG_END_DEVICE_OPTIONS`) | A protocol pattern sets collect mode Single and loads its decoders; random keeps the collect mode; then `start_capture(false)` | The pattern Select applies the same rules at once | done; no auto start (redesigned: the Select has no dialog close, see the P6 open points) |
| `ProtocolDock` `tr("Out of Memory")` (protocoldock.cpp:505) | The item shows the translated text | `DecoderState.outOfMemory` (bridge flag from `DecoderStack::out_of_memory()`); the card's error line is `t("decoder.outOfMemory")`: "Out of memory" / 内存不足. `error` keeps the decoder's own message | done |
| `DecoderLane.shown` | – | Documented as the row's own show flag (gshow); the layer's flag and the annotation count apply when it is drawn (`shownRows`, `render_decode_spans`) | done (doc) |
| Demo driver (`libsigrok/hardware/demo/demo.c`, `demo.h`) | No `SR_CONF_VTH`, no `SR_CONF_CLOCK_EDGE`; `SR_CONF_HAVE_ADVANCED_TRIGGER` answered in `config_get` (demo.c:998) but not in `hwoptions`, so `ds_device_supports_capability` (device_source.c:105) says no | Both files are byte-identical to DSView's again (their header is already DSView's). The demo lists `PATTERN_MODE` and `MAX_HEIGHT` only and has the simple trigger only | done |
| Sample depth combo (`update_sample_count_selector`) | Durations at the current rate (`samples / samplerate`) | Sample counts in steps of 1024 with the duration in muted text on each row | redesigned (below) |

### Redesigns

| PXTOOL UI | Redesign | Reason |
|---|---|---|
| The Buffer combo lists durations (`1 ms`, `10 ms`, …) | Each row is the depth in samples, K/M/G in steps of 1024 (`128K`, `1M`, `16M`; up to 3 significant digits otherwise, `1.91M`), then the duration at the current rate in muted text (`128K · 5.243 ms`, the Measure panel's time format). The closed Select shows the depth only | The core stores a count, and the list stays the same when the rate changes; the duration answers PXTOOL's question on the same row. `128K · 5.243 ms` needs about 150pt; the Buffer Select is 96pt so that File and View fit at 1280pt, so the closed form is the compact depth |
| Combo text clipped by Qt's elision | `src/ui` `Select`: the title shrinks and is cut short with one line, the chevron keeps its size, so it always sits inside the box (the Device Select drew "Demo Device" and its chevron past its border) | The fix is in the shared control, so every Select gets it |
| A fixed-width Device combo | The toolbar's Device Select is as wide as the device's name (`w-fit min-w-28 max-w-56`); only a name past 224pt is cut short | "Demo D…" hid the open device's name; the name is what the control is for. Work mode stays 128pt so File and View still fit at 1280pt |

### Motion inventory

| Change | Motion | Reduced motion |
|---|---|---|
| Collect mode changes the demo pattern | No motion: the traces and decoder lanes are rebuilt in one frame, as any pattern change | Same |
| Buffer rows with a duration | Static text in the existing Select popup (its presence motion is unchanged) | NSH skips the popup's motion |
| A long Select title cut short | Static | Same |
| Out of memory line on a decoder card | Appears in place, as the error line did | Same |

### Coverage gap (decided: PXTOOL parity over demo coverage)

With the demo's `SR_CONF_HAVE_ADVANCED_TRIGGER` listing removed, no device the tests can open has the advanced or
serial trigger. What is still tested:
- `ext/pxstudio-core/tests/trigger.rs`: the demo reports `advanced: false`; an advanced or serial trigger is refused
  with `configNotSupported` and leaves the simple trigger as it was. A two-stage advanced trigger is still read back
  from a `.dsl` (the test writes it into a saved file's `pxstudioTrigger` entry).
- `core/tests/test_sr_demo.c`: the demo does not report the advanced-trigger capability.
- `src/features/trigger/Trigger.test.tsx`: the Advanced and Serial tabs are disabled with "This device has the simple
  trigger only.", and the core refuses both modes.
- `src/features/trigger/AdvancedTrigger.test.tsx`: the Advanced and Serial forms on a fixture with the capability
  (stages, patterns A/B, Not, Or/And, count, contiguous, serial flags, data channel, value, hex, bits).

Not tested in CI: the bridge's validation of stages and serial fields (`apply_logic_trigger`) and libsigrok's
`ds_trigger_*` stage and serial paths. They are on the hardware checklist (`docs/hardware-verification.md` L4a-L4d).

The number and bool Device options lost their demo stand-ins too: the controls are tested on a fixture
(`src/features/capture/Options.test.tsx`), the Rust test covers the demo's real choice (`max_height`), and the
number/bool set path in the bridge is on the hardware checklist (G3).

## Log panel shows the log file; channel names

Redesign note: PXTOOL's log dock showed only the messages meant for the user, so a device that opened (or failed to) left
the panel empty while the log file had the whole story. The panel now shows the file's records. Decisions D1 to D8
(D9 onward are the channel names):

- **D1 Source of rows.** The core's structured logger (`ext/pxstudio-core/src/log/`), the same records the file gets.
  The panel no longer reads `core.messages()`.
- **D2 Startup records are shown.** The pump's first read takes the whole in-memory ring (this start's records, with
  the `app/start` header): the file has them, and the device opened at startup is what the user wants to see.
- **D3 Batching.** Ring records get a monotonic `seq`. The pump polls `log::since(seq)` every 200 ms (one atomic compare
  when idle) and writes one `global::<Vec<LogLine>>` signal per batch (newest 2000 lines), so a burst or a Detail flood
  costs one update per 200 ms. The log call stays lock-only (it runs inside core callbacks); no waker or channel.
- **D4 Bounded.** The ring keeps 5000, the signal and `log.ts` `capacity` 2000. Clear in the panel hides the lines up
  to the current `seq` in the UI only (file and ring untouched; the file has its own "Clear file").
- **D5 Messages still appear.** `pump::log_message` also records through `log::notice(level, text)` (source `app`,
  module `message`), which ignores the xlog level so a user-facing message never vanishes when the file level is None.
  `App.messages()` stays exported; `log.ts` stops reading it.
- **D6 Levels.** Error, warning, info, debug, detail. The default filter is `detail` (everything the core logged; the
  core's level already limits it). A saved `info`, `warning` or `error` in `pxstudio.log.v1` is still honored.
- **D7 No source/module dropdown.** The search matches msg, source, module, `source/module` and field values (`ui/ops`
  and `dslogic` work), also in Exact mode. Columns: Time, Level, Source (`source/module`), Message (msg followed by
  `key=value` for the extra fields, e.g. `set_device_option ok=true option=stream value=true`). No new motion.
- **D8 Tests.** Test-runner log files stay in `$TMPDIR/pxstudio-test-logs`, cargo tests in `target/test-logs`. The MCP
  log tools keep using `recent()` and the file query; `seq` is internal to the ring (`last_seq()`, `since()`).
  `Log.test.tsx` uses synthetic lines; `LogReal.test.tsx` is its own file (one core per test process) and reads the
  real core's records.

Channel names. Redesign note: PXTOOL keeps one name per channel, set by the user or by a file, and the demo's pattern
files name its channels after their signals; a decoder never renames a channel. On a real device the Device panel then
showed a name left from an earlier device or pattern. Decisions D9 to D16:
- **D9 Stale list.** Reproduced with `ext/pxstudio-core/tests/channel_names.rs` and the Capture.test.tsx device-switch
  test: the count and the list follow a device switch and an option change (the events were complete). The stale part
  was the name: `bridge.cpp traces()` read the Signal's name, which survives a switch, and the field was an
  uncontrolled `Input` with `defaultValue`. `pump::refresh` now also reads the traces when the decoders are dirty
  (`d.traces || d.decoders`), because the automatic names follow the decoders.
- **D10 Name model in the core.** Each session `Slot` in `bridge.cpp` has `typed_names` (channel index to the name the
  user typed or a file gave, when it differs from the driver's) and `driver_names` (the driver's name before it was
  typed over). The base name is the typed name, else the driver's `sr_channel->name`; the Signal and the driver
  channel always carry the base name. `TraceInfo.name` is the typed name, else `<protocol> <decoder channel name>`
  when a decoder reads the channel, else the driver's. `TraceInfo` has `baseName` and `custom` (typed). The MCP
  channel shape carries `base_name` and `custom` as well.
- **D11 Several decoders.** The oldest decoder in the session's order that reads the channel names it; stacked layers
  read no channels. The protocol is the root decoder's name without the core's implementation tag (`I²C(C)` reads
  `I²C`), with the decoder channel's name: `I²C SDA`, `UART RX`. A decoder takes its channels when it first decodes
  (the core commits bindings on decode), so before a capture the name stays the base name.
- **D12 Device change.** `open_device` gives the old driver its own names back and drops the typed names before
  switching; `DSV_MSG_CURRENT_DEVICE_CHANGED` clears them for any other switch. Names never carry over. Each session
  slot keeps its own map. A pattern, mode or option change on the same device keeps the typed names.
- **D13 Saved files.** `.dsc` and `.dsl` write the base name, never the automatic one, so files stay byte-compatible
  with PXTOOL. On load, a name that differs from the driver's is typed; an empty name or the driver's own clears it.
  Restore Default clears every typed name.
- **D14 Back to automatic.** Clearing the field and pressing Enter (or leaving it) sends `setTrace(index, {name: ""})`,
  which removes the typed name. No extra button.
- **D15 The field.** The Device panel's name `Input` is controlled: its value is the typed name only (empty when none),
  the placeholder is the name in use. A local draft holds the text while the user types and is committed on Enter or
  blur, so the field is always current after a switch. No new motion.
- **D16 Decoder suggestion.** `spec.ts initialDraft` matches by `baseName`, so a channel shown as `I²C SDA` still
  matches SDA. The demo's SDA and SCL are the driver's channel names (the demo pattern names them in libsigrok), so
  they are base names, not typed and not automatic, and the new-decoder dialog still suggests them. The card line and
  the editor's channel options show `index · name` with the name in use: `SCL → 1 · I²C SCL, SDA → 0 · I²C SDA`.
