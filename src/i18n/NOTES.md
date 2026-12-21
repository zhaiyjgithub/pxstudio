# i18n: notes
## How it works
- `src/i18n/index.ts` is the one place text comes from: `t(key, params?)` wraps `nsh/i18n`'s `t`, with the keys of `en.ts` as its type (a key that is not there does not compile). `addTranslations({ en, "zh-CN": zhCN })` registers the resources when the module loads, so `t` also works at the top level of a module.
- `en.ts` is the source (`as const`); `zh-CN.ts` is `Record<keyof typeof en, string>`, so `nsh check` fails when a text has no Chinese. Keys are `area.what` (`settings.title`, `trigger.conditionOf`) and `%{name}` is filled from the params. No key may be another key followed by a dot (nsh nests the dictionary by dots): `files.save` and `files.task.save.running` are fine, `files.save` and `files.save.running` are not.
- Resources are TypeScript modules, not `locales/` files. The two are equivalent for `t`; `locales/` would also type the keys from `.nsh/types/nsh/translations.d.ts` and warn on missing keys, but the app needs the key type in its own modules (`keyOf`, `TextKey`) and the design doc (6.5) names `addTranslations`.
- A text that is shown must be read where it is shown. A module-level `const items = [{ title: t(...) }]` is read once; use a function (`items()`), a getter (`Command.label`, `PanelSpec.title`) or an expression in the JSX.
- Dynamic keys (`panel.${id}`, `command.${id}`, `appearance.${id}`, `collect.${mode}`, `files.task.${kind}.${phase}`) go through `keyOf`; their keys are all in `en.ts`.
## The language
- `language.ts`: `system | en | zh-CN`, saved in `Storage` as `pxstudio.language.v1` (absent means system). `loadLanguage()` runs in the shell's `prefs` resource before the first frame; `setLanguage()` applies (`setLocale`) and saves. `system` calls `setLocale(null)`: nsh shows the first of the user's preferred languages the app has text for, else English.
- Settings > General > Language lists System, English and 简体中文 (each language in its own name). The choice applies at once, as the appearance does.
## Tests
- The default is `system`. The headless runner's user language is English, so every existing test that matches English text keeps passing without pinning anything.
- A test of another language sets it through the saved choice (`storage: { "pxstudio.language.v1": "zh-CN" }` in `open`) or through Settings (`id:language:zh-CN`). The Settings fixture calls `loadLanguage()` at start, so each window starts from its own storage and a language chosen by one test does not leak into the next.
## Routed
`src/shell/**` (menu, commands, panel titles, toolbar, status bar, title bar), `src/ui/**` (the app-owned labels: More, Resize, Hex color, Color, No rows; the Gallery is a development page and is not routed), `src/store/core.ts` (the no-channels toast) and the features measure, files, decoder (panel, editor, protocol list, export), search, settings, trigger (logic and DSO forms), capture (controls, device panel, repeat interval), postproc, log, mcp and about. Accessibility labels are routed with their visible text. Native dialog titles and filters (open and save) are routed.
## Not routed (by design)
- Text from the core and the decoders: message texts (`core.messages()`, toasts of failures, `messageOf(e)`), device option names and choices, decoder names, channel and option descriptions, annotation rows and texts, export format names and options. The core writes them in English. PXTOOL translates decoder strings with `lang/*/dec/*.json`; that needs the core to send ids (request below).
- Units and numbers (`MHz`, `µs`, `1,024`): `formatRate`, `formatTime`, `formatCount` write the same everywhere. The Intl-based formatting of numbers by region is a later pass.
- Search notes (`No later match.`) and the log's entries are kept as the string they had when they were made; they do not change with the language afterwards.
- The GPL text in About stays English (the license text of record); the paragraphs around it are translated.
- Test fixtures' own debug lines (`Appearance: dark`, `Fit keys: F10`).
## To route after the merge (outside this branch's files)
- `src/features/waveform/**`: the waveform panel, trace headers and their context menu, lane labels (`src/waveform/lanes.ts`, `Session` status text).
- `src/features/dso/**`: the Scope panel (channel config, measurements table `MeasureTable.tsx`, math), `formatTimebase` in `dso/format.ts` (units only), `measureSpecs[k].title`.
- `src/features/math/**` and whatever the parallel workflow adds.
- Each routed string needs its key in `en.ts` and `zh-CN.ts`; run `node scripts/i18n-glossary.mjs --check` to see which keys have a PXTOOL id.
## zh-TW
Not offered. The converter (`scripts/i18n-glossary.mjs`) turns PXTOOL's `lang/tw` into `src/i18n/glossary/zh-TW.json` (843 ids incl. decoders), but only 67 of the app's 452 keys map to a PXTOOL id (the app's dialogs are redesigned), so a zh-TW resource built from it would be mostly English. Writing zh-TW from zh-CN by character conversion is not accepted for UI text (the terms differ: 文件/檔案, 软件/軟體, 信息/資訊). Open: a zh-TW pass by a native writer, with the glossary as the seed; add `"zh-TW": zhTW` in `index.ts` and a `Language` value.
## Glossary
`node scripts/i18n-glossary.mjs [DSView/lang] [--check]` (Node 22.6+; chosen over Python because the repo's tooling is TypeScript/JS and AGENTS.md keeps Python out) writes `src/i18n/glossary/{en,zh-CN,zh-TW}.json` (PXTOOL id to text, Qt `&` mnemonics removed), and `pxtool-ids.json` (app key to PXTOOL id where the English text is the same). `--check` lists each mapped key with the app's Chinese and PXTOOL's. A difference is a decision, not an error: PXTOOL's "Capture" (IDS_TOOLBAR_FILE_CAPTURE) is a screenshot, and its themes are 清新/暗黑, where the app says 采集 and 浅色/深色. `languages/*.ts` (Qt) are not converted: their strings are Qt widget texts of the old UI.
## Requests
- Core: send message ids and parameters with `core.messages()` entries (and decoder, option and row ids already exist) so the app can translate them; today the text is final English.
- Orchestrator: after the merge, route the strings listed above and add them to `en.ts` / `zh-CN.ts`.
