// The waveform (design 5.2): the `pxstudio/waveform` GPU renderer of
// `ext/pxstudio-wave`, with its pointer input wired to the session.
//
// State stays in Rust: the viewport, cursors and data are the session's,
// and the renderer reads them itself every frame. This component only
// forwards intents (wheel, drag, hover, context menu) to `Session` methods
// and passes the renderer what TSX owns: the lane layout, the theme's
// colors and the pointer's position.
import { type ContextMenuEvent, gpuView, type JSX, PanResponder, type Point, resource, signal, View } from "nsh";
import type { Session } from "pxstudio-core";

import { type WaveLane, yLanes } from "./lanes";

import type { WavePalette } from "../ui";
import { t } from "../i18n";

/** The renderer's colors: `wavePalette()` from `src/ui`, read from the theme tokens. */
export type { WavePalette };

/** What a frame cost (the renderer's `frame` event). */
export interface WaveFrameStats {
  buildMs: number;
  encodeMs: number;
  rects: number;
  labels: number;
}

/** A context menu asked for over the waveform. */
export interface WaveContextMenu {
  /** Where, in the window: `Menu.popup(items, pagePosition)`. */
  pagePosition: Point;
  /** The x in the waveform (points) and the sample there. */
  x: number;
  sample: number;
  /** The time cursor under the pointer, or `null`. */
  cursor: number | null;
  /** The pointer's y in the waveform (points). */
  y: number;
  /** The Y (voltage) cursor within reach of the pointer, or `null`. */
  yCursor: number | null;
  /** The analog or oscilloscope channel whose lane (with a value axis) is under the pointer, and the volts there; `null` over any other lane. */
  channel: number | null;
  volts: number | null;
}

/** The hover pulse measure the renderer draws: arrows along a logic lane's middle (`y`, layout points) from the
 * edge before the pointer to the next edge (`mid`) and on to the one after (`end`), in samples. */
export interface WavePulse {
  y: number;
  start: number;
  mid: number;
  end?: number;
}

/** The annotation to mark with a triangle under its box: the decoder's instance id and its first and last sample. */
export interface WaveAnnMark {
  decoder: string;
  start: number;
  end: number;
}

/** What the renderer draws: the lanes on the time axis, the FFT spectrum or the XY plot. */
export type WaveView = "time" | "spectrum" | "xy";
/** Where the ruler's zero is: the capture start or the trigger (the start without one). */
export type WaveTimeOrigin = "start" | "trigger";
type RendererProps = {
  session: number;
  layout: WaveLane[];
  palette: WavePalette;
  hoverX: number | null;
  hoverY: number | null;
  hoverMeasure: boolean;
  annMark: WaveAnnMark | null;
  ruler: number;
  scrollY: number;
  viewMix: number;
  stats: boolean;
  view: WaveView;
  traceColor: string | null;
  marker: number | null;
  outOfRange: string;
  timeOrigin: WaveTimeOrigin;
  pulse: WavePulse | null;
  zoomHint: string;
  unshown: string;
  laneTint: boolean;
  midline: boolean;
};

const WaveRenderer = gpuView<RendererProps, { frame: WaveFrameStats }>("pxstudio/waveform", {
  props: [
    "session",
    "layout",
    "palette",
    "hoverX",
    "hoverY",
    "hoverMeasure",
    "annMark",
    "ruler",
    "scrollY",
    "viewMix",
    "stats",
    "view",
    "traceColor",
    "marker",
    "outOfRange",
    "timeOrigin",
    "pulse",
    "zoomHint",
    "unshown",
    "laneTint",
    "midline",
  ],
  events: ["frame"],
});

export interface WaveformProps {
  session: Session;
  lanes: WaveLane[];
  palette: WavePalette;
  /** What to draw (`"time"` when left out). The spectrum zooms and pans through `fftZoom`/`fftPan`; the XY plot takes no pointer input. */
  view?: WaveView;
  /** The spectrum's and the XY plot's color, `#rrggbbaa` (the palette's when left out). */
  traceColor?: string;
  /** The search hit to mark (a sample): a line and a ruler triangle; none when `null` or left out. */
  marker?: number | null;
  /** The hover pulse measure to draw (PXTOOL's arrows between a pulse's edges); none when `null` or left out. */
  pulse?: WavePulse | null;
  /** Show the value under the pointer on analog and oscilloscope lanes (PXTOOL's floating measurement); off when left out. */
  hoverMeasure?: boolean;
  /** The annotation the protocol list selected: a triangle under it; none when `null` or left out. */
  annMark?: WaveAnnMark | null;
  /** Where the ruler counts from (`"start"` when left out). */
  timeOrigin?: WaveTimeOrigin;
  /** The ruler's height in points (24 when left out). */
  ruler?: number;
  /** How far the lanes are scrolled up, in points (0 when left out). */
  scrollY?: number;
  /** Alt + wheel: scroll the lanes by this many points (the wheel alone zooms). */
  onScrollY?: (dy: number) => void;
  /** Report each frame's cost through `onFrame`. */
  stats?: boolean;
  onFrame?: (stats: WaveFrameStats) => void;
  onContextMenu?: (e: WaveContextMenu) => void;
  /** A drag started on the time cursor with this key. */
  onCursorPick?: (key: number) => void;
  /** A drag started on the Y cursor with this key. */
  onYCursorPick?: (key: number) => void;
  /** Where the mouse is over the waveform (points), `null` once it leaves. A drag reports `dragging`. */
  onPointer?: (p: { x: number; y: number; dragging: boolean } | null) => void;
  /** Controls drawn over the waveform (absolutely placed); the pointer over them still counts as over the waveform. */
  children?: JSX.Element;
  class?: string;
  testID?: string;
  /** What screen readers call it ("Waveform" when left out). */
  accessibilityLabel?: string;
}

/** The session's waveform: wheel zooms around the pointer (Shift pans,
 * Ctrl/⌘ zooms finely, Alt scrolls the lanes), a drag pans or moves the cursor under it (a Y cursor
 * moves with the pointer's height), and a
 * secondary click asks for a context menu. */
export function Waveform(props: WaveformProps) {
  const hoverX = signal<number | null>(null);
  const hoverY = signal<number | null>(null);
  const view = () => props.view ?? "time";
  const width = signal(1);
  // The spectrum's drag: the last dx, so each move pans by its own part.
  let lastDx = 0;
  const viewMix = resource(() => props.session.viewMix());

  // The analog lanes where the pointer is: the layout less the lane scroll.
  const pointerLanes = () => yLanes(props.lanes, props.scrollY ?? 0);

  const responder = PanResponder.create({
    onStartShouldSetPanResponder: () => view() !== "xy",
    onPanResponderGrant: (e) => {
      if (view() === "spectrum") {
        lastDx = 0;
        return;
      }
      const hit = props.session.dragStart(e.locationX, e.locationY, pointerLanes());
      if (hit.yCursor !== undefined && hit.yCursor !== null) props.onYCursorPick?.(hit.yCursor);
      else if (hit.cursor !== undefined && hit.cursor !== null) props.onCursorPick?.(hit.cursor);
    },
    onPanResponderMove: (_e, g) => {
      if (view() === "spectrum") {
        // Dragging right moves the picture right: the view moves left.
        const d = g.dx - lastDx;
        lastDx = g.dx;
        if (d !== 0) void props.session.fftPan(-d / width()).catch(() => {});
      } else props.session.dragMove(g.dx, g.dy);
    },
    onPanResponderRelease: () => view() === "time" && props.session.dragEnd(),
    onPanResponderTerminate: () => view() === "time" && props.session.dragEnd(),
  });
  // The spectrum's wheel: one notch of a mouse wheel is one step, a trackpad
  // sums to a step per 40 points; Shift pans by the points moved.
  const spectrumWheel = (e: { position: { x: number }; delta: { x: number; y: number }; deltaMode?: string; modifiers: { shift: boolean } }) => {
    const w = width();
    if (e.modifiers.shift) {
      const d = e.delta.x !== 0 ? e.delta.x : e.delta.y;
      if (d !== 0) void props.session.fftPan(d / w).catch(() => {});
      return;
    }
    const steps = e.deltaMode === "lines" ? -e.delta.y : -e.delta.y / 40;
    if (steps !== 0) void props.session.fftZoom(steps, Math.min(1, Math.max(0, e.position.x / w))).catch(() => {});
  };

  const timeWheel = (e: Parameters<typeof spectrumWheel>[0] & { modifiers: { alt: boolean; control: boolean; platform: boolean } }) =>
    e.modifiers.alt
      ? props.onScrollY?.(e.delta.y)
      : props.session.wheel({
          x: e.position.x,
          dx: e.delta.x,
          dy: e.delta.y,
          lines: e.deltaMode === "lines",
          fine: e.modifiers.control || e.modifiers.platform,
          pan: e.modifiers.shift,
        });
  const contextMenu = (e: ContextMenuEvent) => {
    const hit = props.session.hitTest(e.position.x, e.position.y, pointerLanes());
    props.onContextMenu?.({
      pagePosition: e.pagePosition,
      x: e.position.x,
      sample: hit.sample,
      cursor: hit.cursor ?? null,
      y: e.position.y,
      yCursor: hit.yCursor ?? null,
      channel: hit.channel ?? null,
      volts: hit.volts ?? null,
    });
  };

  // A plain view owns the box, its pointer input and its test id; the GPU
  // view inside only draws.
  return (
    <View
      class={props.class}
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel ?? t("panel.waveform")}
      accessibilityValue={props.marker != null ? { text: t("wave.searchHit", { sample: props.marker }) } : undefined}
      onLayout={(e) => {
        const w = Math.max(1, Math.round(e.bounds.size.width));
        width.set(w);
        // Only the time view sets the session's viewport width.
        if (view() === "time") void props.session.setViewWidth(w);
      }}
      onPress={(e) => {
        if (e.clickCount !== 2) return;
        if (view() === "spectrum") void props.session.fftZoomFit().catch(() => {});
        // PXTOOL: a double click on the time ruler puts a cursor there.
        else if (view() === "time" && e.position.y < (props.ruler ?? 24)) {
          const hit = props.session.hitTest(e.position.x, e.position.y, pointerLanes());
          void props.session.addCursor(hit.sample);
        }
      }}
      onWheel={(e) => (view() === "time" ? timeWheel(e) : view() === "spectrum" ? spectrumWheel(e) : undefined)}
      onMouseMove={(e) => {
        hoverX.set(e.position.x);
        hoverY.set(e.position.y);
        props.onPointer?.({ x: e.position.x, y: e.position.y, dragging: e.pressedButton != null });
      }}
      onMouseLeave={() => {
        hoverX.set(null);
        hoverY.set(null);
        props.onPointer?.(null);
      }}
      onContextMenu={(e) => view() === "time" && contextMenu(e)}
      {...responder.panHandlers}
    >
      <WaveRenderer
        class="flex-1"
        session={props.session.renderHandle}
        layout={props.lanes}
        palette={props.palette}
        hoverX={hoverX()}
        hoverY={hoverY()}
        hoverMeasure={view() === "time" && (props.hoverMeasure ?? false)}
        annMark={view() === "time" ? (props.annMark ?? null) : null}
        ruler={props.ruler ?? 24}
        scrollY={props.scrollY ?? 0}
        viewMix={viewMix() ?? 1}
        stats={props.stats ?? false}
        view={view()}
        traceColor={props.traceColor ?? null}
        marker={view() === "time" ? (props.marker ?? null) : null}
        outOfRange={t("wave.outOfRange")}
        timeOrigin={props.timeOrigin ?? "start"}
        pulse={view() === "time" ? (props.pulse ?? null) : null}
        zoomHint={t("wave.zoomHint")}
        unshown={t("wave.unshown")}
        laneTint
        midline
        onFrame={(s) => props.onFrame?.(s)}
      />
      {props.children}
    </View>
  );
}
