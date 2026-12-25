// The app's theme tokens. NSH's default theme supplies shadcn's semantic
// tokens (background, foreground, primary, muted, border, ring, ...) in
// light and dark; nsh.json's "theme" adds only the domain tokens below,
// each with a light and a dark value. Classes name them (`bg-wave-bg`,
// `text-trigger`), and `token()` reads them where no class goes (the
// waveform renderer's palette).
import { token } from "nsh";

/** The waveform and capture tokens: the renderer's palette. */
export const waveTokens = ["wave-bg", "wave-grid", "wave-fg", "cursor", "trigger", "selection"] as const;

/** The protocol decoder annotation colors, assigned to decoders in order. */
export const decodeTokens = [
  "decode-1",
  "decode-2",
  "decode-3",
  "decode-4",
  "decode-5",
  "decode-6",
  "decode-7",
  "decode-8",
] as const;

/** The annotation fills by annotation type (PXTOOL's 16 decode colors, the
 * same in both appearances), their text, and the hover pulse measure. */
export const annTokens = [
  "ann-1",
  "ann-2",
  "ann-3",
  "ann-4",
  "ann-5",
  "ann-6",
  "ann-7",
  "ann-8",
  "ann-9",
  "ann-10",
  "ann-11",
  "ann-12",
  "ann-13",
  "ann-14",
  "ann-15",
  "ann-16",
  "ann-fg",
  "measure",
] as const;

/** Status colors the default theme lacks, for their meanings only. */
export const statusTokens = ["warning", "success"] as const;

export type WaveToken = (typeof waveTokens)[number];
export type DecodeToken = (typeof decodeTokens)[number];
export type StatusToken = (typeof statusTokens)[number];
export type AnnToken = (typeof annTokens)[number];
/** Every token nsh.json adds to the default theme. */
export type DomainToken = WaveToken | DecodeToken | AnnToken | StatusToken;

/** The decoder color of the decoder at `index` (cycling through the eight). */
export function decodeToken(index: number): DecodeToken {
  const n = decodeTokens.length;
  return decodeTokens[((index % n) + n) % n];
}

/** The renderer's palette, as `#rrggbbaa` strings. Reactive: read it in a
 * binding, a `computed` or an effect and it follows the theme and the
 * appearance. */
export interface WavePalette {
  waveBg: string;
  waveGrid: string;
  waveFg: string;
  cursor: string;
  trigger: string;
  selection: string;
  decode: string[];
  /** `ann-1` … `ann-16`. */
  ann: string[];
  annFg: string;
  measure: string;
}

export function wavePalette(): WavePalette {
  return {
    waveBg: token("wave-bg"),
    waveGrid: token("wave-grid"),
    waveFg: token("wave-fg"),
    cursor: token("cursor"),
    trigger: token("trigger"),
    selection: token("selection"),
    decode: decodeTokens.map((name) => token(name)),
    ann: annTokens.slice(0, 16).map((name) => token(name)),
    annFg: token("ann-fg"),
    measure: token("measure"),
  };
}
