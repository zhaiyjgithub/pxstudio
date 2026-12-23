// The choices of the sampling controls, as `Select` items.
import type { CollectMode, SampleConfig, WorkMode } from "pxstudio-core";
import { keyOf, t } from "../../i18n";
import { formatCount, formatRate } from "../../shell/format";
import type { SelectItem } from "../../ui";
import { formatTimebase } from "../dso/format";
import { formatTime } from "../measure/format";
/** A sample count in steps of 1024: `131072` → `"128K"`, `1048576` → `"1M"`, `16777216` → `"16M"`; a count
 * that is not a whole number of the unit keeps up to 3 significant digits (`100000` → `"97.7K"`). Below 1024
 * the count itself. Samples, not bytes. */
export function formatDepth(n: number): string {
  const units: [number, string][] = [
    [1024 ** 3, "G"],
    [1024 ** 2, "M"],
    [1024, "K"],
  ];
  for (const [scale, unit] of units) {
    if (n >= scale) {
      const v = n / scale;
      return `${Number.isInteger(v) ? v : Number(v.toPrecision(3))}${unit}`;
    }
  }
  return formatCount(n);
}
/** How long `samples` take at `rate` Hz (PXTOOL's samples / samplerate), as the Measure panel writes times. */
export function depthDuration(samples: number, rate: number): string | undefined {
  return rate > 0 ? formatTime(samples / rate) : undefined;
}
/** The device's own depths, plus the current limit when it is not one of
 * them (a file), so the Select shows the real value. Each row adds how long
 * the depth lasts at the sample rate; the closed Select shows the depth. */
export function depthItems(config: SampleConfig | undefined): SelectItem[] {
  if (!config) return [];
  const all = config.sampleDepths.includes(config.sampleLimit) ? config.sampleDepths : [...config.sampleDepths, config.sampleLimit];
  return [...all].sort((a, b) => a - b).map((n) => ({ value: String(n), title: formatDepth(n), detail: depthDuration(n, config.sampleRate) }));
}
export function rateItems(config: SampleConfig | undefined): SelectItem[] {
  if (!config) return [];
  const rates = config.sampleRates.includes(config.sampleRate) ? config.sampleRates : [...config.sampleRates, config.sampleRate];
  return [...rates].sort((a, b) => a - b).map((hz) => ({ value: String(hz), title: formatRate(hz) }));
}
/** The oscilloscope's times per division, longest first as the device lists them. */
export function timebaseItems(config: SampleConfig | undefined): SelectItem[] {
  if (!config) return [];
  const all = config.timebases.includes(config.timebaseNs) ? config.timebases : [...config.timebases, config.timebaseNs];
  return all.map((ns) => ({ value: String(ns), title: formatTimebase(ns) }));
}

export const workModeTitles = (): Record<WorkMode, string> => ({
  logic: t("mode.logic"),
  dso: t("mode.dso"),
  analog: t("mode.analog"),
  unknown: t("mode.unknown"),
});
export function modeItems(config: SampleConfig | undefined): SelectItem[] {
  return (config?.workModes ?? []).filter((m) => m !== "unknown").map((m) => ({ value: m, title: workModeTitles()[m] }));
}
export const collectItems = (): SelectItem[] =>
  (["single", "repeat", "loop"] as CollectMode[]).map((m) => ({ value: m, title: t(keyOf(`collect.${m}`)) }));
