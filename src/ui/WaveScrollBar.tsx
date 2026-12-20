// `WaveScrollBar`: the waveform's scroll bar. A track and a thumb drawn with
// theme tokens; the thumb follows the pointer 1:1 (a drag of the thumb moves
// the content by the same share of its range), a press on the track pages
// toward the pointer, and the arrow keys, Page Up/Down, Home and End scroll
// when it has focus. Controlled: the owner holds the offset (the waveform's
// is the session's, the lanes' is a view signal) and `onScroll` asks for a new
// one, clamped to `0..contentSize - viewSize`.
import { PanResponder, signal, View } from "nsh";
import { motionClass } from "./motion";

export interface WaveScrollBarProps {
  orientation: "horizontal" | "vertical";
  /** The scrollable extent (any unit, the same as `viewSize` and `offset`). */
  contentSize: number;
  /** The visible part of it. */
  viewSize: number;
  /** Where the visible part starts. */
  offset: number;
  onScroll: (offset: number) => void;
  /** Its screen reader name. */
  label: string;
  /** Layout only. */
  class?: string;
  testID?: string;
}

/** The thumb's smallest length (points), so it stays easy to grab. */
const minThumb = 24;

export function WaveScrollBar(props: WaveScrollBarProps) {
  const horizontal = () => props.orientation === "horizontal";
  const track = signal(0);
  const range = () => Math.max(0, props.contentSize - props.viewSize);
  const clamp = (v: number) => Math.min(range(), Math.max(0, v));
  const thumb = () => {
    const t = track();
    if (t <= 0 || props.contentSize <= 0) return 0;
    return Math.min(t, Math.max(minThumb, (t * props.viewSize) / props.contentSize));
  };
  const travel = () => Math.max(0, track() - thumb());
  const thumbPos = () => (range() > 0 ? (clamp(props.offset) / range()) * travel() : 0);
  const scrollable = () => range() > 0 && travel() > 0;

  let origin = 0;
  const thumbResponder = PanResponder.create({
    onStartShouldSetPanResponder: () => scrollable(),
    onPanResponderGrant: () => {
      origin = clamp(props.offset);
    },
    onPanResponderMove: (_e, g) => {
      const d = horizontal() ? g.dx : g.dy;
      props.onScroll(clamp(origin + (d * range()) / travel()));
    },
  });
  const trackResponder = PanResponder.create({
    onStartShouldSetPanResponder: () => scrollable(),
    onPanResponderGrant: (e) => {
      const at = horizontal() ? e.locationX : e.locationY;
      props.onScroll(clamp(props.offset + (at < thumbPos() ? -props.viewSize : props.viewSize)));
    },
  });

  const key = (k: string) => {
    const step = Math.max(1, props.viewSize / 10);
    const next = (
      {
        ArrowLeft: horizontal() ? props.offset - step : null,
        ArrowRight: horizontal() ? props.offset + step : null,
        ArrowUp: horizontal() ? null : props.offset - step,
        ArrowDown: horizontal() ? null : props.offset + step,
        PageUp: props.offset - props.viewSize,
        PageDown: props.offset + props.viewSize,
        Home: 0,
        End: range(),
      } as Record<string, number | null>
    )[k];
    if (next === null || next === undefined) return;
    props.onScroll(clamp(next));
  };

  return (
    <View
      role="scrollbar"
      focusable
      accessibilityLabel={props.label}
      accessibilityValue={{ min: 0, max: Math.round(range()), now: Math.round(clamp(props.offset)) }}
      testID={props.testID}
      onLayout={(e) => track.set(horizontal() ? e.bounds.size.width : e.bounds.size.height)}
      onKeyDown={(e) => key(e.key)}
      class={`bg-muted/40 outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50 ${
        horizontal() ? "h-3 w-full" : "h-full w-3"
      } ${props.class ?? ""}`}
      {...trackResponder.panHandlers}
    >
      <If when={scrollable()}>
        <View
          testID={props.testID ? `${props.testID}:thumb` : undefined}
          style={
            horizontal()
              ? { width: thumb(), height: "100%", marginLeft: thumbPos() }
              : { height: thumb(), width: "100%", marginTop: thumbPos() }
          }
          class={`rounded-full bg-border hover:bg-muted-foreground/50 ${motionClass.wash}`}
          {...thumbResponder.panHandlers}
        />
      </If>
    </View>
  );
}
