// The waveform (design 5.2): the `pxstudio/waveform` GPU renderer of
// `ext/pxstudio-wave`, with its pointer input wired to the session.
//
// State stays in Rust: the viewport, cursors and data are the session's,
// and the renderer reads them itself every frame. This component only
// forwards intents (wheel, drag, hover, context menu) to `Session` methods
// and passes the renderer what TSX owns: the lane layout, the theme's
// colors and the pointer's position.
import { type ContextMenuEvent, gpuView, PanResponder, type Point, resource, signal, View } from "nsh";
import type { Session } from "pxstudio-core";

import type { WaveLane } from "./lanes";

import type { WavePalette } from "../ui";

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
  /** The cursor under the pointer, or `null`. */
  cursor: number | null;
}

type RendererProps = {
  session: number;
  layout: WaveLane[];
  palette: WavePalette;
  hoverX: number | null;
  ruler: number;
  scrollY: number;
  viewMix: number;
  stats: boolean;
};

const WaveRenderer = gpuView<RendererProps, { frame: WaveFrameStats }>("pxstudio/waveform", {
  props: ["session", "layout", "palette", "hoverX", "ruler", "scrollY", "viewMix", "stats"],
  events: ["frame"],
});

export interface WaveformProps {
  session: Session;
  lanes: WaveLane[];
  palette: WavePalette;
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
  /** A drag started on the cursor with this key. */
  onCursorPick?: (key: number) => void;
  class?: string;
  testID?: string;
}

/** The session's waveform: wheel zooms around the pointer (Shift pans,
 * Ctrl/⌘ zooms finely, Alt scrolls the lanes), a drag pans or moves the cursor under it, and a
 * secondary click asks for a context menu. */
export function Waveform(props: WaveformProps) {
  const hoverX = signal<number | null>(null);
  const viewMix = resource(() => props.session.viewMix());

  const responder = PanResponder.create({
    onStartShouldSetPanResponder: () => true,
    onPanResponderGrant: (e) => {
      const hit = props.session.dragStart(e.locationX);
      if (hit.cursor !== undefined && hit.cursor !== null) props.onCursorPick?.(hit.cursor);
    },
    onPanResponderMove: (_e, g) => props.session.dragMove(g.dx),
    onPanResponderRelease: () => props.session.dragEnd(),
    onPanResponderTerminate: () => props.session.dragEnd(),
  });

  const contextMenu = (e: ContextMenuEvent) => {
    const hit = props.session.hitTest(e.position.x);
    props.onContextMenu?.({
      pagePosition: e.pagePosition,
      x: e.position.x,
      sample: hit.sample,
      cursor: hit.cursor ?? null,
    });
  };

  // A plain view owns the box, its pointer input and its test id; the GPU
  // view inside only draws.
  return (
    <View
      class={props.class}
      testID={props.testID}
      accessibilityLabel="Waveform"
      onLayout={(e) => void props.session.setViewWidth(Math.max(1, Math.round(e.bounds.size.width)))}
      onWheel={(e) =>
        e.modifiers.alt
          ? props.onScrollY?.(e.delta.y)
          : props.session.wheel({
              x: e.position.x,
              dx: e.delta.x,
              dy: e.delta.y,
              lines: e.deltaMode === "lines",
              fine: e.modifiers.control || e.modifiers.platform,
              pan: e.modifiers.shift,
            })
      }
      onMouseMove={(e) => hoverX.set(e.position.x)}
      onMouseLeave={() => hoverX.set(null)}
      onContextMenu={contextMenu}
      {...responder.panHandlers}
    >
      <WaveRenderer
        class="flex-1"
        session={props.session.renderHandle}
        layout={props.lanes}
        palette={props.palette}
        hoverX={hoverX()}
        ruler={props.ruler ?? 24}
        scrollY={props.scrollY ?? 0}
        viewMix={viewMix() ?? 1}
        stats={props.stats ?? false}
        onFrame={(s) => props.onFrame?.(s)}
      />
    </View>
  );
}
