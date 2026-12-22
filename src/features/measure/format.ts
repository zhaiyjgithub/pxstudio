// Times, frequencies and measurements as the Measure panel and the readout
// show them, from the core's numbers (seconds, Hz, %).
import type { Cursor, Measurement, MeasurementKind, YCursor } from "pxstudio-core";
import { t } from "../../i18n";
import { formatRate } from "../../shell/format";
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
/**
 * A time at `sample`, or the sample count when the capture has no rate. `origin` is the sample the
 * time counts from (0: the capture start; the trigger's sample: before it reads negative, with "−").
 */
export function formatAt(sample: number, rate: number, origin = 0): string {
  const rel = sample - origin;
  if (rate <= 0) return t("measure.samples", { count: Math.round(rel) });
  return formatTime(rel / rate).replace(/^-/, "−");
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
  get width() {
    return t("measure.width");
  },
  get period() {
    return t("measure.period");
  },
  get frequency() {
    return t("measure.frequency");
  },
  get duty() {
    return t("measure.duty");
  },
};
/** The four pulse measurements in reading order; a missing one is invalid. */
export function pulseRows(ms: readonly Measurement[]): { kind: MeasurementKind; label: string; text: string }[] {
  const kinds: MeasurementKind[] = ["width", "period", "frequency", "duty"];
  return kinds.map((kind) => {
    const m = ms.find((x) => x.kind === kind);
    return { kind, label: measurementLabel[kind]!, text: m ? formatMeasurement(m) : none };
  });
}
/** The edge counts the Edges card shows: rising, falling and their total; "—" when not counted. */
export function edgeRows(
  e: { valid: boolean; rising: number; falling: number; total: number } | null,
): { kind: "rising" | "falling" | "total"; label: string; text: string }[] {
  const text = (n: number) => (e && e.valid ? String(n) : none);
  return [
    { kind: "rising", label: t("measure.edgesRising"), text: text(e?.rising ?? 0) },
    { kind: "falling", label: t("measure.edgesFalling"), text: text(e?.falling ?? 0) },
    { kind: "total", label: t("measure.edgesTotal"), text: text(e?.total ?? 0) },
  ];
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
    time: d.seconds === null ? t("measure.samples", { count: Math.round(d.samples) }) : formatTime(d.seconds),
    frequency: d.hz === null ? none : formatRate(d.hz),
  };
}

/** `(1000 samples)` next to the time, or `null` when the time is already the sample count (no rate). */
export function deltaSamplesText(d: CursorDelta): string | null {
  return d.seconds === null ? null : `(${t("measure.samples", { count: Math.round(d.samples) })})`;
}
const timeUnits: Record<string, number> = { s: 1, ms: 1e-3, us: 1e-6, "µs": 1e-6, "μs": 1e-6, ns: 1e-9, ps: 1e-12 };
/**
 * The sample a typed cursor time means: `40 µs`, `1.5ms`, `2e-5 s` or a bare number in the unit
 * `shown` (what the field showed, `"80 µs"`) with `rate` Hz; without a rate a whole number of
 * samples. With an `origin` (the trigger's sample) the text counts from it and may be negative
 * ("-20 µs" or "−20 µs"); the result is the sample from the capture start. `null` when the text is
 * not a time, or lands before the capture start. The result is rounded, not clamped at the end.
 */
export function parseTime(text: string, rate: number, shown = "", origin = 0): number | null {
  const m = /^\s*([+\-−]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)\s*([a-zµμ]*)\s*$/i.exec(text);
  if (!m) return null;
  const value = Number(m[1].replace("−", "-"));
  if (!Number.isFinite(value)) return null;
  const unit = (m[2] || /[a-zµμ]+$/i.exec(shown.trim())?.[0] || "s").toLowerCase();
  let sample: number;
  if (rate <= 0) {
    if (m[2] !== "" && m[2].toLowerCase() !== "samples") return null;
    sample = Math.round(value) + origin;
  } else {
    const scale = timeUnits[unit];
    if (scale === undefined) return null;
    sample = Math.round(value * scale * rate) + origin;
  }
  return sample < 0 ? null : sample;
}

/** A level in volts with about three significant digits and the unit that fits it, as the waveform's value flag shows it: `1.25 V`, `-250 mV`, `800 µV`. */
export function formatVolts(volts: number): string {
  if (!Number.isFinite(volts)) return none;
  const abs = Math.abs(volts);
  const [scale, unit] = abs >= 1 - 1e-9 ? [1, "V"] : abs >= 1e-3 - 1e-12 ? [1e-3, "mV"] : abs >= 1e-9 ? [1e-6, "µV"] : [0, ""];
  if (scale === 0) return "0 V";
  const value = volts / scale;
  const decimals = Math.abs(value) >= 99.95 ? 0 : Math.abs(value) >= 9.995 ? 1 : 2;
  return `${value.toFixed(decimals)} ${unit}`;
}
const voltUnits: Record<string, number> = { v: 1, mv: 1e-3, uv: 1e-6, "µv": 1e-6, "μv": 1e-6, nv: 1e-9 };
/**
 * The volts a typed level means: `1.25`, `1.25 V`, `250mV`, `-0.5`, `800 µV`. A bare number is in the
 * unit `shown` (what the field showed, `"250 mV"`), else volts. `null` when the text is not a level.
 */
export function parseVolts(text: string, shown = ""): number | null {
  const m = /^\s*([+\-−]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)\s*([a-zµμ]*)\s*$/i.exec(text);
  if (!m) return null;
  const value = Number(m[1].replace("−", "-"));
  if (!Number.isFinite(value)) return null;
  const unit = (m[2] || /[a-zµμ]+$/i.exec(shown.trim())?.[0] || "v").toLowerCase();
  const scale = voltUnits[unit];
  return scale === undefined ? null : value * scale;
}
export interface YDelta {
  channel: number;
  /** The lower cursor's key and label number, then the higher one's. */
  from: number;
  to: number;
  fromLabel: number;
  toLabel: number;
  /** The distance in volts (never negative). */
  volts: number;
}
/** The distance in volts between each Y cursor and the next one up on the same channel. `fromLabel` is the cursor's 1-based place in the session's list. */
export function yDeltas(cursors: readonly YCursor[]): YDelta[] {
  const out: YDelta[] = [];
  const labelled = cursors.map((c, i) => ({ ...c, label: i + 1 }));
  for (const channel of [...new Set(labelled.map((c) => c.channel))]) {
    const sorted = labelled.filter((c) => c.channel === channel).sort((a, b) => a.volts - b.volts);
    for (let i = 1; i < sorted.length; i++) {
      const a = sorted[i - 1];
      const b = sorted[i];
      out.push({ channel, from: a.key, to: b.key, fromLabel: a.label, toLabel: b.label, volts: b.volts - a.volts });
    }
  }
  return out;
}
/**
 * The X/Y pair read-out: ΔV between two Y cursors, Δt and 1/Δt between two time cursors (`region`,
 * samples), each "—" when its pair is missing; Δt is the sample count without a rate.
 */
export function pairRows(
  dv: number | null,
  region: { start: number; end: number } | null,
  rate: number,
): { kind: "dv" | "dt" | "hz"; label: string; text: string }[] {
  const samples = region ? Math.abs(region.end - region.start) : null;
  const seconds = samples !== null && rate > 0 ? samples / rate : null;
  return [
    { kind: "dv", label: t("measure.pairDv"), text: dv === null ? none : formatVolts(dv) },
    {
      kind: "dt",
      label: t("measure.pairDt"),
      text: seconds !== null ? formatTime(seconds) : samples !== null ? t("measure.samples", { count: Math.round(samples) }) : none,
    },
    { kind: "hz", label: t("measure.pairHz"), text: seconds !== null && seconds > 0 ? formatRate(1 / seconds) : none },
  ];
}
