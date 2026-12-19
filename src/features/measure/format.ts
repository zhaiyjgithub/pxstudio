// Times, frequencies and measurements as the Measure panel and the readout
// show them, from the core's numbers (seconds, Hz, %).
import type { Cursor, Measurement, MeasurementKind } from "pxstudio-core";
import { formatRate } from "../../shell/format";
import type { WaveLane } from "../../waveform/lanes";
/** What a value is shown as when it could not be measured. */
export const none = "—";
/** A duration in seconds with an SI prefix: `1.25e-6` → `"1.25 µs"`. */
export function formatTime(seconds: number): string {
  if (!Number.isFinite(seconds)) return none;
  const abs = Math.abs(seconds);
  if (abs === 0) return "0 s";
  const units: [number, string][] = [
    [1, "s"],
    [1e-3, "ms"],
    [1e-6, "µs"],
    [1e-9, "ns"],
  ];
  for (const [scale, unit] of units) {
    if (abs >= scale * 0.9995) return `${Number((seconds / scale).toPrecision(4))} ${unit}`;
  }
  return `${Number((seconds / 1e-12).toPrecision(4))} ps`;
}
/** A time at `sample`, or the sample count when the capture has no rate. */
export function formatAt(sample: number, rate: number): string {
  return rate > 0 ? formatTime(sample / rate) : `${Math.round(sample)} samples`;
}
/** A measurement with its unit; "—" when it could not be measured. */
export function formatMeasurement(m: Measurement): string {
  if (!m.valid || !Number.isFinite(m.value)) return none;
  switch (m.unit) {
    case "s":
      return formatTime(m.value);
    case "Hz":
      return formatRate(m.value);
    case "%":
      return `${Number(m.value.toPrecision(3))} %`;
    default:
      return `${Number(m.value.toPrecision(4))} ${m.unit}`.trim();
  }
}
export const measurementLabel: Partial<Record<MeasurementKind, string>> = {
  width: "Width",
  period: "Period",
  frequency: "Frequency",
  duty: "Duty",
};
/** The four pulse measurements in reading order; a missing one is invalid. */
export function pulseRows(ms: readonly Measurement[]): { kind: MeasurementKind; label: string; text: string }[] {
  const kinds: MeasurementKind[] = ["width", "period", "frequency", "duty"];
  return kinds.map((kind) => {
    const m = ms.find((x) => x.kind === kind);
    return { kind, label: measurementLabel[kind]!, text: m ? formatMeasurement(m) : none };
  });
}
export interface CursorDelta {
  /** The earlier cursor's key and its label number. */
  from: number;
  to: number;
  fromLabel: number;
  toLabel: number;
  samples: number;
  /** Seconds and 1/seconds, or `null` without a sample rate. */
  seconds: number | null;
  hz: number | null;
}
/** The distance between each cursor and the next one in time. `fromLabel`
 * is the cursor's 1-based place in the session's list. */
export function cursorDeltas(cursors: readonly Cursor[], rate: number): CursorDelta[] {
  const sorted = cursors.map((c, i) => ({ ...c, label: i + 1 })).sort((a, b) => a.sample - b.sample);
  const out: CursorDelta[] = [];
  for (let i = 1; i < sorted.length; i++) {
    const a = sorted[i - 1];
    const b = sorted[i];
    const samples = b.sample - a.sample;
    const seconds = rate > 0 ? samples / rate : null;
    out.push({
      from: a.key,
      to: b.key,
      fromLabel: a.label,
      toLabel: b.label,
      samples,
      seconds,
      hz: seconds && seconds > 0 ? 1 / seconds : null,
    });
  }
  return out;
}
/** `Δ 80 µs` and `12.5 kHz`, or the sample distance without a rate. */
export function deltaText(d: CursorDelta): { time: string; frequency: string } {
  return {
    time: d.seconds === null ? `${Math.round(d.samples)} samples` : formatTime(d.seconds),
    frequency: d.hz === null ? none : formatRate(d.hz),
  };
}
/** The logic channel whose lane holds height `y` (points, in the waveform), or `null`. */
export function channelAt(y: number, lanes: readonly WaveLane[]): number | null {
  const lane = lanes.find((l) => l.kind === "logic" && l.channel !== undefined && y >= l.y && y < l.y + l.height);
  return lane?.channel ?? null;
}
