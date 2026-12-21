// The Filter panel's draft and status, pure so they test without a device.
import type { GlitchBlock, GlitchChannel, GlitchFilterState } from "pxstudio-core";
export const MIN_THRESHOLD = 1;
export const MAX_THRESHOLD = 9999;
export const DEFAULT_THRESHOLD = 3;
/** The state's rows with the draft's edits laid over them. */
export function draftRows(state: GlitchFilterState | undefined, edits: Record<number, Partial<GlitchChannel>>): GlitchChannel[] {
  return (state?.channels ?? []).map((c) => ({ ...c, ...edits[c.index] }));
}
/** PXTOOL's `any_enabled`: something to do. */
export function anySelected(rows: GlitchChannel[]): boolean {
  return rows.some((r) => r.invert || (r.enabled && r.threshold > 0));
}
function sameRow(a: GlitchChannel, b: GlitchChannel): boolean {
  return a.invert === b.invert && a.enabled === b.enabled && a.threshold === b.threshold && a.mode === b.mode;
}
/** The draft differs from what the core holds. */
export function changed(rows: GlitchChannel[], state: GlitchFilterState | undefined): boolean {
  const held = state?.channels ?? [];
  return rows.some((r) => {
    const h = held.find((c) => c.index === r.index);
    return !h || !sameRow(r, h);
  });
}
/** PXTOOL's `updateApplyEnabled`: data, idle, and something selected or an applied filter to change. */
export function canApply(state: GlitchFilterState | undefined, rows: GlitchChannel[], busy: boolean): boolean {
  if (!state || busy || state.block !== "none") return false;
  return anySelected(rows) || (state.applied && changed(rows, state));
}
const blocked: Record<Exclude<GlitchBlock, "none">, string> = {
  noData: "No data",
  capturing: "Capture is running",
  loop: "Filter unavailable for loop captures",
  notLogic: "The glitch filter is for logic analyzer data",
};
export type Outcome = "none" | "noGlitches";
export function statusText(state: GlitchFilterState | undefined, applying: boolean, outcome: Outcome): string {
  if (applying) return "Applying…";
  if (!state) return "Not applied";
  if (state.block !== "none") return blocked[state.block];
  if (state.applied) {
    const n = state.regions;
    return `Applied (${n} region${n === 1 ? "" : "s"} flipped)`;
  }
  return outcome === "noGlitches" ? "No glitches found" : "Not applied";
}
