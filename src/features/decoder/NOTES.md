# Decoder: settings (P5 bridge follow-up)

DESIGN.md's open point "Decoders and protocol list" said the core did not report a decoder's channels and options, so the panel kept a JS-side `applied` map and Apply removed and re-added the decoder. That is closed:

- `Session.updateDecoder(instanceId, spec)` changes a decoder's channels and options in place. The instance id and the place in the order stay; the decoder decodes again. Options the spec leaves out keep their value, the channels are replaced by `spec.channels`, `spec.id` is ignored. It fails with `captureInProgress` while capturing, `decoderNotFound` for an unknown id and `invalidRequest` for an option value that does not fit its type.
- `DecoderState.channels` (channel id to trace index; unassigned channels left out) and `DecoderState.options` (option id to value, numbers, booleans and strings; enum values as `DecoderOption.values` lists them) report what the decoder runs with. A decoder restored from a session file reports its saved values.
- The panel keeps no copy of them: the editor starts from `draftOf(info, state, traces)` (`spec.ts`). While a required channel is unassigned, the channels named like the decoder's are suggested for the empty ones, as for a new decoder.

Request for the orchestrator: update the DESIGN.md Decoders section (the `applied` map and the "Apply re-adds" notes are gone; add `updateDecoder`, `DecoderState.channels` and `DecoderState.options` to the bridge surface).

## Motion inventory

Unchanged by this step: the add popover and the inline card (open and close with the shared popover and collapsible tokens), the decoding progress bar (value updates are not animated), no animation on annotation counts.

## Parity with PXTOOL: decoder settings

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
