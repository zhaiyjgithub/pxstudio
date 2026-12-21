// "Export Protocol List…" from the File menu: it shows the Protocol panel and
// asks its export popover to open, the way Find Next asks the Search panel to
// step. The popover registers while it is shown; a request made before then
// (the command shows the panel first) waits for it.
import type { DecoderState } from "pxstudio-core";
import { t } from "../../i18n";
import type { Core } from "../../store/core";
import { filesOf } from "../files/files";
import { listedDecoder } from "./selection";
type Open = () => void;
let handler: Open | null = null;
let pending = false;
/** The export popover's open function; returns the unregister function. */
export function registerExportOpen(open: Open): () => void {
  handler = open;
  if (pending) {
    pending = false;
    queueMicrotask(open);
  }
  return () => {
    if (handler === open) handler = null;
  };
}
/** Opens the export popover of the Protocol panel. */
export function requestExportOpen() {
  if (handler) handler();
  else pending = true;
}
/** The decoder the Protocol panel lists. */
export const listedOf = (core: Core): DecoderState | undefined =>
  core.decoders().find((d) => d.instanceId === listedDecoder()) ?? core.decoders()[0];
/** Why the listed decoder's protocol list cannot be exported now, or `null` when it can. */
export function exportBlockedReason(core: Core): string | null {
  const d = listedOf(core);
  if (!d) return t("protocol.noDecoder");
  if (d.running) return t("protocol.stillDecoding");
  if (!d.rows.some((r) => r.count > 0)) return t("protocol.noData");
  if (filesOf(core).busy()) return t("protocol.fileBusy");
  return null;
}
