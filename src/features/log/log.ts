// The log controller: the core's messages kept as a list the Log panel shows.
// `Core.messages()` is the core's last 100 messages with no time and no way to
// clear them, so this keeps its own buffer: each message is stamped when it
// arrives and Clear empties the buffer, not the core. One controller per core
// (`logOf`), made when the shell mounts so the buffer outlives the panel
// (the panel is mounted only while it is shown).
import { effect, linkedSignal, signal, Storage, type Accessor } from "nsh";
import type { Message } from "pxstudio-core";
import type { Core } from "../../store/core";
export type LogLevel = Message["level"];
/** From the most serious down: the level filter shows entries at or above its level. */
export const levels: LogLevel[] = ["error", "warning", "info"];
export const storageKey = "pxstudio.log.v1";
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
const rank = (l: LogLevel) => levels.indexOf(l);
export function createLog(core: Core, now: () => Date = () => new Date()): Log {
  // The buffer follows the core's messages; Clear sets it empty until the next message.
  let kept: LogEntry[] = [];
  const level = signal<LogLevel>("info");
  const query = signal("");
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
  const shown = () => {
    const max = rank(level());
    const q = query().trim().toLowerCase();
    return entries().filter((e) => rank(e.level) <= max && (q === "" || e.text.toLowerCase().includes(q)));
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
    setQuery: (q) => query.set(q),
    clear: () => {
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
