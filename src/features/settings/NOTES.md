# Settings: notes
## Redesign
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Language is a menu (Help > Language) that applies on restart | A Language row in Settings > General: System, English, 简体中文; it applies at once and is saved | Same as the appearance row: a setting changes what you see when you change it. System follows the operating system. |
## Parity
| Row | Status |
| --- | --- |
| 137 Language | partial: English and 简体中文 and System. 繁體中文 is not offered (see `src/i18n/NOTES.md`). |
| 144 Window menu: Themes, Language | partial: Appearance in View and the Settings rows. |
## Motion inventory: Language row
| Element | Motion |
| --- | --- |
| Language toggle group | The toggle group's own press state. The text of the whole window changes at once, with no transition. |
## Open points
- Keyboard-tab command names follow the language; the shortcut text typed is always the keymap's (`mod+shift+k`).
