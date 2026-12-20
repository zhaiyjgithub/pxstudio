// Commands: what the app can do, once. The menu, the toolbar and the
// shortcuts all call the same function (design doc 6.2), so a label,
// a check mark or a disabled state is never defined twice.
import { keymap } from "nsh";
import type { IconName } from "../ui";
import { act } from "../store/act";
import { requestStep } from "../features/search/steps";
import type { Core } from "../store/core";
import { aboutOf } from "../features/about/about";
import { filesOf } from "../features/files/files";
import { labelsOf } from "../features/files/names";
import { settingsOf } from "../features/settings/settings";
import type { Appearance } from "../store/prefs";
import { sidebarSpecs } from "./panels";
/** How many recent files the File menu lists. */
export const recentSlots = 5;
export interface Command {
  id: string;
  label: string;
  /** The keys, `nsh/keymap` style (`"mod+r"`); the menu item carries it. */
  shortcut?: string;
  /** What `shortcut` is until the user changes it. */
  readonly defaultShortcut?: string;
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
  /** The bottom dock (the lists). */
  listsOpen: () => boolean;
  toggleLists: () => void;
  /** The sidebar's shown panel, or `null`. */
  sidebarPanel: () => string | null;
  /** Shows `id` in the sidebar; `null` hides it. */
  showSidebar: (id: string | null) => void;
  /** Hides the sidebar, or shows its last panel. */
  toggleSidebar: () => void;
  resetLayout: () => void;
  appearance: () => Appearance;
  setAppearance: (a: Appearance) => void;
}
/** Whether the user can give the command other keys: all but the recent-file slots. */
export const isBindable = (id: string) => !id.startsWith("file.recent.") && id !== "file.clearRecent";

export function createCommands(core: Core, shell: ShellActions): Record<string, Command> {
  const ready = () => core.session() !== undefined;
  const files = filesOf(core);
  const settings = settingsOf(core);
  const about = aboutOf(core);
  const defs: Command[] = [
    { id: "file.open", label: "Open…", shortcut: "mod+o", icon: "folder-open", enabled: files.canOpen, run: files.showOpen },
    { id: "file.save", label: "Save Data…", shortcut: "mod+s", icon: "save", enabled: files.canWrite, run: files.showSave },
    { id: "file.export", label: "Export Data…", shortcut: "mod+e", icon: "download", enabled: files.canWrite, run: files.showExport },
    // The recent files, a slot each: the menu shows the ones in use.
    ...Array.from({ length: recentSlots }, (_, i): Command => ({
      id: `file.recent.${i}`,
      get label() {
        return labelsOf(files.recent().slice(0, recentSlots))[i] ?? "";
      },
      enabled: () => files.canOpen() && files.recent()[i] !== undefined,
      run: () => {
        const path = files.recent()[i];
        if (path) files.requestOpen(path);
      },
    })),
    { id: "file.clearRecent", label: "Clear Menu", enabled: () => files.recent().length > 0, run: files.clearRecent },
    { id: "app.settings", label: "Settings…", shortcut: "mod+,", icon: "settings", run: settings.show },
    { id: "app.about", label: "About PXStudio", icon: "info", run: about.show },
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
      run: () => {
        if (!core.running()) files.captureStarted();
        core.toggleCapture();
      },
    },
    {
      id: "capture.clearTrigger",
      label: "Clear Trigger",
      // A simple trigger with no condition: captures start at once.
      enabled: () => {
        const t = core.trigger();
        return ready() && !core.running() && !!t?.capabilities.editable && t.logic.mode === "simple" && /[^X]/.test(t.logic.simple);
      },
      run: () => {
        const t = core.trigger();
        if (!t) return;
        const { minPosition, maxPosition } = t.capabilities;
        const position = Math.min(maxPosition, Math.max(minPosition, t.logic.position));
        act(core.session()?.setLogicTrigger({ ...t.logic, position, simple: "X".repeat(t.logic.simple.length) }));
      },
    },
    {
      id: "search.next",
      label: "Find Next",
      shortcut: "f3",
      enabled: () => ready() && !core.running() && core.sampleConfig()?.workMode === "logic" && !!core.capture()?.haveData,
      run: () => {
        shell.showSidebar("search");
        requestStep(true);
      },
    },
    {
      id: "search.previous",
      label: "Find Previous",
      shortcut: "shift+f3",
      enabled: () => ready() && !core.running() && core.sampleConfig()?.workMode === "logic" && !!core.capture()?.haveData,
      run: () => {
        shell.showSidebar("search");
        requestStep(false);
      },
    },
    {
      id: "capture.instant",
      label: "Instant Capture",
      shortcut: "mod+shift+r",
      enabled: () => ready() && !core.running(),
      run: () => {
        files.captureStarted();
        act(core.session()?.start(true));
      },
    },
    { id: "view.zoomIn", label: "Zoom In", shortcut: "mod+plus", icon: "zoom-in", enabled: ready, run: () => void core.session()?.zoomAnimated(1) },
    { id: "view.zoomOut", label: "Zoom Out", shortcut: "mod+minus", icon: "zoom-out", enabled: ready, run: () => void core.session()?.zoomAnimated(-1) },
    { id: "view.fit", label: "Zoom to Fit", shortcut: "mod+0", icon: "maximize-2", enabled: ready, run: () => void core.session()?.zoomFit() },
    {
      id: "view.sidebar",
      label: "Sidebar",
      shortcut: "mod+b",
      icon: "panel-right",
      checked: () => shell.sidebarPanel() !== null,
      run: shell.toggleSidebar,
    },
    {
      id: "view.lists",
      label: "Lists",
      shortcut: "mod+j",
      icon: "panel-bottom",
      checked: () => shell.listsOpen(),
      run: shell.toggleLists,
    },
    ...sidebarSpecs.map(
      (p, i): Command => ({
        id: `sidebar.${p.id}`,
        label: p.title,
        shortcut: `mod+alt+${i + 1}`,
        icon: p.icon,
        checked: () => shell.sidebarPanel() === p.id,
        run: () => shell.showSidebar(p.id),
      }),
    ),
    { id: "view.resetLayout", label: "Reset Layout", run: shell.resetLayout },
  ];
  // The keys follow what the user set in Settings (read each time the menu and the hints build).
  for (const c of defs) {
    if (!isBindable(c.id)) continue;
    const fallback = c.shortcut;
    Object.defineProperties(c, {
      defaultShortcut: { value: fallback, enumerable: true },
      shortcut: { get: () => settings.shortcutOf(c.id, fallback), enumerable: true },
    });
  }
  return Object.fromEntries(defs.map((c) => [c.id, c]));
}
/** A shortcut as hints show it where the app runs (`⌘R`, `Ctrl+R`). */
export function shortcutLabel(shortcut?: string): string | undefined {
  if (!shortcut) return undefined;
  try {
    return keymap.label(shortcut);
  } catch {
    return undefined;
  }
}
