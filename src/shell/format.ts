// Numbers as the status bar and panels show them.
import type { CaptureStatus } from "pxstudio-core";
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
      return "Starting";
    case "empty":
      return "No data";
    case "starting":
      return "Starting";
    case "recording":
      return "Recording";
    case "stopping":
      return "Stopping";
    case "stopped":
      return "Stopped";
    case "paused":
      return "Paused";
    case "error":
      return "Error";
  }
}
