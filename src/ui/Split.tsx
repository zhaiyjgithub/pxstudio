// `Split` and `SplitPanel`: panels side by side that the user resizes by
// dragging the hairline between them, drawn as nsh-shadcn's Resizable. It is
// nsh/base's ResizablePanelGroup, which nsh-shadcn's Resizable is built on but
// does not pass through: a panel that keeps its size as the window
// resizes (`fixed`, a sidebar) and one that hides (`visible`).
import { type JSX } from "nsh";
import { ResizablePanel, ResizablePanelGroup } from "nsh/base";
import { motionClass } from "./motion";
export interface SplitProps {
  /** `horizontal` (default): side by side. */
  axis?: "horizontal" | "vertical";
  /** What screen readers say for each handle: what dragging it resizes. */
  handleLabel: string;
  /** Layout only. */
  class?: string;
  testID?: string;
  children?: JSX.Element;
  /** A drag moved a handle: each visible panel's size, in points. */
  onResize?: (event: { sizes: number[] }) => void;
}
export function Split(props: SplitProps) {
  return (
    <ResizablePanelGroup
      axis={props.axis ?? "horizontal"}
      class={props.class}
      testID={props.testID}
      handleClass={`bg-border group-hover:bg-ring group-active:bg-ring ${motionClass.wash}`}
      handleAccessibilityLabel={props.handleLabel}
      onResize={props.onResize}
    >
      {props.children}
    </ResizablePanelGroup>
  );
}
export interface SplitPanelProps {
  /** Its size along the split, in points; without one it takes the rest. */
  size?: number | null;
  minSize?: number;
  maxSize?: number | null;
  /** It keeps its size as the split grows or shrinks (a sidebar). */
  fixed?: boolean;
  /** Shown (default true); a hidden panel gives its space to the others. */
  visible?: boolean;
  /** Layout only. */
  class?: string;
  testID?: string;
  children?: JSX.Element;
  onResize?: (event: { size: number }) => void;
}
export function SplitPanel(props: SplitPanelProps) {
  return (
    <ResizablePanel
      size={props.size}
      minSize={props.minSize}
      maxSize={props.maxSize}
      fixed={props.fixed ?? false}
      visible={props.visible ?? true}
      class={props.class}
      testID={props.testID}
      onResize={props.onResize}
    >
      {props.children}
    </ResizablePanel>
  );
}
