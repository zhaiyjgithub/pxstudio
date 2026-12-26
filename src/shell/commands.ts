// Commands: what the app can do, once. The menu, the toolbar and the
// shortcuts all call the same function (design doc 6.2), so a label,
// a check mark or a disabled state is never defined twice.
import { effect, keymap, openUrl, platform, signal } from "nsh";
import type { IconName } from "../ui";
import { keyOf, t } from "../i18n";
import { act } from "../store/act";
import { requestStep } from "../features/search/steps";
import type { Core } from "../store/core";
import { aboutOf } from "../features/about/about";
import { exportBlockedReason, requestExportOpen } from "../features/decoder/exportRequest";
import { filesOf } from "../features/files/files";
import { labelsOf } from "../features/files/names";
import { formatLabel, importFormatIds } from "../features/import/formats";
import { importOf } from "../features/import/import";
import { settingsOf } from "../features/settings/settings";
import type { Appearance } from "../store/prefs";
import { addAtCentre, cursorRegion, hasActiveCursor, jumpToStart, jumpToTrigger, navCursor, page, removeActive, zoomRegion } from "../features/measure/cursors";
import { hasTrigger, setTimeOrigin, timeOriginOf } from "../features/measure/state";
import { listenForLaunch } from "./launch";
import { startSelfTest } from "./selftest";
import { sidebarSpecs } from "./panels";
/** The addresses PXTOOL's Help menu opens (logobar.cpp); the Manual and Update pages follow the language. */
export const helpLinks = {
  issues: "https://github.com/DreamSourceLab/DSView/issues",
  manual: () => t("help.manualUrl"),
  update: () => t("help.updateUrl"),
} as const;
/** What the Help commands reach outside the app; tests replace `openLink`. */
export const helpDeps = {
  // A link that cannot be opened is not an error the user can act on.
  openLink: (url: string): void => void openUrl(url).catch(() => undefined),
};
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
export const isBindable = (id: string) => !id.startsWith("file.recent.") && !id.startsWith("file.import.") && id !== "file.clearRecent";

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

/** A command as written below: its label comes from the text `command.<id>`, unless it has a `label` of its own. */
type Def = Omit<Command, "label"> & { label?: string };
export function createCommands(core: Core, shell: ShellActions): Record<string, Command> {
  const ready = () => core.session() !== undefined;
  const files = filesOf(core);
  const importer = importOf(core, files);
  const settings = settingsOf(core);
  const about = aboutOf(core);
  // The file named on the command line of this launch, and of later ones.
  listenForLaunch(files);
  startSelfTest();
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
  // An instant (single) capture is running: the Instant command stops it.
  const instantRunning = () => core.running() && core.capture()?.instant === true;
  const defs: Def[] = [
    { id: "file.open", shortcut: "mod+o", icon: "folder-open", enabled: files.canOpen, run: files.showOpen },
    { id: "file.save", shortcut: "mod+s", icon: "save", enabled: files.canWrite, run: files.showSave },
    { id: "file.export", shortcut: "mod+e", icon: "download", enabled: files.canWrite, run: files.showExport },
    // PXTOOL's session configuration (.dsc): device, channels, sampling, trigger, decoders.
    { id: "config.load", enabled: files.canConfig, run: () => void files.loadConfig() },
    { id: "config.store", enabled: files.canConfig, run: () => void files.storeConfig() },
    { id: "config.default", enabled: files.canConfig, run: () => files.defaultConfig() },
    {
      id: "file.exportProtocol",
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
    { id: "file.clearRecent", enabled: () => files.recent().length > 0, run: files.clearRecent },
    // File > Import: Import Other Formats (the format comes from the file) and one item per format.
    { id: "file.import", icon: "file-up", enabled: files.canOpen, run: () => void importer.begin() },
    ...importFormatIds.map((id): Command => ({
      id: `file.import.${id}`,
      get label() {
        return `${formatLabel(id)}…`;
      },
      enabled: files.canOpen,
      run: () => void importer.begin(id),
    })),
    { id: "app.settings", shortcut: "mod+,", icon: "settings", run: settings.show },
    { id: "app.manual", run: () => helpDeps.openLink(helpLinks.manual()) },
    { id: "app.bugReport", run: () => helpDeps.openLink(helpLinks.issues) },
    { id: "app.update", run: () => helpDeps.openLink(helpLinks.update()) },
    { id: "app.logOptions", run: () => shell.showPanel("log") },
    { id: "app.about", icon: "info", run: about.show },
    {
      id: "capture.toggle",
      // Follows the capture: the menu and the toolbar read it each time they build.
      get label() {
        return core.running() ? t("command.capture.toggle.stop") : t("command.capture.toggle.start");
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
      shortcut: "f2",
      keymapOnly: true,
      enabled: () => core.running(),
      run: core.toggleCapture,
    },
    {
      id: "capture.clearTrigger",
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
      shortcut: "mod+g",
      enabled: () => ready() && !core.running() && core.sampleConfig()?.workMode === "logic" && !!core.capture()?.haveData,
      run: () => {
        shell.showSidebar("search");
        requestStep(true);
      },
    },
    {
      id: "search.previous",
      shortcut: "mod+shift+g",
      enabled: () => ready() && !core.running() && core.sampleConfig()?.workMode === "logic" && !!core.capture()?.haveData,
      run: () => {
        shell.showSidebar("search");
        requestStep(false);
      },
    },
    {
      // PXTOOL's Instant button: Single in oscilloscope mode, none in analog mode; it stops its own capture
      // and waits while a normal one runs (samplingbar.cpp `retranslateUi`, `update_view_status`).
      id: "capture.instant",
      get label() {
        if (instantRunning()) return t("command.capture.instantStop");
        return dso() ? t("command.capture.single") : t("command.capture.instant");
      },
      get icon(): IconName {
        return instantRunning() ? "square" : "step-forward";
      },
      shortcut: "i",
      extraShortcuts: ["mod+shift+r"],
      enabled: () => ready() && core.sampleConfig()?.workMode !== "analog" && (!core.running() || instantRunning()),
      run: () => {
        if (core.running()) {
          if (instantRunning()) core.toggleCapture();
          return;
        }
        files.captureStarted();
        act(core.session()?.start(true));
      },
    },
    {
      id: "search.focus",
      shortcut: "mod+f",
      run: () => shell.showSidebar("search"),
    },
    {
      id: "measure.show",
      // Control on macOS (⌘G is Find Next elsewhere in the menu); Ctrl+Alt+G where Ctrl+G is Find Next.
      shortcut: platform.os === "macos" ? "ctrl+g" : "ctrl+alt+g",
      run: () => shell.showSidebar("measure"),
    },
    {
      id: "cursor.add",
      // ⌘H hides the app on macOS.
      shortcut: platform.os === "macos" ? "ctrl+h" : "mod+h",
      enabled: () => ready() && (core.capture()?.samples ?? 0) > 0,
      run: () => addAtCentre(core),
    },
    {
      id: "cursor.delete",
      shortcut: "delete",
      extraShortcuts: ["backspace"],
      keymapOnly: true,
      enabled: () => hasActiveCursor(core),
      run: () => removeActive(core),
    },
    {
      id: "cursor.prev",
      shortcut: "f3",
      enabled: () => (core.viewState()?.cursors.length ?? 0) > 0,
      run: () => navCursor(core, -1),
    },
    {
      id: "cursor.next",
      shortcut: "f4",
      enabled: () => (core.viewState()?.cursors.length ?? 0) > 0,
      run: () => navCursor(core, 1),
    },
    // Sessions are the title bar's document tabs (PXTOOL's F5 / F6, Ctrl+W).
    { id: "session.new", shortcut: "mod+t", enabled: ready, run: () => core.newSession() },
    {
      id: "session.close",
      shortcut: "mod+w",
      enabled: () => core.sessions().length > 1,
      run: () => {
        const id = core.activeSessionId();
        if (id !== undefined) files.requestCloseSession(id);
      },
    },
    { id: "session.prev", shortcut: "f5", enabled: () => core.sessions().length > 1, run: () => core.prevSession() },
    { id: "session.next", shortcut: "f6", enabled: () => core.sessions().length > 1, run: () => core.nextSession() },
    { id: "view.jumpZero", shortcut: "f7", enabled: ready, run: () => jumpToStart(core) },
    {
      id: "view.jumpTrigger",
      enabled: () => core.viewState()?.triggerSample != null,
      run: () => jumpToTrigger(core),
    },
    {
      id: "view.timeFromTrigger",
      enabled: () => hasTrigger(core),
      checked: () => timeOriginOf(core) === "trigger",
      run: () => setTimeOrigin(timeOriginOf(core) === "trigger" ? "start" : "trigger"),
    },
    { id: "view.pageLeft", shortcut: "pageup", keymapOnly: true, enabled: ready, run: () => page(core, -1) },
    { id: "view.pageRight", shortcut: "pagedown", keymapOnly: true, enabled: ready, run: () => page(core, 1) },
    {
      id: "view.zoomIn",
      get hint() {
        return dso() ? t("hint.zoomIn") : undefined;
      },
      shortcut: "f8",
      extraShortcuts: ["mod+plus", "left"],
      icon: "zoom-in",
      enabled: ready,
      run: () => void core.session()?.zoomAnimated(1),
    },
    {
      id: "view.zoomOut",
      get hint() {
        return dso() ? t("hint.zoomOut") : undefined;
      },
      shortcut: "f9",
      extraShortcuts: ["mod+minus", "right"],
      icon: "zoom-out",
      enabled: ready,
      run: () => void core.session()?.zoomAnimated(-1),
    },
    {
      id: "view.zoomRegion",
      enabled: () => cursorRegion(core) !== null,
      run: () => zoomRegion(core),
    },
    {
      id: "view.fit",
      get hint() {
        return dso() ? t("hint.fit") : undefined;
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
        get label() {
          return t("command.dso.dial", { channel: index });
        },
        shortcut: String(index),
        keymapOnly: true,
        enabled: () => core.channelConfigs().some((c) => c.index === index),
        run: () => dial.set(dial() === index ? null : index),
      }),
    ),
    {
      id: "dso.dialUp",
      shortcut: "up",
      keymapOnly: true,
      enabled: () => dialConfig() !== undefined,
      run: () => stepDial(1),
    },
    {
      id: "dso.dialDown",
      shortcut: "down",
      keymapOnly: true,
      enabled: () => dialConfig() !== undefined,
      run: () => stepDial(-1),
    },
    {
      id: "view.sidebar",
      shortcut: "mod+b",
      icon: "panel-right",
      checked: () => shell.sidebarPanel() !== null,
      run: shell.toggleSidebar,
    },
    {
      id: "view.lists",
      shortcut: "mod+j",
      icon: "panel-bottom",
      checked: () => shell.listsOpen(),
      run: shell.toggleLists,
    },
    ...sidebarSpecs.map(
      (p, i): Command => ({
        id: `sidebar.${p.id}`,
        get label() {
          return p.title;
        },
        shortcut: `mod+alt+${i + 1}`,
        extraShortcuts: sidebarLetters[p.id] ? [sidebarLetters[p.id]] : undefined,
        icon: p.icon,
        checked: () => shell.sidebarPanel() === p.id,
        run: () => shell.showSidebar(p.id),
      }),
    ),
    { id: "view.resetLayout", run: shell.resetLayout },
  ];
  // The labels follow the language (read each time the menu and the hints build).
  for (const c of defs) {
    if (Object.getOwnPropertyDescriptor(c, "label")) continue;
    Object.defineProperty(c, "label", { get: () => t(keyOf(`command.${c.id}`)), enumerable: true });
  }
  // The keys follow what the user set in Settings (read each time the menu and the hints build).
  for (const c of defs) {
    if (!isBindable(c.id)) continue;
    const fallback = c.shortcut;
    Object.defineProperties(c, {
      defaultShortcut: { value: fallback, enumerable: true },
      shortcut: { get: () => settings.shortcutOf(c.id, fallback), enumerable: true },
    });
  }
  return Object.fromEntries(defs.map((c) => [c.id, c as Command]));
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
