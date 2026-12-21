// The waveform's lanes: what each horizontal band of the renderer shows,
// laid out from the session's traces and decoders. The trace headers (P5)
// use the same layout, so headers and lanes line up.
import type { DecoderState, FunctionState, TraceInfo } from "pxstudio-core";
import { t } from "../i18n";

/** A lane as the `pxstudio/waveform` renderer takes it (points). */
export interface WaveLane {
  kind: "logic" | "decode" | "analog" | "dso" | "math";
  y: number;
  height: number;
  /** The channel (logic, analog, dso lanes). */
  channel?: number;
  /** The decoder's instance id and row (decode lanes). */
  decoder?: string;
  row?: number;
  /** The trace's color, `#rrggbbaa`, from the trace data. */
  color?: string;
  /** What the header shows. */
  label: string;
}

export interface LaneSizes {
  /** Where the first lane starts: below the ruler. */
  top: number;
  logic: number;
  analog: number;
  decode: number;
}

export const defaultLaneSizes: LaneSizes = { top: 24, logic: 28, analog: 96, decode: 22 };

/** A decoder's rows that have annotations (or its first row while it has none). */
export function shownRows(d: DecoderState) {
  const rows = d.rows.filter((r) => r.count > 0);
  return rows.length > 0 ? rows : d.rows.slice(0, 1);
}

/** The height of each lane's channel in points, by channel index. */
export type ChannelHeights = Readonly<Record<number, number>>;

/** Enabled traces top to bottom, then each decoder's rows that have
 * annotations (or its first row while it has none). A channel's lane is
 * `heights[channel]` tall when given, else the size of its kind. With math on
 * (and XY off) a math lane of the analog size follows the traces. */
export function layoutLanes(
  traces: readonly TraceInfo[],
  decoders: readonly DecoderState[],
  sizes: LaneSizes = defaultLaneSizes,
  heights: ChannelHeights = {},
  functions?: Pick<FunctionState, "math" | "xy">,
): WaveLane[] {
  const lanes: WaveLane[] = [];
  let y = sizes.top;
  for (const t of traces) {
    if (!t.enabled) continue;
    const height = heights[t.index] ?? (t.kind === "logic" ? sizes.logic : sizes.analog);
    lanes.push({
      kind: t.kind,
      y,
      height,
      channel: t.index,
      color: t.color || undefined,
      label: t.name,
    });
    y += height;
  }
  // The math channel follows the traces; the XY plot shows no lanes at all.
  if (functions?.math.enabled && !functions.xy.enabled) {
    lanes.push({ kind: "math", y, height: sizes.analog, label: t("fn.math") });
    y += sizes.analog;
  }
  for (const d of decoders) {
    for (const r of shownRows(d)) {
      lanes.push({
        kind: "decode",
        y,
        height: sizes.decode,
        decoder: d.instanceId,
        row: r.index,
        label: r.title,
      });
      y += sizes.decode;
    }
  }
  return lanes;
}
