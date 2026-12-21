// Trigger patterns as the core takes them: one symbol per channel, channel 0
// first. `0` low, `1` high, `X` any, `R` rising, `F` falling, `C` either edge.

import { t } from "../../i18n";
export type Condition = "X" | "0" | "1" | "R" | "F" | "C";

/** The conditions, in the order the channel list offers them. */
export const conditions = (): { value: Condition; title: string }[] => [
  { value: "X", title: t("trigger.any") },
  { value: "0", title: t("trigger.low") },
  { value: "1", title: t("trigger.high") },
  { value: "R", title: t("trigger.rising") },
  { value: "F", title: t("trigger.falling") },
  { value: "C", title: t("trigger.either") },
];

/** A pattern of `n` channels with no condition. */
export const anyPattern = (n: number) => "X".repeat(n);

/** The condition of channel `index` (`X` past the pattern's end). */
export function conditionAt(pattern: string, index: number): Condition {
  return (pattern[index]?.toUpperCase() as Condition | undefined) ?? "X";
}

/** `pattern` with channel `index` set to `condition`, `n` symbols long. */
export function withCondition(pattern: string, index: number, condition: Condition, n: number): string {
  const symbols = pad(pattern, n).split("");
  symbols[index] = condition;
  return symbols.join("");
}

/** How many channels have a condition. */
export function conditionCount(pattern: string): number {
  return pattern.split("").filter((c) => c.toUpperCase() !== "X").length;
}

const pad = (pattern: string, n: number) => (pattern.toUpperCase() + anyPattern(n)).slice(0, n);

/**
 * What the user typed as a pattern, `n` symbols long (padded with `X`), or
 * an error. Spaces are ignored; lower case is accepted.
 */
export function parsePattern(text: string, n: number): { pattern: string } | { error: string } {
  const symbols = text.replace(/\s+/g, "").toUpperCase();
  if (!/^[01XRFC]*$/.test(symbols)) return { error: t("trigger.badSymbols") };
  if (symbols.length > n) return { error: t("trigger.tooLong", { count: n }) };
  return { pattern: pad(symbols, n) };
}

/** A pattern as the field shows it: groups of four, channel 0 first. */
export function showPattern(pattern: string): string {
  return pattern.replace(/(.{4})(?=.)/g, "$1 ");
}

/** The hex digits that hold `n` channels. */
export const hexDigits = (n: number) => Math.max(1, Math.ceil(n / 4));
/**
 * Hex typed as a data value, as a pattern of `n` symbols: the value in binary, channel 0 the highest bit
 * (PXTOOL's 16 channels: four digits). Spaces and a leading `0x` are ignored; shorter values are padded with zeros on the left.
 */
export function parseHex(text: string, n: number): { pattern: string } | { error: string } {
  const digits = text.replace(/\s+/g, "").replace(/^0x/i, "");
  if (!/^[0-9a-fA-F]+$/.test(digits)) return { error: t("trigger.badHex") };
  if (digits.length > hexDigits(n)) return { error: t("trigger.hexTooLong", { count: hexDigits(n) }) };
  const bits = digits
    .split("")
    .map((d) => parseInt(d, 16).toString(2).padStart(4, "0"))
    .join("")
    .padStart(n, "0");
  // Digits cover whole nibbles: bits above the `n` channels must be zero.
  if (bits.length > n && /1/.test(bits.slice(0, bits.length - n))) return { error: t("trigger.hexTooBig", { count: n }) };
  return { pattern: bits.slice(bits.length - n) };
}
/** A pattern of only 0 and 1 as hex (`n` symbols, `hexDigits(n)` digits, upper case), or `""` while it has any other symbol. */
export function showHex(pattern: string): string {
  if (pattern === "" || !/^[01]+$/.test(pattern)) return "";
  const n = pattern.length;
  const bits = pattern.padStart(hexDigits(n) * 4, "0");
  let out = "";
  for (let i = 0; i < bits.length; i += 4) out += parseInt(bits.slice(i, i + 4), 2).toString(16);
  return out.toUpperCase();
}
/** A trigger position inside the range the device allows now (it shrinks with the sample depth). */
export const clampPosition = (value: number, min: number, max: number) => Math.min(max, Math.max(min, Math.round(value)));
