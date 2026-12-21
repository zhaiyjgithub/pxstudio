// Names and numbers of the Function panel's controls. The lists themselves
// (sources, lengths, intervals, V/div, dBV ranges) come from the bridge.
import type { FftWindow, FftYMode, MathOp, TraceInfo } from "pxstudio-core";
import { formatHertz } from "../dso/format";

export const opTitles: Record<MathOp, string> = { add: "Add", sub: "Subtract", mul: "Multiply", div: "Divide" };
export const windowTitles: Record<FftWindow, string> = {
  rectangle: "Rectangle",
  hann: "Hann",
  hamming: "Hamming",
  blackman: "Blackman",
  flatTop: "Flat top",
};
export const yModeTitles: Record<FftYMode, string> = { linear: "Linear RMS", dbv: "dBV RMS" };

const num = (n: number) => String(Number(n.toPrecision(4)));

/** The math result's unit as text: `V*V` is `V²`. */
export const unitTitle = (unit: string) => (unit === "V*V" ? "V²" : unit);

/** Volts (or V², V/V) per division from thousandths: `500` with `V` is `"500 mV"`, `2000` is `"2 V"`. */
export function formatMathVdiv(thousandths: number, unit: string): string {
  const u = unitTitle(unit);
  return thousandths >= 1000 ? `${num(thousandths / 1000)} ${u}` : `${num(thousandths)} m${u}`;
}

/** Samples per transform or the interval: `1024` is `"1024"`, `1` is `"1"`. */
export const formatCount = (n: number) => String(n);

/** The frequency of one bin or the top of the spectrum. */
export const formatFrequency = formatHertz;

export const formatDbv = (db: number) => `${db} dB`;

/** A channel's name from the traces, else `Channel n`. */
export function channelName(traces: readonly TraceInfo[], index: number): string {
  return traces.find((t) => t.index === index)?.name ?? `Channel ${index}`;
}
