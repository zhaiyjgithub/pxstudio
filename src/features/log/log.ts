// The log controller: the core's messages kept as a list the Log panel shows.
// `Core.messages()` is the core's last 100 messages with no time and no way to
// clear them, so this keeps its own buffer: each message is stamped when it
// arrives and Clear empties the buffer, not the core. One controller per core
// (`logOf`), made when the shell mounts so the buffer outlives the panel
// (the panel is mounted only while it is shown).
import { effect, linkedSignal, signal, Storage, type Accessor } from "nsh";
import { App, type LogOptions, type LogSettings, type Message } from "pxstudio-core";
import { act, messageOf } from "../../store/act";
import type { Core } from "../../store/core";
import { toast } from "../../ui";
export type LogLevel = Message["level"];
/** From the most serious down: the level filter shows entries at or above its level. */
export const levels: LogLevel[] = ["error", "warning", "info"];
export const storageKey = "pxstudio.log.v1";
/** The core's log file settings (what it records, whether it writes the file): a separate key, applied again at startup. */
export const fileStorageKey = "pxstudio.log.file.v1";
/** What the core logs, from none up to detail (xlog's 0 to 5). */
export const fileLevels = [0, 1, 2, 3, 4, 5] as const;
/** PXTOOL's defaults: info, no file, start the file empty. */
export const defaultFileSettings: LogSettings = { level: 3, saveToFile: false, append: false };
/** Entries kept; the oldest go first. */
export const capacity = 1000;
export interface LogEntry {
  id: number;
  /** When it arrived: `HH:MM:SS`. */
  time: string;
  level: LogLevel;
  text: string;
}
export interface Log {
  /** Everything kept (unfiltered). */
  entries: Accessor<LogEntry[]>;
  /** What the level and the search show. */
  shown: Accessor<LogEntry[]>;
  level: Accessor<LogLevel>;
  setLevel: (level: LogLevel) => void;
  query: Accessor<string>;
  setQuery: (query: string) => void;
  clear: () => void;
  /** Match case and whole words only. */
  exact: Accessor<boolean>;
  setExact: (exact: boolean) => void;
  /** The selected match: an index into `shown()`, -1 for none. */
  current: Accessor<number>;
  /** The core's log: its level, file settings and the file's state; `undefined` until read. */
  file: Accessor<LogOptions | undefined>;
  /** Changes some of the core's log settings; saved and applied again at startup. */
  setFile: (patch: Partial<LogSettings>) => void;
  /** Empties the log file while it is written, else deletes it. */
  clearFile: () => void;
  /** Opens the log file with the system's program for it. */
  openFile: () => void;
  /** Reads the file's state again (its size grows as the core logs). */
  refreshFile: () => void;
  /** Selects a row of `shown()` (a press on it). */
  select: (index: number) => void;
  /** Moves the selection to the next (previous) match, around the ends. */
  next: () => void;
  prev: () => void;
}
/** Whether `text` has `q` (lower-case when not exact) as a whole word. */
function hasWord(text: string, q: string): boolean {
  const word = /[\p{L}\p{N}_]/u;
  for (let i = text.indexOf(q); i >= 0; i = text.indexOf(q, i + 1)) {
    const before = i > 0 && word.test(text[i - 1]);
    const after = i + q.length < text.length && word.test(text[i + q.length]);
    if (!before && !after) return true;
  }
  return false;
}
const pad = (n: number) => String(n).padStart(2, "0");
export const timeOf = (d: Date) => `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
const isLevel = (v: unknown): v is LogLevel => v === "error" || v === "warning" || v === "info";
/** The saved level; anything else is the default (all). */
export function parseLevel(text: string | null): LogLevel {
  if (!text) return "info";
  try {
    const v = (JSON.parse(text) as { level?: unknown } | null)?.level;
    return isLevel(v) ? v : "info";
  } catch {
    return "info";
  }
}
/** The saved file settings; anything else is none (the core's own). */
export function parseFileSettings(text: string | null): LogSettings | null {
  if (!text) return null;
  try {
    const v = JSON.parse(text) as Partial<Record<keyof LogSettings, unknown>> | null;
    if (!v || typeof v !== "object") return null;
    const level = v.level;
    if (typeof level !== "number" || !Number.isInteger(level) || level < 0 || level > 5) return null;
    if (typeof v.saveToFile !== "boolean" || typeof v.append !== "boolean") return null;
    return { level, saveToFile: v.saveToFile, append: v.append };
  } catch {
    return null;
  }
}

const rank = (l: LogLevel) => levels.indexOf(l);
export function createLog(core: Core, now: () => Date = () => new Date()): Log {
  // The buffer follows the core's messages; Clear sets it empty until the next message.
  let kept: LogEntry[] = [];
  const level = signal<LogLevel>("info");
  const query = signal("");
  const exact = signal(false);
  const current = signal(-1);
  // Ids are the core's, increasing; a cleared entry is not brought back.
  let seen = 0;
  const entries = linkedSignal(() => {
    const fresh = core.messages().filter((m) => m.id > seen);
    if (fresh.length === 0) return kept;
    seen = fresh[fresh.length - 1].id;
    const time = timeOf(now());
    const added = fresh.map((m): LogEntry => ({ id: m.id, time, level: m.level, text: m.text }));
    kept = [...kept, ...added].slice(-capacity);
    return kept;
  });
  // Read at once, so messages are stamped as they arrive, not when the panel first shows.
  effect(() => void entries());
  // Storage is read asynchronously: the default shows until it answers.
  let touched = false;
  void Storage.getItem(storageKey).then((text) => {
    if (!touched) level.set(parseLevel(text));
  });
  // The core's log file: read now, with the saved settings applied first.
  const file = signal<LogOptions | undefined>(undefined);
  const refreshFile = () => {
    void App.logOptions().then((o) => file.set(o), () => undefined);
  };
  void Storage.getItem(fileStorageKey).then(async (text) => {
    const saved = parseFileSettings(text);
    if (saved) await App.setLogOptions(saved).catch(() => undefined);
    refreshFile();
  });
  const setFile = (patch: Partial<LogSettings>) => {
    const now = file();
    const next: LogSettings = {
      ...(now ? { level: now.level, saveToFile: now.saveToFile, append: now.append } : defaultFileSettings),
      ...patch,
    };
    void App.setLogOptions(next).then(
      () => {
        void Storage.setItem(fileStorageKey, JSON.stringify(next));
        refreshFile();
      },
      (e) => {
        toast.error(messageOf(e));
        refreshFile();
      },
    );
  };

  const shown = () => {
    const max = rank(level());
    const raw = query().trim();
    const q = exact() ? raw : raw.toLowerCase();
    const hit = (text: string) => (exact() ? hasWord(text, q) : text.toLowerCase().includes(q));
    return entries().filter((e) => rank(e.level) <= max && (q === "" || hit(e.text)));
  };
  const step = (by: number) => {
    const n = shown().length;
    if (n === 0) return;
    const c = current();
    current.set(c < 0 || c >= n ? (by > 0 ? 0 : n - 1) : (c + by + n) % n);
  };
  return {
    entries,
    shown,
    level,
    setLevel: (l) => {
      touched = true;
      level.set(l);
      void Storage.setItem(storageKey, JSON.stringify({ level: l }));
    },
    query,
    setQuery: (q) => {
      query.set(q);
      current.set(-1);
    },
    exact,
    setExact: (e) => {
      exact.set(e);
      current.set(-1);
    },
    file,
    setFile,
    refreshFile,
    clearFile: () => {
      act(App.clearLogFile().then(refreshFile));
    },
    openFile: () => act(App.openLogFile()),
    current,
    select: (i) => current.set(i),
    next: () => step(1),
    prev: () => step(-1),
    clear: () => {
      current.set(-1);
      kept = [];
      entries.set(kept);
    },
  };
}
const instances = new WeakMap<Core, Log>();
/** The log of `core`. */
export function logOf(core: Core): Log {
  let log = instances.get(core);
  if (!log) {
    log = createLog(core);
    instances.set(core, log);
  }
  return log;
}
