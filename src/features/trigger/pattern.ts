// Trigger patterns as the core takes them: one symbol per channel, channel 0
// first. `0` low, `1` high, `X` any, `R` rising, `F` falling, `C` either edge.

export type Condition = "X" | "0" | "1" | "R" | "F" | "C";

/** The conditions, in the order the channel list offers them. */
export const conditions: { value: Condition; title: string }[] = [
  { value: "X", title: "Any" },
  { value: "0", title: "Low" },
  { value: "1", title: "High" },
  { value: "R", title: "Rising" },
  { value: "F", title: "Falling" },
  { value: "C", title: "Either edge" },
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
  if (!/^[01XRFC]*$/.test(symbols)) return { error: "Use 0, 1, X, R, F or C, one per channel." };
  if (symbols.length > n) return { error: `At most ${n} symbols, one per channel.` };
  return { pattern: pad(symbols, n) };
}

/** A pattern as the field shows it: groups of four, channel 0 first. */
export function showPattern(pattern: string): string {
  return pattern.replace(/(.{4})(?=.)/g, "$1 ");
}

/** A trigger position inside the range the device allows now (it shrinks with the sample depth). */
export const clampPosition = (value: number, min: number, max: number) => Math.min(max, Math.max(min, Math.round(value)));
