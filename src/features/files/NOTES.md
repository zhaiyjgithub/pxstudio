# Files: notes
## Per-format export options (FEAT-003 item 6, parity row 96)
### Verified: already done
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
### What this item added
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
### Motion inventory
None added. The option controls change at once.
### PXTOOL UI | Redesign | Reason
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| A separate input/output options dialog (`inputoutputoptionsdlg`) opened from the export dialog | The options are fields in the Export dialog itself, under the format, shown only for a format that has them | One dialog, no second step; the format's choice and its options sit together |
### Parity
| Row | State |
| --- | --- |
| 96 Per-format options (`sr_output_options_get`) | Done (stale in the matrix): list, edit and send per format; labels translated |
### Open points
- The dialog refuses nothing itself: a fraction in a whole-number option is sent and the core's
  error shows on the task card. A min/step per option would need the core to say so; libsigrok
  gives none.
- A bool option has no dialog-level test: no format in libsigrok has one.
### Needs hardware
None.
