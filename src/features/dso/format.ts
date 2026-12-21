// Numbers and names of the oscilloscope's controls and measurements.
import type { Coupling, DsoMeasurementKind } from "pxstudio-core";
import { t } from "../../i18n";

const num = (n: number) => String(Number(n.toPrecision(4)));

/** A time per division in ns: `500` → `"500 ns/div"`, `2e6` → `"2 ms/div"`. */
export function formatTimebase(ns: number): string {
  return t("wave.perDiv", { value: formatTime(ns / 1e9) });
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

/** The couplings' names, read when asked so they follow the language. */
export const couplingTitles: Record<Coupling, string> = {
  get dc() {
    return t("scope.couplingDc");
  },
  get ac() {
    return t("scope.couplingAc");
  },
  get gnd() {
    return t("scope.couplingGnd");
  },
};

export const factorTitle = (factor: number) => `${factor}×`;

interface MeasureSpec {
  readonly title: string;
  format: (value: number) => string;
}

const time = formatTime;
const volts = formatVolts;
const percent = (v: number) => `${num(v)} %`;

/** The measurements in the order PXTOOL lists them, with their units. */
export const measureSpecs: Record<DsoMeasurementKind, MeasureSpec> = {
  frequency: { get title() { return t("scope.measure.frequency"); }, format: formatHertz },
  period: { get title() { return t("scope.measure.period"); }, format: time },
  positiveDuty: { get title() { return t("scope.measure.positiveDuty"); }, format: percent },
  negativeDuty: { get title() { return t("scope.measure.negativeDuty"); }, format: percent },
  pulseCount: { get title() { return t("scope.measure.pulseCount"); }, format: (v) => String(Math.round(v)) },
  riseTime: { get title() { return t("scope.measure.riseTime"); }, format: time },
  fallTime: { get title() { return t("scope.measure.fallTime"); }, format: time },
  positiveWidth: { get title() { return t("scope.measure.positiveWidth"); }, format: time },
  negativeWidth: { get title() { return t("scope.measure.negativeWidth"); }, format: time },
  burstWidth: { get title() { return t("scope.measure.burstWidth"); }, format: time },
  amplitude: { get title() { return t("scope.measure.amplitude"); }, format: volts },
  highLevel: { get title() { return t("scope.measure.highLevel"); }, format: volts },
  lowLevel: { get title() { return t("scope.measure.lowLevel"); }, format: volts },
  rms: { get title() { return t("scope.measure.rms"); }, format: volts },
  mean: { get title() { return t("scope.measure.mean"); }, format: volts },
  peakToPeak: { get title() { return t("scope.measure.peakToPeak"); }, format: volts },
  maximum: { get title() { return t("scope.measure.maximum"); }, format: volts },
  minimum: { get title() { return t("scope.measure.minimum"); }, format: volts },
  positiveOvershoot: { get title() { return t("scope.measure.positiveOvershoot"); }, format: percent },
  negativeOvershoot: { get title() { return t("scope.measure.negativeOvershoot"); }, format: percent },
};

export const measureKinds = Object.keys(measureSpecs) as DsoMeasurementKind[];

/** A measurement's value with its unit; `--` where the scope has none. */
export function formatMeasure(kind: DsoMeasurementKind, value: number | null | undefined): string {
  return value === null || value === undefined || !Number.isFinite(value) ? "--" : measureSpecs[kind].format(value);
}
