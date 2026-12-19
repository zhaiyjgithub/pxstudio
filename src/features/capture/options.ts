// The choices of the sampling controls, as `Select` items.
import type { CollectMode, SampleConfig, WorkMode } from "pxstudio-core";
import { formatCount, formatRate } from "../../shell/format";
import type { SelectItem } from "../../ui";
/** A sample count: `10 K`, `1 M`, else grouped digits. */
export function formatDepth(n: number): string {
  if (n >= 1e6 && n % 1e6 === 0) return `${n / 1e6} M`;
  if (n >= 1e3 && n % 1e3 === 0) return `${n / 1e3} K`;
  return formatCount(n);
}
/** Depths offered next to the device's current one. The core does not list
 * a device's own depths yet (see DESIGN.md, open decisions). */
export const depthPresets = [1e4, 1e5, 1e6, 1e7];
export function depthItems(current: number): SelectItem[] {
  const all = depthPresets.includes(current) ? depthPresets : [...depthPresets, current].sort((a, b) => a - b);
  return all.map((n) => ({ value: String(n), title: formatDepth(n) }));
}
export function rateItems(config: SampleConfig | undefined): SelectItem[] {
  if (!config) return [];
  const rates = config.sampleRates.includes(config.sampleRate) ? config.sampleRates : [...config.sampleRates, config.sampleRate];
  return [...rates].sort((a, b) => a - b).map((hz) => ({ value: String(hz), title: formatRate(hz) }));
}
export const workModeTitles: Record<WorkMode, string> = {
  logic: "Logic analyzer",
  dso: "Oscilloscope",
  analog: "Data logger",
  unknown: "Unknown",
};
export function modeItems(config: SampleConfig | undefined): SelectItem[] {
  return (config?.workModes ?? []).filter((m) => m !== "unknown").map((m) => ({ value: m, title: workModeTitles[m] }));
}
export const collectTitles: Record<CollectMode, string> = {
  single: "Single",
  repeat: "Repeat",
  loop: "Rolling",
};
export const collectItems: SelectItem[] = (Object.keys(collectTitles) as CollectMode[]).map((m) => ({
  value: m,
  title: collectTitles[m],
}));
