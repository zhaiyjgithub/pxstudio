# Decoders: stacking, decode range, number format, time order, keyword search
Parity rows 68, 69, 71, 74, 75 are done; row 70 is recorded as not done (below). The core
side is in `ext/pxstudio-core` (`cpp/bridge.cpp` decoder section, `src/model.rs`,
`tests/decoder_stack.rs`); the UI is `DecodersPanel.tsx`, `DecoderEditor.tsx`,
`ProtocolPanel.tsx`.
## Motion inventory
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
## Redesign
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Stacking: the "protocol" dialog adds a decoder and a second dialog stacks sub decoders with a drop-down of "stack on" | One New decoder card; a decoder that reads another's output (`DecoderInfo.inputs` has no `logic`) shows a "Stack on" Select of the session's decoders that can feed it, in place of channels. Add stays off until one is chosen. | One flow for both kinds; the card only offers parents that pass type checks, so a mismatched stack cannot be made |
| A stacked decoder is a row of the same list, removed with the decoder | The layers sit under the decoder they read, each with its own x. Removing a layer also removes the layers above it (they read its output). | A layer without its input would be an error row |
| Decode range is typed into the options dialog (two sample numbers) | "Decode between cursors" on the card, enabled with two cursors, and "Whole capture" to clear; the range shows on the card in time | The range is chosen on the waveform, never typed; the button says why it is off |
| Number format is a combo on each decoder row of the Decoders dock | A Select in the Protocol list header, shown only when the decoder has annotations the format changes | The format affects the list, so it sits there |
| Keyword search is a combo in the dock with a count label and two arrow buttons | A search field in the Protocol list header with `n / total`, Previous and Next buttons, Enter and Shift+Enter | One line of controls over the list it searches; the keys of a find bar |
| Protocol list lists one row, or the rows one by one | The all-rows view is merged by start sample | A decoder's rows are one conversation; a row-by-row list hides the order |
## Parity (docs/parity-matrix.md)
| Row | What | State here |
| --- | --- | --- |
| 68 | Stacked decoders | done: `DecoderSpec.stackOn`, `DecoderState.stack`, `Session.removeStackedDecoder`; survives `.dsl` save and open (cargo test `decoder_stack`) |
| 69 | Decode range from two cursors | done: `Session.setDecodeRange`, `DecoderState.range`, the card's buttons |
| 70 | Translate parameter names | not done, see open points |
| 71 | Annotation data format | done in the core (`Session.setAnnotationFormat`, `DecoderState.format`, `numeric`) and the list header; see decisions about `numeric` |
| 74 | Time-ordered list across rows | done: `AnnotationQuery.order: "time"`, used by the all-rows view |
| 75 | Annotation keyword search with count and prev/next | done: `Session.searchAnnotations`, the header's field and buttons |
## Decisions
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
## Open points
- **Row 70, translate parameter names, is not done.** Option names and descriptions come from the C decoder definitions (`srd_decoder_option.desc`, with the Chinese gloss that `plainDesc` strips). Translating them needs a per-decoder, per-option table, and the i18n design has static `t()` keys only. A table could live next to the decoders (a generated JSON per decoder id); not started.
- `numeric` reports false while a decoder runs (the annotation table is not read during a decode), so the control appears when the decode ends.
- The number format and the search keyword are not part of a saved session.
- Editing a stacked layer's options is not in the card: remove the layer and add it again with the options. The core reads the options (`DecoderState.stack[].options`).
- Sorting the time index is O(n log n) after every change of a decoder; a decoder with millions of annotations would pause the list for a moment while it is rebuilt.
## Requests (commands and menu, `src/shell/commands.ts`, `menu.ts`)
None. The search keys are local to the field. An optional request for later: a `protocol.find` command (`mod+f` while the Protocol panel is shown) that focuses the search field; the field has no focus API in `src/ui/Input` beyond `inputRef`, which the panel does not publish yet.
