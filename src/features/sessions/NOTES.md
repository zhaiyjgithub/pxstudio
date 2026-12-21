# Sessions (document tabs)

Several sessions, one per tab, as PXTOOL's session tab bar (parity rows 140, 141,
142, 103). The C++ bridge owns the sessions; Rust's `Session` is the facade of
the active one, so every `core.session()` user and every `Session` accessor
follows the shown tab without changes.

## Motion inventory

| Element | Trigger | Motion | Token | Reduced motion |
| --- | --- | --- | --- | --- |
| A new tab | '+', a file opened, `App.createSession` | fades in (`createMotion({ enter: "fadeIn" })`) | `fast` (180 ms) | appears at once (NSH lands motions at their end) |
| The selected tab's fill | a press, F5/F6, a close that hands over | slides to the newly selected tab (the `Tabs` indicator, moved natively) | NSH's indicator spring | moves at once |
| A closed tab | close button, middle click, Mod+W | leaves at once; the indicator slides to the neighbour | none | same |
| Hover on a tab | pointer | text color wash | `instant` (`motionClass.wash`) | none |
| Close and '+' buttons | press | the icon button's press scale | `fast`, settle (`pressClass.icon`) | no scale |
| The running dot | a capture runs in the tab | breathes (`animate-pulse`) | Tailwind pulse | still (`motion-reduce:animate-none`) |
| Switching session | any of the above | no transition of the panels: the accessors refresh in one batch and the waveform repaints | none | same |

## Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| A tab bar under the toolbar, grouped by device, with "Session N" names | The sessions are document tabs in the title bar, named after their device or file (the file's name for a file) | The title bar already held the one device tab; a tab per session in the same place keeps one strip, and a name says what the tab holds, "Session 2" does not |
| Device groups: one device, several sessions of it | One flat list; a device menu (the chevron) in the shown tab switches that tab's device | The group level only mattered for hardware sharing; the bridge keeps one device per tab and the demo in as many tabs as wanted |
| "+" opens another session of the current device | "+" opens a session on the demo device | A second tab can never hold the hardware the first one has open (see Decisions); the demo is always there, the device menu switches it |
| Open replaces the current session's device, after "Save captured data?" | Open always adds a tab; the question moves to closing a tab that holds an unsaved hardware capture | Opening no longer destroys anything, so nothing needs asking; closing does |
| Close via the tab's x only | x on every tab when there are two or more, middle click (browser convention), Mod+W (requested) | The last tab has no close button instead of a refused click |

## Parity

| Row | What | State here |
| --- | --- | --- |
| 140 | Session tab bar with "+" and per-tab close | done (title-bar document tabs) |
| 141 | Previous / next tab (F5 / F6), close session (Ctrl+W) | functions done (`core.prevSession`, `core.nextSession`, `files.requestCloseSession(core.activeSessionId())`); the commands are requests below |
| 142, 103 | Open file in its own tab | done (`App.openFileInNewTab`, used by Open, recent files and the system's open event) |

## Decisions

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

## `core.session()` users

No user needed a change: they read through the accessors, which `SessionsChanged`
refreshes (`Dirty::all()`), or call the facade, which reaches the active session.
`src/features/files/files.ts` changed beyond the facade only for the per-tab unsaved
flag and for opening in a new tab.

## Requests (commands and menu, `src/shell/commands.ts`, `menu.ts`)

| id | label key | shortcut | calls |
| --- | --- | --- | --- |
| `session.new` | `titlebar.newSession` | `mod+t` | `core.newSession()` |
| `session.close` | `titlebar.closeSession` (with `name` = the active tab's title; or a new key "Close Session") | `mod+w` | `filesOf(core).requestCloseSession(core.activeSessionId()!)`; enabled when `core.sessions().length > 1` |
| `session.prev` (reserved id) | existing | `f5` | `core.prevSession()`; enabled when `core.sessions().length > 1` |
| `session.next` (reserved id) | existing | `f6` | `core.nextSession()`; enabled when `core.sessions().length > 1` |

`file.openInNewTab` is not needed: `file.open` always opens in a new tab. Menu: a
"Session" group (or under File) with New Session, Close Session, Previous, Next.
`src/shell/Shell.tsx` does not own key handling (`bindCommandKeys` in commands.ts does),
so no key handler was added; the TitleBar test drives the exported functions.

## Open points

- `core/libsigrok/session_driver.c` `dev_destroy` should `return SR_OK;` (then file
  devices can leave the list with their tab).
- `files.unsavedDescription` now speaks of closing a session; the Open path no longer
  asks.
- The arrow keys inside the tab list are NSH's `Tabs` behaviour; the headless test could
  not give the tab list the keyboard focus (`Tab` reached no tab in the title bar), so
  keyboard movement is not covered by a test.
- Per-session `received_bytes` is not kept: it restarts from the active session's next
  capture.
