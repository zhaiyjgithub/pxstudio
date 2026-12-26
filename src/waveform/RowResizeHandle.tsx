// The drag handle on a channel lane's bottom edge: hover shows the resize
// pointer, dragging up or down sets the lane's height (a multiplier of its
// base size, `rows.ts`). It sits on the lane in the waveform and on its
// header, so both ends of the row resize it.
import { PanResponder, View } from "nsh";
import { t } from "../i18n";
import { baseHeight, scaleFor, type RowHeights } from "./rows";
import type { WaveLane } from "./lanes";

/** The grab band's height in points, centered on the lane's bottom edge. */
export const HANDLE = 8;

export function RowResizeHandle(props: { lane: WaveLane; heights: RowHeights; testID?: string; class?: string; style?: Record<string, unknown> }) {
  let start = 0;
  const base = () => baseHeight(props.lane.kind);
  const apply = (dy: number, save: boolean) => props.heights.setScale(props.lane.channel!, scaleFor(start + dy, base()), save);
  const responder = PanResponder.create({
    onStartShouldSetPanResponder: () => true,
    onPanResponderTerminationRequest: () => false,
    onPanResponderGrant: () => {
      start = props.lane.height;
    },
    onPanResponderMove: (_e, g) => apply(g.dy, false),
    onPanResponderRelease: (_e, g) => apply(g.dy, true),
    onPanResponderTerminate: () => props.heights.persist(),
  });
  return (
    <View
      testID={props.testID}
      accessibilityLabel={t("wave.resizeHeight", { name: props.lane.label })}
      class={props.class}
      style={{ position: "absolute", left: 0, right: 0, height: HANDLE, cursor: "row-resize", ...props.style }}
      {...responder.panHandlers}
    />
  );
}
