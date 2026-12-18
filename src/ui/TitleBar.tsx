// `TitleBar`: the row of the app's own title bar (a window with
// `titleBar: { style: "hidden" }`). Dragging it moves the window, double
// clicking does what the system's title bar does, and the controls inside it
// still take their presses. NSH pads it where the system's window buttons
// overlap it (macOS's traffic lights, Windows' caption buttons).
import { type JSX } from "nsh";
import { TitleBar as BaseTitleBar } from "nsh/base";
export interface TitleBarProps {
  /** What it holds: the app name, the menu, the session, global actions. */
  children?: JSX.Element;
  /** Layout only. */
  class?: string;
  testID?: string;
}
export function TitleBar(props: TitleBarProps) {
  return (
    <BaseTitleBar
      testID={props.testID}
      class={`h-10 shrink-0 items-center gap-2 border-b border-border bg-background text-foreground ${props.class ?? ""}`}
    >
      {props.children}
    </BaseTitleBar>
  );
}
