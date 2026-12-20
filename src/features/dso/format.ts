// Numbers and names of the oscilloscope's controls and measurements.
import type { Coupling, DsoMeasurementKind } from "pxstudio-core";

const num = (n: number) => String(Number(n.toPrecision(4)));

/** A time per division in ns: `500` → `"500 ns/div"`, `2e6` → `"2 ms/div"`. */
export function formatTimebase(ns: number): string {
  return `${formatTime(ns / 1e9)}/div`;
}

/** Seconds with a fitting unit: `2.5e-6` → `"2.5 µs"`. */
export function formatTime(s: number): string {
  const a = Math.abs(s);
  if (a === 0) return "0 s";
  if (a >= 1) return `${num(s)} s`;
  if (a >= 1e-3) return `${num(s * 1e3)} ms`;
  if (a >= 1e-6) return `${num(s * 1e6)} µs`;
  return `${num(s * 1e9)} ns`;
}

/** Volts per division in mV: `500` → `"500 mV"`, `2000` → `"2 V"`. */
export function formatVdiv(mv: number): string {
  return mv >= 1000 ? `${num(mv / 1000)} V` : `${num(mv)} mV`;
}

/** Volts with a fitting unit: `0.0025` → `"2.5 mV"`. */
export function formatVolts(v: number): string {
  const a = Math.abs(v);
  if (a === 0) return "0 V";
  if (a >= 1) return `${num(v)} V`;
  if (a >= 1e-3) return `${num(v * 1e3)} mV`;
  return `${num(v * 1e6)} µV`;
}

export function formatHertz(hz: number): string {
  const a = Math.abs(hz);
  if (a >= 1e6) return `${num(hz / 1e6)} MHz`;
  if (a >= 1e3) return `${num(hz / 1e3)} kHz`;
  return `${num(hz)} Hz`;
}

export const couplingTitles: Record<Coupling, string> = { dc: "DC", ac: "AC", gnd: "Ground" };

export const factorTitle = (factor: number) => `${factor}×`;

interface MeasureSpec {
  title: string;
  format: (value: number) => string;
}

const time = formatTime;
const volts = formatVolts;
const percent = (v: number) => `${num(v)} %`;

/** The measurements in the order PXTOOL lists them, with their units. */
export const measureSpecs: Record<DsoMeasurementKind, MeasureSpec> = {
  frequency: { title: "Frequency", format: formatHertz },
  period: { title: "Period", format: time },
  positiveDuty: { title: "Positive duty", format: percent },
  negativeDuty: { title: "Negative duty", format: percent },
  pulseCount: { title: "Pulse count", format: (v) => String(Math.round(v)) },
  riseTime: { title: "Rise time", format: time },
  fallTime: { title: "Fall time", format: time },
  positiveWidth: { title: "Positive width", format: time },
  negativeWidth: { title: "Negative width", format: time },
  burstWidth: { title: "Burst width", format: time },
  amplitude: { title: "Amplitude", format: volts },
  highLevel: { title: "High level", format: volts },
  lowLevel: { title: "Low level", format: volts },
  rms: { title: "RMS", format: volts },
  mean: { title: "Mean", format: volts },
  peakToPeak: { title: "Peak to peak", format: volts },
  maximum: { title: "Maximum", format: volts },
  minimum: { title: "Minimum", format: volts },
  positiveOvershoot: { title: "Positive overshoot", format: percent },
  negativeOvershoot: { title: "Negative overshoot", format: percent },
};

export const measureKinds = Object.keys(measureSpecs) as DsoMeasurementKind[];

/** A measurement's value with its unit; `--` where the scope has none. */
export function formatMeasure(kind: DsoMeasurementKind, value: number | null | undefined): string {
  return value === null || value === undefined || !Number.isFinite(value) ? "--" : measureSpecs[kind].format(value);
}
