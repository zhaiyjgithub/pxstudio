// The choices of the sampling controls, as `Select` items.
import type { CollectMode, SampleConfig, WorkMode } from "pxstudio-core";
import { keyOf, t } from "../../i18n";
import { formatCount, formatRate } from "../../shell/format";
import type { SelectItem } from "../../ui";
import { formatTimebase } from "../dso/format";
/** A sample count: `10 K`, `1 M`, else grouped digits. */
export function formatDepth(n: number): string {
  if (n >= 1e6 && n % 1e6 === 0) return `${n / 1e6} M`;
  if (n >= 1e3 && n % 1e3 === 0) return `${n / 1e3} K`;
  return formatCount(n);
}
/** The device's own depths, plus the current limit when it is not one of
 * them (a file), so the Select shows the real value. */
export function depthItems(config: SampleConfig | undefined): SelectItem[] {
  if (!config) return [];
  const all = config.sampleDepths.includes(config.sampleLimit) ? config.sampleDepths : [...config.sampleDepths, config.sampleLimit];
  return [...all].sort((a, b) => a - b).map((n) => ({ value: String(n), title: formatDepth(n) }));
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
