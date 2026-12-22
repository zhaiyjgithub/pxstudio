// The settings controller: whether the dialog is up, and the keyboard
// shortcuts the user changed. Appearance stays the shell's (`prefs.ts`,
// `pxstudio.appearance.v1`); the dialog sets it through the shell's actions.
// One controller per core (`settingsOf`), made by whichever of the commands
// and the host asks first.
import { keymap, platform, signal, Storage, type Accessor } from "nsh";
import { App, type DisplayOptions } from "pxstudio-core";
import { t } from "../../i18n";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
export const storageKey = "pxstudio.settings.v1";
/** The display options the core acts on: a separate key, applied again at startup. */
export const displayStorageKey = "pxstudio.display.v1";
/** A command's keys the user set; `""` is "no shortcut". Absent: the default. */
export type Overrides = Record<string, string>;
export interface Settings {
  open: Accessor<boolean>;
  show: () => void;
  close: () => void;
  overrides: Accessor<Overrides>;
  /** The keys of command `id`: the user's, else `fallback`; `undefined` for none. */
  shortcutOf: (id: string, fallback: string | undefined) => string | undefined;
  /** Sets the keys of `id` (`""` for none); the default's own keys clear the override. */
  setShortcut: (id: string, keys: string, fallback: string | undefined) => void;
  resetShortcut: (id: string) => void;
  resetAll: () => void;
  /** The display options the core has now; `undefined` until read. */
  display: Accessor<DisplayOptions | undefined>;
  /** Changes some display options; saved and applied again at startup. */
  setDisplay: (patch: Partial<DisplayOptions>) => void;
}
/** The keystroke as the keymap writes it: trimmed, lowercase, no spaces around `+`. */
export const normalizeKeystroke = (text: string) =>
  text
    .trim()
    .toLowerCase()
    .replace(/\s*\+\s*(?=.)/g, "+");
/** Keystrokes the system keeps for itself; the keymap refuses them. */
const reserved: Record<string, string[]> = {
  macos: ["cmd+q", "mod+q", "cmd+h", "mod+h", "alt+cmd+h", "alt+mod+h", "cmd+m", "mod+m", "ctrl+cmd+f"],
  other: ["ctrl+q", "mod+q", "alt+f4", "f11"],
};
const sorted = (k: string) => k.split("+").sort().join("+");
/**
 * Checks what the user typed for a command's keys: `{ keys }` (normalized, `""` for none) or `{ error }`.
 * `taken` are the keys of the other commands.
 */
export function checkShortcut(text: string, taken: string[], os: string = platform.os): { keys: string } | { error: string } {
  const keys = normalizeKeystroke(text);
  if (keys === "") return { keys };
  try {
    keymap.label(keys);
  } catch {
    return { error: t("settings.notKeystroke", { text: text.trim() }) };
  }
  const same = (a: string) => sorted(normalizeKeystroke(a)) === sorted(keys);
  if ((reserved[os === "macos" ? "macos" : "other"] ?? []).some(same)) {
    return { error: t("settings.reserved", { keys: keymap.label(keys) }) };
  }
  if (taken.some(same)) return { error: t("settings.taken", { keys: keymap.label(keys) }) };
  return { keys };
}
/** The saved overrides; bad data is none. */
export function parseOverrides(text: string | null): Overrides {
  if (!text) return {};
  try {
    const v = JSON.parse(text) as { shortcuts?: unknown } | null;
    const raw = v?.shortcuts;
    if (!raw || typeof raw !== "object") return {};
    const out: Overrides = {};
    for (const [id, keys] of Object.entries(raw)) if (typeof keys === "string") out[id] = keys;
    return out;
  } catch {
    return {};
  }
}
/** The saved display options; anything but all three booleans is none (the core's own). */
export function parseDisplay(text: string | null): DisplayOptions | null {
  if (!text) return null;
  try {
    const v = JSON.parse(text) as Partial<Record<keyof DisplayOptions, unknown>> | null;
    if (!v || typeof v !== "object") return null;
    if (typeof v.autoScroll !== "boolean" || typeof v.trigPosMiddle !== "boolean" || typeof v.usedAbortData !== "boolean") return null;
    return { autoScroll: v.autoScroll, trigPosMiddle: v.trigPosMiddle, usedAbortData: v.usedAbortData };
  } catch {
    return null;
  }
}

function createSettings(): Settings {
  const open = signal(false);
  const overrides = signal<Overrides>({});
  // Storage answers asynchronously: a change made before it does is kept.
  let touched = false;
  void Storage.getItem(storageKey).then((text) => {
    if (!touched) overrides.set(parseOverrides(text));
  });
  // The core's display options: the saved ones are applied first, then read back.
  const display = signal<DisplayOptions | undefined>(undefined);
  const readDisplay = () => {
    void App.displayOptions().then((o) => display.set(o), () => undefined);
  };
  void Storage.getItem(displayStorageKey).then(async (text) => {
    const saved = parseDisplay(text);
    if (saved) await App.setDisplayOptions(saved).catch(() => undefined);
    readDisplay();
  });
  const save = (next: Overrides) => {
    touched = true;
    overrides.set(next);
    void Storage.setItem(storageKey, JSON.stringify({ shortcuts: next }));
  };
  return {
    open,
    show: () => open.set(true),
    close: () => open.set(false),
    overrides,
    shortcutOf: (id, fallback) => {
      const own = overrides()[id];
      return (own === undefined ? fallback : own) || undefined;
    },
    setShortcut: (id, keys, fallback) => {
      const next = { ...overrides() };
      if (keys === (fallback ?? "")) delete next[id];
      else next[id] = keys;
      save(next);
    },
    resetShortcut: (id) => {
      const next = { ...overrides() };
      delete next[id];
      save(next);
    },
    resetAll: () => save({}),
    display,
    setDisplay: (patch) => {
      const now = display();
      if (!now) return;
      const next: DisplayOptions = { ...now, ...patch };
      act(
        App.setDisplayOptions(next).then(() => {
          void Storage.setItem(displayStorageKey, JSON.stringify(next));
          readDisplay();
        }),
      );
    },
  };
}
const instances = new WeakMap<Core, Settings>();
/** The settings of `core`. */
export function settingsOf(core: Core): Settings {
  let settings = instances.get(core);
  if (!settings) {
    settings = createSettings();
    instances.set(core, settings);
  }
  return settings;
}
