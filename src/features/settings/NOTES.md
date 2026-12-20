# Settings

The Settings dialog (`src/features/settings/`), opened by File > Settings… (`Mod+,`). PXTOOL reference:
`pv/dialogs/applicationpardlg.cpp` (Display options), `shortcutdlg.cpp`, `pv/config/appconfig.h`.

## Motion inventory

| Change | Motion | Reduced motion |
| --- | --- | --- |
| Dialog opening and closing | nsh-shadcn's Dialog (fade and scale) | NSH skips it |
| General / Keyboard tab switch | NSH's Tabs indicator slide | NSH jumps |
| Appearance choice | The theme switches at once (`setColorScheme`); the ToggleGroup's selected fill changes with `motionClass.state` | No transition |
| Shortcut refused | The row shows its message under the field: no motion | Same |
| Filtering the shortcut list | No motion: rows are added and removed | Same |

## Redesigns

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| A "Display options" dialog with OK and Cancel | One dialog whose changes apply and are saved as you make them | Preferences with an immediate effect (appearance) need no commit step; one rule for both tabs. |
| A table whose shortcut cell is edited by double click, with a modal warning on a duplicate | A list of commands, each with a keystroke field (Enter applies) and the refusal shown under the field | No modal for a typo; the refusal says why (not a keystroke, kept by the system, used by another command). |
| Qt style themes (atom, ayu, cards …) | Appearance: System, Light, Dark | The app is themed by the NSH tokens; View > Appearance stays and writes the same key. |
| Shortcuts are F-keys by default (F1 start, F8 zoom in …) | The app's `mod+…` shortcuts stay the defaults; every command can be rebound | PXTOOL's defaults are not adopted: they collide with the platform's (F11, macOS function keys). Reset restores the app's own. |

## Parity

| PXTOOL function | Status | Note |
| --- | --- | --- |
| Appearance / style | redesigned | System, Light, Dark; saved in `pxstudio.appearance.v1` (prefs.ts) as before; View > Appearance stays. |
| Keyboard shortcuts: edit, duplicate warning, reset defaults | done | Per command; saved in `pxstudio.settings.v1` as `{ shortcuts: { [commandId]: keys } }`; `""` is "no shortcut", as PXTOOL's empty cell. Reset one and Reset all. Menu items, toolbar hints and the activity bar follow. |
| Shortcut recording by pressing the keys | not done | NSH has no raw key event for a field; the field takes the keymap's spelling (`mod+shift+k`, `f5`) and shows the platform's label (`⇧⌘K`). |
| Language | not done | The app has no i18n resources (`nsh/i18n`); add the choice when they exist. |
| Font size | not done | The density is fixed by tokens (`src/ui/density.ts`). |
| Profile in bar (`displayProfileInBar`) | not done | The app has no equivalent bar. |
| Quick scroll, abort data (`originalData`), auto scroll to latest data, trigger position in the middle | needs core | Options of the capture and the view in the core; the bridge has no accessor. |
| `warnofMultiTrig`, `signalHeightMultiple`, `triggersVisible`, `transDecoderDlg` | needs core | Same, or owned by the trigger, decoder and waveform features. |
| Log options (`ableSaveLog`, `appendLogMode`, `logLevel`) | needs core | See the Log notes. |
| Window geometry, dock state | done elsewhere | The shell keeps the layout and the sidebar (`prefs.ts`). |

## Open points

- The Settings item is in File on every platform, with `Mod+,`. NSH builds the macOS app menu itself and takes no custom item there; if a later NSH lets the app add one, move it.
- Decision for the orchestrator: whether to adopt PXTOOL's F-key defaults for users coming from PXTOOL; they can set them now in Keyboard.
- Reserved keystrokes (`mod+q`, `alt+f4` …) are refused by a short list in `settings.ts`; the keymap refuses the same ones when binding.
