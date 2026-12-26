// What the Measure panel and the readout both read: the cursors and measure
// point from `viewState()` and the pulse numbers from `Session.measurements()`,
// read again when the measure point or the capture changes.
import { type Accessor, resource, signal, Storage, untracked } from "nsh";
import type { Cursor, Measurement, MeasurePoint, YCursor } from "pxstudio-core";
import type { Core } from "../../store/core";
export type TimeOrigin = "start" | "trigger";
const originKey = "pxstudio.measure.v1";
const chosenOrigin = signal<TimeOrigin>("start");
let touched = false;
void Storage.getItem(originKey).then((text) => {
  if (touched || !text) return;
  try {
    if (JSON.parse(text)?.origin === "trigger") chosenOrigin.set("trigger");
  } catch {
    // An unreadable saved choice is the default.
  }
});
/** PXTOOL's "Enable floating measurement" (on by default, remembered): the hover pulse card and arrows on logic
 * lanes, and the hover value on analog and oscilloscope lanes. */
const hoverKey = "pxstudio.hoverMeasure.v1";
const hoverOn = signal(true);
let hoverTouched = false;
void Storage.getItem(hoverKey).then((text) => {
  if (hoverTouched || !text) return;
  try {
    if (JSON.parse(text)?.enabled === false) hoverOn.set(false);
  } catch {
    // An unreadable saved choice is the default.
  }
});
export const hoverMeasureEnabled = hoverOn as () => boolean;
export function setHoverMeasure(enabled: boolean) {
  hoverTouched = true;
  hoverOn.set(enabled);
  void Storage.setItem(hoverKey, JSON.stringify({ enabled }));
}
/** Whether the capture has a trigger the times can count from. */
export const hasTrigger = (core: Core) => core.viewState()?.triggerSample != null;
/** What the user chose; the origin in use is `timeOriginOf`, which falls back to the start without a trigger. */
export const timeOriginChoice = chosenOrigin;
export function setTimeOrigin(origin: TimeOrigin) {
  touched = true;
  chosenOrigin.set(origin);
  void Storage.setItem(originKey, JSON.stringify({ origin }));
}
/** The origin the times and the ruler count from: the trigger when chosen and present, else the capture start. */
export const timeOriginOf = (core: Core): TimeOrigin => (chosenOrigin() === "trigger" && hasTrigger(core) ? "trigger" : "start");
/** The sample the times count from (0 for the capture start). */
export const originSample = (core: Core) => (timeOriginOf(core) === "trigger" ? (core.viewState()?.triggerSample ?? 0) : 0);
export interface MeasureState {
  cursors: Accessor<Cursor[]>;
  /** The Y (voltage) cursors. */
  yCursors: Accessor<YCursor[]>;
  point: Accessor<MeasurePoint | null>;
  /** The capture's sample rate in Hz (0 without data). */
  rate: Accessor<number>;
  /** The sample the times count from: 0, or the trigger's. */
  origin: Accessor<number>;
  /** The pulse measurements at the measure point; empty without one. */
  measurements: Accessor<Measurement[]>;
}
export function createMeasureState(core: Core): MeasureState {
  const cursors = () => core.viewState()?.cursors ?? [];
  const yCursors = () => core.viewState()?.yCursors ?? [];
  const point = () => core.viewState()?.measurePoint ?? null;
  const rate = () => core.capture()?.sampleRate ?? 0;
  // A string key: the view state's objects are new at every change, and the
  // numbers only change with the point or the data.
  const key = () => {
    const p = point();
    const c = core.capture();
    return p && core.session() ? `${p.channel}:${p.sample}:${c?.state}:${c?.samples}` : null;
  };
  const loaded = resource(key, () => untracked(() => core.session())?.measurements() ?? []);
  return {
    cursors,
    yCursors,
    point,
    rate,
    origin: () => originSample(core),
    measurements: () => (point() ? loaded() ?? [] : []),
  };
}
