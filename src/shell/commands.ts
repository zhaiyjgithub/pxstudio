// Commands: what the app can do, once. The menu, the toolbar and the
// shortcuts all call the same function (design doc 6.2), so a label,
// a check mark or a disabled state is never defined twice.
import { effect, keymap, platform, signal } from "nsh";
import type { IconName } from "../ui";
import { act } from "../store/act";
import { requestStep } from "../features/search/steps";
import type { Core } from "../store/core";
import { aboutOf } from "../features/about/about";
import { exportBlockedReason, requestExportOpen } from "../features/decoder/exportRequest";
import { filesOf } from "../features/files/files";
import { labelsOf } from "../features/files/names";
import { settingsOf } from "../features/settings/settings";
import type { Appearance } from "../store/prefs";
import { addAtCentre, hasActiveCursor, jumpToStart, jumpToTrigger, navCursor, page, removeActive } from "../features/measure/cursors";
import { sidebarSpecs } from "./panels";
/** How many recent files the File menu lists. */
export const recentSlots = 5;
export interface Command {
  id: string;
  label: string;
  /** The keys, `nsh/keymap` style (`"mod+r"`); the menu item carries it. */
  shortcut?: string;
  /** More keys that run it; fixed (not in Settings), and shown nowhere. */
  extraShortcuts?: readonly string[];
  /** The menu does not list it: its keys are bound by `bindCommandKeys` (F-keys and bare keys). */
  keymapOnly?: boolean;
  /** What `shortcut` is until the user changes it. */
  readonly defaultShortcut?: string;
  icon?: IconName;
  /** What it does in the current mode, when `label` alone is not enough (the oscilloscope's zoom steps the time per division). The menu and the toolbar hint show it after the label. */
  readonly hint?: string;
  enabled?: () => boolean;
  /** Set for a command that is on or off. */
  checked?: () => boolean;
  run: () => void;
}
/** The shell's own state the commands act on. */
export interface ShellActions {
  panelVisible: (id: string) => boolean;
  togglePanel: (id: string) => void;
  /** Shows a panel of the bottom dock (a hidden one comes back, the dock opens) and selects it. */
  showPanel: (id: string) => void;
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
/** The label with its hint: `Zoom In: shorter time per division`. */
export const describe = (c: Command) => (c.hint ? `${c.label}: ${c.hint}` : c.label);
/** The bare key that shows each sidebar panel (PXTOOL's T, D, M, R, O). */
const sidebarLetters: Record<string, string> = { device: "o", trigger: "t", measure: "m", decoders: "d", search: "r" };
/** Whether the user can give the command other keys: all but the recent-file slots. */
export const isBindable = (id: string) => !id.startsWith("file.recent.") && id !== "file.clearRecent";

const isFunctionKey = (key: string) => /^f\d+$/.test(key);
/** A key with no modifier that is not an F-key: typing it must reach a text field. */
export const isBareKey = (shortcut: string) => !shortcut.includes("+") && !isFunctionKey(shortcut);
/** A key the application menu can carry as an accelerator (it has a modifier, or is an F-key). */
export const isMenuKey = (shortcut: string) => !isBareKey(shortcut);
/** The key a command's menu item shows and handles: its own, else the first of its extras the menu can carry. */
export function menuKeyOf(c: Command): string | undefined {
  if (c.keymapOnly) return undefined;
  if (c.shortcut && isMenuKey(c.shortcut)) return c.shortcut;
  return c.extraShortcuts?.find(isMenuKey);
}
/**
 * Binds the keys the menu does not carry (bare keys, the keys of commands it does not list, extra
 * keys) with the keymap, and again when Settings changes a command's keys. Bare keys do not fire
 * while a text input has the focus. A command that is disabled does nothing.
 */
export function bindCommandKeys(commands: Record<string, Command>) {
  effect(() => {
    const unbinds: (() => void)[] = [];
    for (const c of Object.values(commands)) {
      const carried = menuKeyOf(c);
      const keys = new Set([c.shortcut, ...(c.extraShortcuts ?? [])].filter((k): k is string => !!k && k !== carried));
      for (const key of keys) {
        try {
          unbinds.push(
            keymap.bind(
              key,
              () => {
                if (c.enabled?.() ?? true) c.run();
              },
              isBareKey(key) ? { when: "notEditing" } : undefined,
            ),
          );
        } catch {
          // A keystroke the system keeps for itself: the command has no key.
        }
      }
    }
    return () => unbinds.forEach((u) => u());
  });
}

export function createCommands(core: Core, shell: ShellActions): Record<string, Command> {
  const ready = () => core.session() !== undefined;
  const files = filesOf(core);
  const settings = settingsOf(core);
  const about = aboutOf(core);
  // The oscilloscope channel whose V/div dial the keys drive (PXTOOL's active dial).
  const dial = signal<number | null>(null);
  const dialConfig = () => {
    const index = dial();
    return index === null ? undefined : core.channelConfigs().find((c) => c.index === index && c.enabled);
  };
  const stepDial = (dir: 1 | -1) => {
    const c = dialConfig();
    if (!c) return;
    const steps = [...c.vdivsMv].sort((a, b) => a - b);
    let at = 0;
    steps.forEach((v, i) => {
      if (Math.abs(v - c.vdivMv) < Math.abs(steps[at] - c.vdivMv)) at = i;
    });
    const next = steps[at + dir];
    if (next !== undefined) act(core.session()?.setChannelConfig(c.index, { vdivMv: next }));
  };
  // The oscilloscope's zoom steps the time per division and fit shows its ten divisions.
  const dso = () => core.sampleConfig()?.workMode === "dso";
  const defs: Command[] = [
    { id: "file.open", label: "Open…", shortcut: "mod+o", icon: "folder-open", enabled: files.canOpen, run: files.showOpen },
    { id: "file.save", label: "Save Data…", shortcut: "mod+s", icon: "save", enabled: files.canWrite, run: files.showSave },
    { id: "file.export", label: "Export Data…", shortcut: "mod+e", icon: "download", enabled: files.canWrite, run: files.showExport },
    {
      id: "file.exportProtocol",
      label: "Export Protocol List…",
      icon: "download",
      enabled: () => ready() && exportBlockedReason(core) === null,
      run: () => {
        shell.showPanel("protocol");
        requestExportOpen();
      },
    },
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
      shortcut: "s",
      extraShortcuts: ["mod+r"],
      enabled: ready,
      run: () => {
        if (!core.running()) files.captureStarted();
        core.toggleCapture();
      },
    },
    {
      id: "capture.start",
      label: "Start",
      shortcut: "f1",
      keymapOnly: true,
      enabled: () => ready() && !core.running(),
      run: () => {
        files.captureStarted();
        core.toggleCapture();
      },
    },
    {
      id: "capture.stop",
      label: "Stop",
      shortcut: "f2",
      keymapOnly: true,
      enabled: () => core.running(),
      run: core.toggleCapture,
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
      shortcut: "mod+g",
      enabled: () => ready() && !core.running() && core.sampleConfig()?.workMode === "logic" && !!core.capture()?.haveData,
      run: () => {
        shell.showSidebar("search");
        requestStep(true);
      },
    },
    {
      id: "search.previous",
      label: "Find Previous",
      shortcut: "mod+shift+g",
      enabled: () => ready() && !core.running() && core.sampleConfig()?.workMode === "logic" && !!core.capture()?.haveData,
      run: () => {
        shell.showSidebar("search");
        requestStep(false);
      },
    },
    {
      id: "capture.instant",
      label: "Instant Capture",
      shortcut: "i",
      extraShortcuts: ["mod+shift+r"],
      enabled: () => ready() && !core.running(),
      run: () => {
        files.captureStarted();
        act(core.session()?.start(true));
      },
    },
    {
      id: "search.focus",
      label: "Find…",
      shortcut: "mod+f",
      run: () => shell.showSidebar("search"),
    },
    {
      id: "measure.show",
      label: "Measure",
      // Control on macOS (⌘G is Find Next elsewhere in the menu); Ctrl+Alt+G where Ctrl+G is Find Next.
      shortcut: platform.os === "macos" ? "ctrl+g" : "ctrl+alt+g",
      run: () => shell.showSidebar("measure"),
    },
    {
      id: "cursor.add",
      label: "Add Cursor",
      // ⌘H hides the app on macOS.
      shortcut: platform.os === "macos" ? "ctrl+h" : "mod+h",
      enabled: () => ready() && (core.capture()?.samples ?? 0) > 0,
      run: () => addAtCentre(core),
    },
    {
      id: "cursor.delete",
      label: "Delete Cursor",
      shortcut: "delete",
      extraShortcuts: ["backspace"],
      keymapOnly: true,
      enabled: () => hasActiveCursor(core),
      run: () => removeActive(core),
    },
    {
      id: "cursor.prev",
      label: "Previous Cursor",
      shortcut: "f3",
      enabled: () => (core.viewState()?.cursors.length ?? 0) > 0,
      run: () => navCursor(core, -1),
    },
    {
      id: "cursor.next",
      label: "Next Cursor",
      shortcut: "f4",
      enabled: () => (core.viewState()?.cursors.length ?? 0) > 0,
      run: () => navCursor(core, 1),
    },
    // Several sessions (tabs) are not in the bridge yet: the keys are kept and do nothing.
    { id: "session.prev", label: "Previous Session", shortcut: "f5", keymapOnly: true, enabled: () => false, run: () => {} },
    { id: "session.next", label: "Next Session", shortcut: "f6", keymapOnly: true, enabled: () => false, run: () => {} },
    { id: "view.jumpZero", label: "Jump to Start", shortcut: "f7", enabled: ready, run: () => jumpToStart(core) },
    {
      id: "view.jumpTrigger",
      label: "Jump to Trigger",
      enabled: () => core.viewState()?.triggerSample != null,
      run: () => jumpToTrigger(core),
    },
    { id: "view.pageLeft", label: "Page Left", shortcut: "pageup", keymapOnly: true, enabled: ready, run: () => page(core, -1) },
    { id: "view.pageRight", label: "Page Right", shortcut: "pagedown", keymapOnly: true, enabled: ready, run: () => page(core, 1) },
    {
      id: "view.zoomIn",
      label: "Zoom In",
      get hint() {
        return dso() ? "shorter time per division" : undefined;
      },
      shortcut: "f8",
      extraShortcuts: ["mod+plus", "left"],
      icon: "zoom-in",
      enabled: ready,
      run: () => void core.session()?.zoomAnimated(1),
    },
    {
      id: "view.zoomOut",
      label: "Zoom Out",
      get hint() {
        return dso() ? "longer time per division" : undefined;
      },
      shortcut: "f9",
      extraShortcuts: ["mod+minus", "right"],
      icon: "zoom-out",
      enabled: ready,
      run: () => void core.session()?.zoomAnimated(-1),
    },
    {
      id: "view.fit",
      label: "Zoom to Fit",
      get hint() {
        return dso() ? "fits 10 divisions at the current time per division" : undefined;
      },
      shortcut: "f10",
      extraShortcuts: ["mod+0"],
      icon: "maximize-2",
      enabled: ready,
      run: () => void core.session()?.zoomFit(),
    },
    // The oscilloscope's V/div dial: 0 and 1 pick channel 0 or 1 (again to let go), Up and Down step it.
    ...[0, 1].map(
      (index): Command => ({
        id: `dso.dial.${index}`,
        label: `Volts per Division, Channel ${index}`,
        shortcut: String(index),
        keymapOnly: true,
        enabled: () => core.channelConfigs().some((c) => c.index === index),
        run: () => dial.set(dial() === index ? null : index),
      }),
    ),
    {
      id: "dso.dialUp",
      label: "Volts per Division Up",
      shortcut: "up",
      keymapOnly: true,
      enabled: () => dialConfig() !== undefined,
      run: () => stepDial(1),
    },
    {
      id: "dso.dialDown",
      label: "Volts per Division Down",
      shortcut: "down",
      keymapOnly: true,
      enabled: () => dialConfig() !== undefined,
      run: () => stepDial(-1),
    },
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
        extraShortcuts: sidebarLetters[p.id] ? [sidebarLetters[p.id]] : undefined,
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
