// UI state the two decoder panels share: which decoder the protocol list
// shows. It is not core state (the core does not care what the list shows),
// so it lives here, not in `Core`.
import { signal } from "nsh";
/** The instance id of the decoder the protocol list shows; `null` until one is chosen (the first then). */
export const listedDecoder = signal<string | null>(null);
/** The keyword the protocol list's search field holds (not saved; cleared when the list shows another decoder). */
export const annotationKeyword = signal("");
