// `AppMenuBar`: the application menu (`Menu.setApplicationMenu`) drawn as a
// bar in the app's own title bar on Windows and Linux, styled as
// nsh-shadcn's Menubar (its triggers, popups, items and shortcuts). On
// macOS, whose menu bar is the system's, it draws nothing, so the shell can
// place it unconditionally.
import { MenuBar } from "nsh/base";

export interface AppMenuBarProps {
  /** Layout only. */
  class?: string;
  testID?: string;
}

// nsh-shadcn menus/menubar.rs and menus/menu_common.rs, at 24pt triggers
// so the bar fits a compact title bar.
const TITLE =
  "h-6 flex-row items-center rounded-sm px-2 text-sm font-medium text-foreground " +
  "hover:bg-accent aria-expanded:bg-accent aria-expanded:text-accent-foreground " +
  "focus-visible:ring-[3px] focus-visible:ring-ring/50";
const POPUP =
  "min-w-48 rounded-md border border-border bg-popover p-1 text-popover-foreground shadow-md";
const ITEM =
  "h-7 flex-row items-center gap-2 rounded-sm px-2 text-sm text-popover-foreground " +
  "hover:bg-accent focus:bg-accent focus:text-accent-foreground " +
  "checked:font-medium disabled:opacity-50";

export function AppMenuBar(props: AppMenuBarProps) {
  return (
    <MenuBar
      class={`flex-row items-center gap-0.5 ${props.class ?? ""}`}
      testID={props.testID}
      titleClass={TITLE}
      popupClass={POPUP}
      itemClass={ITEM}
      shortcutClass="ms-auto ps-4 text-xs text-muted-foreground"
      checkClass="size-3.5 text-foreground"
      separatorClass="-mx-1 my-1 h-px bg-border"
    />
  );
}
