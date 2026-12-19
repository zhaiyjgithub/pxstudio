// Plain helpers of the decoder feature: what a decoder is set up with,
// and the numbers the lists show.
import type { DecoderInfo, DecoderOption, DecoderSpec, TraceInfo } from "pxstudio-core";
/** What a new or edited decoder is set up with, as the editor holds it. */
export interface Draft {
  /** Channel id → trace index; a channel left out is unassigned. */
  channels: Record<string, number>;
  /** Option id → value. */
  options: Record<string, unknown>;
}
/** An option's value while the user has not set it. */
export function defaultOption(o: DecoderOption): unknown {
  if (o.default !== undefined && o.default !== null) return o.default;
  switch (o.kind) {
    case "enum":
      return o.values[0] ?? "";
    case "int":
    case "double":
      return 0;
    case "bool":
      return false;
    default:
      return "";
  }
}
/** A decoder's or row's name without the implementation tag the core appends: `"UART(C)"` → `"UART"`. */
export function plain(name: string): string {
  return name.replace(/\s*\((?:C|Py)\)/g, "");
}
/** An option's or channel's description without the Chinese gloss the core appends: `"Baud rate(波特率)"` → `"Baud rate"`. */
export function plainDesc(desc: string): string {
  return desc.replace(/\s*[(（][^()（）]*[\u3400-\u9fff][^()（）]*[)）]/g, "").trim();
}
/** The decoder's channels matched to traces by name (case insensitive), and its options at their defaults. */
export function initialDraft(info: DecoderInfo, traces: readonly TraceInfo[]): Draft {
  const channels: Record<string, number> = {};
  for (const c of info.channels) {
    const names = [c.id, c.name].map((n) => n.toLowerCase());
    const trace = traces.find((t) => t.enabled && names.includes(t.name.toLowerCase()));
    if (trace) channels[c.id] = trace.index;
  }
  const options: Record<string, unknown> = {};
  for (const o of info.options) options[o.id] = defaultOption(o);
  return { channels, options };
}
/** The required channels still unassigned, by name. */
export function missingRequired(info: DecoderInfo, draft: Draft): string[] {
  return info.channels.filter((c) => !c.optional && draft.channels[c.id] === undefined).map((c) => c.name);
}
export function toSpec(info: DecoderInfo, draft: Draft, label?: string): DecoderSpec {
  return { id: info.id, channels: { ...draft.channels }, options: { ...draft.options }, label: plain(label ?? info.name) };
}
/** Annotations in all rows of a decoder. */
export function total(rows: readonly { count: number }[]): number {
  return rows.reduce((n, r) => n + r.count, 0);
}
/** A time in seconds as `"1.25 ms"`. */
export function formatTime(seconds: number): string {
  const a = Math.abs(seconds);
  const units: [number, string][] = [
    [1, "s"],
    [1e-3, "ms"],
    [1e-6, "µs"],
  ];
  for (const [scale, unit] of units) {
    if (a >= scale) return `${Number((seconds / scale).toPrecision(4))} ${unit}`;
  }
  return `${Number((seconds / 1e-9).toPrecision(4))} ns`;
}
/** A sample position as a time, or the sample number while the rate is unknown. */
export function formatSample(sample: number, sampleRate: number): string {
  return sampleRate > 0 ? formatTime(sample / sampleRate) : String(sample);
}
