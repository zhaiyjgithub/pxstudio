// Row heights of the waveform's channel lanes: a view preference per channel
// (Auto, 1X, 2X, 4X, 8X of the lane's base size), kept in `Storage`. It is
// TSX state because the bridge has no per-channel view data; persisting it in
// the session file needs core (DESIGN.md, Waveform interaction).
import { signal, Storage, type Accessor } from "nsh";
import type { DecoderState, TraceInfo } from "pxstudio-core";
import { t } from "../i18n";
import { type ChannelHeights, defaultLaneSizes, type LaneSizes, shownRows } from "./lanes";

/** Auto, or a multiplier of the lane's base size: the menu's 1X..8X, or any value between `minScale` and `maxScale` that a drag on the lane's edge sets. */
export type HeightChoice = "auto" | number;
export const heightChoices: readonly HeightChoice[] = ["auto", 1, 2, 4, 8];
export const minScale = 0.5;
export const maxScale = 8;
/** The multiplier for a lane dragged to `height` points: its base size `base`, clamped and rounded to 0.01. */
export const scaleFor = (height: number, base: number) => Math.round(Math.min(maxScale, Math.max(minScale, height / base)) * 100) / 100;
/** A lane's base size: what 1X is. */
export const baseHeight = (kind: "logic" | "decode" | "analog" | "dso" | "math", sizes: LaneSizes = defaultLaneSizes) =>
  kind === "logic" ? sizes.logic : sizes.analog;
export const heightLabel = (c: HeightChoice) => (c === "auto" ? t("wave.heightAuto") : `${c}X`);

const storageKey = "waveform.rowHeights";

export type HeightChoices = Readonly<Record<number, HeightChoice>>;

export function parseChoices(text: string | null): HeightChoices {
  if (!text) return {};
  try {
    const raw = (JSON.parse(text) as { heights?: unknown } | null)?.heights;
    if (!raw || typeof raw !== "object") return {};
    const out: Record<number, HeightChoice> = {};
    for (const [k, v] of Object.entries(raw)) {
      if (typeof v === "number" && v >= minScale && v <= maxScale && Number.isInteger(Number(k))) out[Number(k)] = v;
    }
    return out;
  } catch {
    return {};
  }
}

/** The lane heights in points: a channel with a multiplier is that many times
 * its base size; the Auto channels share the viewport height left over (the
 * ruler, decode lanes and the fixed channels come off first), each clamped to
 * 1X..8X of its base. A math lane (`mathLane`) is fixed at the analog size. Without a known viewport height Auto is 1X. */
export function channelHeights(
  traces: readonly TraceInfo[],
  decoders: readonly DecoderState[],
  choices: HeightChoices,
  viewHeight: number,
  sizes: LaneSizes = defaultLaneSizes,
  mathLane = false,
): ChannelHeights {
  const base = (t: TraceInfo) => (t.kind === "logic" ? sizes.logic : sizes.analog);
  const enabled = traces.filter((t) => t.enabled);
  const out: Record<number, number> = {};
  let free = viewHeight - sizes.top;
  for (const d of decoders) free -= shownRows(d).length * sizes.decode;
  // The math lane is a fixed analog-size lane.
  if (mathLane) free -= sizes.analog;
  const auto: TraceInfo[] = [];
  for (const t of enabled) {
    const c = choices[t.index] ?? "auto";
    if (c === "auto") auto.push(t);
    else {
      out[t.index] = Math.round(base(t) * c);
      free -= out[t.index];
    }
  }
  const share = viewHeight > 0 && auto.length > 0 ? free / auto.length : 0;
  for (const t of auto) out[t.index] = Math.round(Math.min(base(t) * 8, Math.max(base(t), share)));
  return out;
}

export interface RowHeights {
  choices: Accessor<HeightChoices>;
  choiceOf: (channel: number) => HeightChoice;
  set: (channel: number, choice: HeightChoice) => void;
  /** Sets a multiplier; `save` false keeps it in memory only (while a drag runs). */
  setScale: (channel: number, scale: number, save?: boolean) => void;
  /** Writes the current choices to storage (the end of a drag). */
  persist: () => void;
  reset: (channel: number) => void;
  resetAll: () => void;
}

export function createRowHeights(): RowHeights {
  const choices = signal<HeightChoices>({});
  // Storage answers asynchronously: a change made before it does is kept.
  let touched = false;
  void Storage.getItem(storageKey).then((text) => {
    if (!touched) choices.set(parseChoices(text));
  });
  const save = (next: HeightChoices) => {
    touched = true;
    choices.set(next);
    void Storage.setItem(storageKey, JSON.stringify({ heights: next }));
  };
  return {
    choices,
    choiceOf: (channel) => choices()[channel] ?? "auto",
    set: (channel, choice) => {
      const next = { ...choices() };
      if (choice === "auto") delete next[channel];
      else next[channel] = choice;
      save(next);
    },
    setScale: (channel, scale, persist = true) => {
      const next = { ...choices(), [channel]: scale };
      if (persist) save(next);
      else {
        touched = true;
        choices.set(next);
      }
    },
    persist: () => save(choices()),
    reset: (channel) => {
      if (choices()[channel] === undefined) return;
      const next = { ...choices() };
      delete next[channel];
      save(next);
    },
    resetAll: () => save({}),
  };
}

/** The app's row heights. */
export const rowHeights = createRowHeights();
