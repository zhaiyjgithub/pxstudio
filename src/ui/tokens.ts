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

/** Status colors the default theme lacks, for their meanings only. */
export const statusTokens = ["warning", "success"] as const;

export type WaveToken = (typeof waveTokens)[number];
export type DecodeToken = (typeof decodeTokens)[number];
export type StatusToken = (typeof statusTokens)[number];
/** Every token nsh.json adds to the default theme. */
export type DomainToken = WaveToken | DecodeToken | StatusToken;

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
  };
}
