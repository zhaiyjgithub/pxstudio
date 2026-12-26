// The log controller: the core's log records (the same the log file gets) as a
// list the Log panel shows. `Core.logLines()` is the core's newest 2000
// records, batched by the pump; Clear hides what is there now (the file and the
// core's memory are untouched). One controller per core (`logOf`), made when
// the shell mounts so the cleared mark outlives the panel (the panel is
// mounted only while it is shown).
import { computed, signal, Storage, type Accessor } from "nsh";
import { App, type LogLine, type LogOptions, type LogSettings } from "pxstudio-core";
import { act, messageOf } from "../../store/act";
import type { Core } from "../../store/core";
import { toast } from "../../ui";
export type LogLevel = "error" | "warning" | "info" | "debug" | "detail";
/** From the most serious down: the level filter shows entries at or above its level. */
export const levels: LogLevel[] = ["error", "warning", "info", "debug", "detail"];
export const storageKey = "pxstudio.log.v1";
/** The core's log file settings (what it records, whether it writes the file): a separate key, applied again at startup. */
export const fileStorageKey = "pxstudio.log.file.v1";
/** What the core logs, from none up to detail (xlog's 0 to 5). */
export const fileLevels = [0, 1, 2, 3, 4, 5] as const;
/** Info, saved to the file (every start has its own file, so there is no "append"). */
export const defaultFileSettings: LogSettings = { level: 3, saveToFile: true };
/** Entries kept (what the core keeps in `logLines`); the oldest go first. */
export const capacity = 2000;
export interface LogEntry {
  /** The core's `seq`: increasing, never reused. */
  id: number;
  /** When it was logged, local time: `HH:MM:SS.mmm`. */
  time: string;
  level: LogLevel;
  /** `core`, `sr`, `decoder`, `ui`, `mcp` or `app`. */
  source: string;
  /** The part of a core message before its first colon; empty when none. */
  module: string;
  /** `source/module`, or `source` without a module. */
  origin: string;
  msg: string;
  /** The message followed by its fields as `key=value`: what a row shows. */
  text: string;
  /** What the search looks at. */
  haystack: string[];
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
  /** The log: its level, file settings and this start's file's state; `undefined` until read. */
  file: Accessor<LogOptions | undefined>;
  /** Changes some of the core's log settings; saved and applied again at startup. */
  setFile: (patch: Partial<LogSettings>) => void;
  /** Empties this start's log file. */
  clearFile: () => void;
  /** Opens the folder of the log files. */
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
const pad = (n: number, width = 2) => String(n).padStart(width, "0");
export const timeOf = (d: Date) =>
  `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}.${pad(d.getMilliseconds(), 3)}`;
const isLevel = (v: unknown): v is LogLevel => levels.includes(v as LogLevel);
/** The saved level; anything else is the default (everything the core logged). */
export function parseLevel(text: string | null): LogLevel {
  if (!text) return "detail";
  try {
    const v = (JSON.parse(text) as { level?: unknown } | null)?.level;
    return isLevel(v) ? v : "detail";
  } catch {
    return "detail";
  }
}
/** A core record as a row; the field values are text already. */
export function entryOf(line: LogLine): LogEntry {
  const fields = line.fields.map((f) => `${f.key}=${f.value}`);
  const origin = line.module === "" ? line.source : `${line.source}/${line.module}`;
  return {
    id: line.id,
    time: timeOf(new Date(line.tsMs)),
    level: isLevel(line.level) ? line.level : "info",
    source: line.source,
    module: line.module,
    origin,
    msg: line.msg,
    text: [line.msg, ...fields].join(" "),
    haystack: [line.msg, line.source, line.module, origin, ...line.fields.map((f) => f.value), ...fields],
  };
}
/** The saved file settings; anything else is none (the defaults). The `append` the first version saved is ignored. */
export function parseFileSettings(text: string | null): LogSettings | null {
  if (!text) return null;
  try {
    const v = JSON.parse(text) as Partial<Record<keyof LogSettings | "append", unknown>> | null;
    if (!v || typeof v !== "object") return null;
    const level = v.level;
    if (typeof level !== "number" || !Number.isInteger(level) || level < 0 || level > 5) return null;
    if (typeof v.saveToFile !== "boolean") return null;
    return { level, saveToFile: v.saveToFile };
  } catch {
    return null;
  }
}

const rank = (l: LogLevel) => levels.indexOf(l);
export function createLog(core: Core): Log {
  const level = signal<LogLevel>("detail");
  const query = signal("");
  const exact = signal(false);
  const current = signal(-1);
  // Clear hides the records up to this `seq`; later ones show.
  const clearedTo = signal(0);
  const entries = computed(() => {
    const lines = core.logLines();
    const from = clearedTo();
    return (from === 0 ? lines : lines.filter((l) => l.id > from)).map(entryOf);
  });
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
      ...(now ? { level: now.level, saveToFile: now.saveToFile } : defaultFileSettings),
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
    return entries().filter((e) => rank(e.level) <= max && (q === "" || e.haystack.some(hit)));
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
      const lines = core.logLines();
      if (lines.length > 0) clearedTo.set(lines[lines.length - 1].id);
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
