// Commands: what the app can do, once. The menu, the toolbar and the
// shortcuts all call the same function (design doc 6.2), so a label,
// a check mark or a disabled state is never defined twice.
import type { IconName } from "../ui";
import type { Core } from "../store/core";
import type { Appearance } from "../store/prefs";
export interface Command {
  id: string;
  label: string;
  /** The keys, `nsh/keymap` style (`"mod+r"`); the menu item carries it. */
  shortcut?: string;
  icon?: IconName;
  enabled?: () => boolean;
  /** Set for a command that is on or off. */
  checked?: () => boolean;
  run: () => void;
}
/** The shell's own state the commands act on. */
export interface ShellActions {
  panelVisible: (id: string) => boolean;
  togglePanel: (id: string) => void;
  dockOpen: (side: "right" | "bottom") => boolean;
  toggleDock: (side: "right" | "bottom") => void;
  resetLayout: () => void;
  appearance: () => Appearance;
  setAppearance: (a: Appearance) => void;
}
export function createCommands(core: Core, shell: ShellActions): Record<string, Command> {
  const ready = () => core.session() !== undefined;
  const defs: Command[] = [
    {
      id: "capture.toggle",
      // Follows the capture: the menu and the toolbar read it each time they build.
      get label() {
        return core.running() ? "Stop Capture" : "Start Capture";
      },
      get icon(): IconName {
        return core.running() ? "square" : "play";
      },
      shortcut: "mod+r",
      enabled: ready,
      run: core.toggleCapture,
    },
    {
      id: "capture.instant",
      label: "Instant Capture",
      shortcut: "mod+shift+r",
      enabled: () => ready() && !core.running(),
      run: () => void core.session()?.start(true),
    },
    { id: "view.zoomIn", label: "Zoom In", shortcut: "mod+plus", icon: "zoom-in", enabled: ready, run: () => void core.session()?.zoomAnimated(1) },
    { id: "view.zoomOut", label: "Zoom Out", shortcut: "mod+minus", icon: "zoom-out", enabled: ready, run: () => void core.session()?.zoomAnimated(-1) },
    { id: "view.fit", label: "Zoom to Fit", shortcut: "mod+0", icon: "maximize-2", enabled: ready, run: () => void core.session()?.zoomFit() },
    {
      id: "view.rightDock",
      label: "Side Panels",
      shortcut: "mod+alt+r",
      icon: "panel-right",
      checked: () => shell.dockOpen("right"),
      run: () => shell.toggleDock("right"),
    },
    {
      id: "view.bottomDock",
      label: "Lists",
      shortcut: "mod+alt+b",
      icon: "panel-bottom",
      checked: () => shell.dockOpen("bottom"),
      run: () => shell.toggleDock("bottom"),
    },
    { id: "view.resetLayout", label: "Reset Layout", run: shell.resetLayout },
  ];
  return Object.fromEntries(defs.map((c) => [c.id, c]));
}
