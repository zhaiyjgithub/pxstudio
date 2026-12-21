// Which automatic measurements the status area shows, kept between runs.
// The oscilloscope measures every kind (`core.dsoMeasurements()`); the user
// picks the few to keep in view. Storage is read asynchronously: the default
// shows until it answers.
import { signal, Storage, type Accessor } from "nsh";
import type { DsoMeasurementKind } from "pxstudio-core";
import { measureKinds } from "./format";
export const pickerKey = "pxstudio.dsoMeasure.v1";
export const defaultPicked: DsoMeasurementKind[] = ["frequency", "peakToPeak"];
/** The saved kinds in PXTOOL's order; anything unreadable is the default. */
export function parsePicked(text: string | null): DsoMeasurementKind[] {
  if (!text) return defaultPicked;
  try {
    const kinds = (JSON.parse(text) as { kinds?: unknown } | null)?.kinds;
    if (!Array.isArray(kinds)) return defaultPicked;
    return measureKinds.filter((k) => kinds.includes(k));
  } catch {
    return defaultPicked;
  }
}
export interface MeasurePicker {
  picked: Accessor<DsoMeasurementKind[]>;
  /** Shows or hides `kind`. */
  set: (kind: DsoMeasurementKind, shown: boolean) => void;
}
export function createMeasurePicker(): MeasurePicker {
  const picked = signal<DsoMeasurementKind[]>(defaultPicked);
  let touched = false;
  void Storage.getItem(pickerKey).then((text) => {
    if (!touched) picked.set(parsePicked(text));
  });
  return {
    picked,
    set: (kind, shown) => {
      touched = true;
      const next = measureKinds.filter((k) => (k === kind ? shown : picked().includes(k)));
      picked.set(next);
      void Storage.setItem(pickerKey, JSON.stringify({ kinds: next }));
    },
  };
}
