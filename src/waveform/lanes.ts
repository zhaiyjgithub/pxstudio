// The waveform's lanes: what each horizontal band of the renderer shows,
// laid out from the session's traces and decoders. The trace headers (P5)
// use the same layout, so headers and lanes line up.
import type { ChannelConfig, DecoderState, FunctionState, TraceInfo, YLane } from "pxstudio-core";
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
  /** The values at the lane's bottom and top in volts (analog and dso lanes with a channel setting): the renderer draws a value axis from them. */
  axis?: { min: number; max: number };
  /** A decode lane's decoder by order: its lanes are tinted with `decode-(slot % 8 + 1)`, the header swatch's color. */
  slot?: number;
  /** What the header shows. */
  label: string;
}

/** Vertical divisions of an analog or oscilloscope channel's range. */
export const verticalDivisions = 10;

/** The volts at the bottom and top of a channel's lane: the range is ten
 * divisions of `vdivMv`, and the zero line sits where `offset` is in the
 * offset range (the middle of the range is the middle of the lane). */
export function channelAxis(c: Pick<ChannelConfig, "vdivMv" | "offset" | "offsetMin" | "offsetMax">): { min: number; max: number } | undefined {
  const span = (verticalDivisions * c.vdivMv) / 1000;
  if (!(span > 0)) return undefined;
  const room = c.offsetMax - c.offsetMin;
  const zero = room > 0 ? Math.min(1, Math.max(0, (c.offset - c.offsetMin) / room)) : 0.5;
  return { min: -zero * span, max: (1 - zero) * span };
}

/**
 * The analog and oscilloscope lanes that have a value axis, as the pointer's hit test takes them:
 * where each is on screen (`scrollY` points scrolled up) and what its bottom and top mean in volts.
 * Y cursors live on these lanes only.
 */
export function yLanes(lanes: readonly WaveLane[], scrollY = 0): YLane[] {
  const out: YLane[] = [];
  for (const l of lanes) {
    if ((l.kind === "analog" || l.kind === "dso") && l.channel !== undefined && l.axis) {
      out.push({ channel: l.channel, top: l.y - scrollY, height: l.height, min: l.axis.min, max: l.axis.max });
    }
  }
  return out;
}

export interface LaneSizes {
  /** Where the first lane starts: below the ruler. */
  top: number;
  logic: number;
  analog: number;
  decode: number;
}

export const defaultLaneSizes: LaneSizes = { top: 24, logic: 28, analog: 96, decode: 22 };

/** A decoder's rows on the waveform, as PXTOOL's decode trace draws them
 * (DecodeTrace::paint_mid): for each layer (the decoder, then its stacked
 * decoders) that is shown, its shown lanes that have annotations; a hidden
 * layer is one empty row (index `-(layer + 1)`) titled with its name. When
 * nothing comes out (no annotations yet), its first shown lane, else one
 * empty row titled with the decoder's name, so no hidden row is named.
 * `index` is `DecoderState.lanes[].index`. */
export function shownRows(d: DecoderState): { index: number; title: string }[] {
  const rows: { index: number; title: string }[] = [];
  const layers = [{ name: d.name, shown: d.shown }, ...d.stack];
  layers.forEach((layer, n) => {
    if (!layer.shown) {
      rows.push({ index: -(n + 1), title: layer.name });
      return;
    }
    for (const l of d.lanes) {
      if (l.layer === n && l.shown && l.count > 0) rows.push({ index: l.index, title: l.title });
    }
  });
  if (rows.length === 0 && d.lanes.length > 0) {
    // Every layer is shown here (a hidden one gave a row).
    const first = d.lanes.find((l) => l.shown);
    rows.push(first ? { index: first.index, title: first.title } : { index: -1, title: d.name });
  }
  return rows;
}

/** The height of each lane's channel in points, by channel index. */
export type ChannelHeights = Readonly<Record<number, number>>;

/** Enabled traces top to bottom, then each decoder's rows on the waveform
 * (`shownRows`: PXTOOL's decode trace rows). A channel's lane is
 * `heights[channel]` tall when given, else the size of its kind. With math on
 * (and XY off) a math lane of the analog size follows the traces. */
export function layoutLanes(
  traces: readonly TraceInfo[],
  decoders: readonly DecoderState[],
  sizes: LaneSizes = defaultLaneSizes,
  heights: ChannelHeights = {},
  functions?: Pick<FunctionState, "math" | "xy">,
  configs: readonly ChannelConfig[] = [],
): WaveLane[] {
  const lanes: WaveLane[] = [];
  let y = sizes.top;
  for (const t of traces) {
    if (!t.enabled) continue;
    const height = heights[t.index] ?? (t.kind === "logic" ? sizes.logic : sizes.analog);
    const config = t.kind === "logic" ? undefined : configs.find((c) => c.index === t.index && c.enabled);
    lanes.push({
      kind: t.kind,
      y,
      height,
      channel: t.index,
      color: t.color || undefined,
      axis: config && channelAxis(config),
      label: t.name,
    });
    y += height;
  }
  // The math channel follows the traces; the XY plot shows no lanes at all.
  if (functions?.math.enabled && !functions.xy.enabled) {
    lanes.push({ kind: "math", y, height: sizes.analog, label: t("fn.math") });
    y += sizes.analog;
  }
  decoders.forEach((d, slot) => {
    for (const r of shownRows(d)) {
      lanes.push({
        kind: "decode",
        y,
        height: sizes.decode,
        decoder: d.instanceId,
        row: r.index,
        slot,
        label: r.title,
      });
      y += sizes.decode;
    }
  });
  return lanes;
}
