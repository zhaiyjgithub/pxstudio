// What the Measure panel and the readout both read: the cursors and measure
// point from `viewState()` and the pulse numbers from `Session.measurements()`,
// read again when the measure point or the capture changes.
import { type Accessor, resource, untracked } from "nsh";
import type { Cursor, Measurement, MeasurePoint } from "pxstudio-core";
import type { Core } from "../../store/core";
export interface MeasureState {
  cursors: Accessor<Cursor[]>;
  point: Accessor<MeasurePoint | null>;
  /** The capture's sample rate in Hz (0 without data). */
  rate: Accessor<number>;
  /** The pulse measurements at the measure point; empty without one. */
  measurements: Accessor<Measurement[]>;
}
export function createMeasureState(core: Core): MeasureState {
  const cursors = () => core.viewState()?.cursors ?? [];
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
    point,
    rate,
    measurements: () => (point() ? loaded() ?? [] : []),
  };
}
