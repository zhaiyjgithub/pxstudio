// File names and paths: the pure part of the files feature. Nothing here
// touches the core or the disk, so the tests drive it directly.
import { t } from "../../i18n";
import type { CurrentDevice, ExportFormat, WorkMode } from "pxstudio-core";

/** The `.dsl` extension the core's own data files carry. */
export const dslExtension = "dsl";
/** The `.dsc` extension of session configuration files. */
export const dscExtension = "dsc";

const separator = (path: string) => (path.includes("\\") && !path.includes("/") ? "\\" : "/");

/** The last part of `path`, folders removed. */
export function baseName(path: string): string {
  const cut = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return cut < 0 ? path : path.slice(cut + 1);
}

/** The folder of `path`; empty when it has none. */
export function dirName(path: string): string {
  const cut = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  if (cut < 0) return "";
  // The root keeps its separator ("/" and "C:\").
  return cut === 0 || path[cut - 1] === ":" ? path.slice(0, cut + 1) : path.slice(0, cut);
}

/** `name` in `dir`; just `name` when `dir` is empty. */
export function joinPath(dir: string, name: string): string {
  if (!dir) return name;
  const sep = separator(dir);
  return dir.endsWith("/") || dir.endsWith("\\") ? dir + name : dir + sep + name;
}

/** The extension of `path` in lower case, without the dot; empty when it has none. */
export function extensionOf(path: string): string {
  const name = baseName(path);
  const dot = name.lastIndexOf(".");
  return dot <= 0 ? "" : name.slice(dot + 1).toLowerCase();
}

/** `path` with `ext` when it has no extension (PXTOOL's rule for export); other extensions are kept. */
export function withExtension(path: string, ext: string): string {
  return path && !extensionOf(path) && ext ? `${path}.${ext}` : path;
}

/** `path` with its extension replaced by `ext`; the name as typed when it has none to replace. */
export function replaceExtension(path: string, ext: string): string {
  const old = extensionOf(path);
  if (!old) return withExtension(path, ext);
  return `${path.slice(0, path.length - old.length)}${ext}`;
}

const two = (n: number) => String(n).padStart(2, "0");

/** `yymmdd-hhmmss`, as PXTOOL names its files. */
export function stamp(d: Date): string {
  return `${two(d.getFullYear() % 100)}${two(d.getMonth() + 1)}${two(d.getDate())}-${two(d.getHours())}${two(d.getMinutes())}${two(d.getSeconds())}`;
}

// libsigrok's mode acronyms, as PXTOOL writes them in file names (DESIGN.md, parity decision B4).
const modeNames: Record<WorkMode, string> = { logic: "la", dso: "osc", analog: "daq", unknown: "" };

/** `<device>-<mode>-<time>.<ext>`: the device's name with its spaces as dashes, the mode's
 * acronym (`la`, `osc`, `daq`) and the capture's time (the dialog's when there is none). */
export function defaultName(device: Pick<CurrentDevice, "name" | "workMode"> | null | undefined, now: Date, ext: string): string {
  const name = (device?.name ?? "").trim().replace(/\s+/g, "-");
  const parts = [name || "capture", modeNames[device?.workMode ?? "unknown"], stamp(now)].filter(Boolean);
  return `${parts.join("-")}.${ext}`;
}

// libsigrok's work mode numbers (LOGIC 0, DSO 1, ANALOG 2), which PXTOOL puts in its profile names.
const modeNumbers: Record<WorkMode, string> = { logic: "0", dso: "1", analog: "2", unknown: "" };
/** `<driver><mode>.dsc`, as PXTOOL names a device's profile (`gen_config_file_path`). */
export function configName(device: Pick<CurrentDevice, "driver" | "workMode"> | null | undefined): string {
  const driver = (device?.driver ?? "").trim().replace(/\s+/g, "-");
  return `${driver || "session"}${driver ? modeNumbers[device?.workMode ?? "unknown"] : ""}.${dscExtension}`;
}
/** The formats a work mode's data goes to. */
export function formatsFor(formats: ExportFormat[], mode: WorkMode | undefined): ExportFormat[] {
  return formats.filter((f) => (mode === "logic" ? f.logic : mode === "unknown" || mode === undefined ? true : f.analog));
}

/** The format that writes files named like `path`, by its extension. */
export function formatForPath(formats: ExportFormat[], path: string): ExportFormat | undefined {
  const ext = extensionOf(path);
  return ext ? formats.find((f) => f.extensions.some((e) => e.replace(/^\*?\./, "").toLowerCase() === ext)) : undefined;
}

/** The extension a format's files get: its first. */
export function extensionOfFormat(format: ExportFormat | undefined): string {
  return format?.extensions[0]?.replace(/^\*?\./, "") ?? "";
}

/** The format to start with: the one used last, else CSV, else the first. */
export function initialFormat(formats: ExportFormat[], last: string | null): ExportFormat | undefined {
  return formats.find((f) => f.id === last) ?? formats.find((f) => f.id === "csv") ?? formats[0];
}

/** What the open dialog accepts: a data file. */
export function checkOpenPath(path: string): string | null {
  if (!path.trim()) return t("files.enterPath");
  if (extensionOf(path.trim()) !== dslExtension) return t("files.onlyDsl");
  return null;
}

/** PXTOOL asks "Save captured data?" for data a hardware device captured and nothing saved yet. */
export function needsSavePrompt(device: Pick<CurrentDevice, "isHardware"> | null | undefined, unsaved: boolean): boolean {
  return unsaved && device?.isHardware === true;
}

/** A path as a menu or list shows it: the file name, and the folder when names would repeat. */
export function labelsOf(paths: string[]): string[] {
  const names = paths.map(baseName);
  return paths.map((p, i) => (names.filter((n) => n === names[i]).length > 1 ? `${names[i]} (${dirName(p)})` : names[i]));
}

/** `path` moved to the front of `list`, once, at most `max` long. */
export function pushRecent(list: string[], path: string, max = 8): string[] {
  return [path, ...list.filter((p) => p !== path)].slice(0, max);
}

/** The percent the progress card shows. */
export const percent = (progress: number) => Math.round(Math.min(1, Math.max(0, progress)) * 100);
