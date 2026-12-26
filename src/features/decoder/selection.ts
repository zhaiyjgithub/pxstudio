// UI state the two decoder panels share: which decoder the protocol list
// shows. It is not core state (the core does not care what the list shows),
// so it lives here, not in `Core`.
import { signal } from "nsh";
/** The instance id of the decoder the protocol list shows; `null` until one is chosen (the first then). */
export const listedDecoder = signal<string | null>(null);
/** The annotation selected in the protocol list (decoder instance id, first and last sample): the waveform marks it
 * with a small triangle under its box (PXTOOL `DecoderStack::set_mark_index`); `null` for none. */
export const markedAnnotation = signal<{ decoder: string; start: number; end: number } | null>(null);
/** The keyword the protocol list's search field holds (not saved; cleared when the list shows another decoder). */
export const annotationKeyword = signal("");
/** A request to scroll the waveform's lanes to a decoder's row (the protocol list's selected annotation); `n` makes
 * a repeated request for the same row a new value. `null` for none. */
export const revealLane = signal<{ decoder: string; row: number; n: number } | null>(null);
