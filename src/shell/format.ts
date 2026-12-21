// Numbers as the status bar and panels show them.
import type { CaptureStatus } from "pxstudio-core";
import { t } from "../i18n";
/** `131072` → `"131,072"`. */
export function formatCount(n: number): string {
  return String(Math.round(n)).replace(/\B(?=(\d{3})+(?!\d))/g, ",");
}
/** A frequency in Hz: `100e6` → `"100 MHz"`, `2.5e3` → `"2.5 kHz"`. */
export function formatRate(hz: number): string {
  const units: [number, string][] = [
    [1e9, "GHz"],
    [1e6, "MHz"],
    [1e3, "kHz"],
  ];
  for (const [scale, unit] of units) {
    if (hz >= scale) return `${Number((hz / scale).toPrecision(4))} ${unit}`;
  }
  return `${Number(hz.toPrecision(4))} Hz`;
}
/** What the capture is doing, in a few words. */
export function captureLabel(status: CaptureStatus | undefined): string {
  switch (status?.state) {
    case undefined:
      return t("capture.state.starting");
    case "empty":
      return t("capture.state.empty");
    case "starting":
      return t("capture.state.starting");
    case "recording":
      return t("capture.state.recording");
    case "stopping":
      return t("capture.state.stopping");
    case "stopped":
      return t("capture.state.stopped");
    case "paused":
      return t("capture.state.paused");
    case "error":
      return t("capture.state.error");
  }
}
