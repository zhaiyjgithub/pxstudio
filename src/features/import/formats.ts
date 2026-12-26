// The formats File > Import offers, as PXTOOL lists them (libsigrok's input
// modules in the core's order), and the pure rules around them: the text each
// goes by, the file types its dialog offers and which format a file is.
// Nothing here touches the core.
import type { ImportFormat, PathFilter } from "pxstudio-core";
import { keyOf, t } from "../../i18n";
import { extensionOf } from "../files/names";

/** The 13 format ids, in the core's order (the order of the File > Import submenu). */
export const importFormatIds = [
  "binary",
  "chronovu-la8",
  "csv",
  "isf",
  "logicport",
  "null",
  "protocoldata",
  "raw_analog",
  "saleae",
  "stf",
  "trace32_ad",
  "vcd",
  "wav",
] as const;

/** The reasons an import can fail with (the core's `import:<reason>` codes). */
export const importReasons = [
  "emptyFormat",
  "emptyFile",
  "unsupportedFormat",
  "openFailed",
  "initFailed",
  "readFailed",
  "parseFailed",
  "flushFailed",
  "finishFailed",
  "noDevice",
  "cloneFailed",
] as const;

/** The format's name in the app's language; the core's description for a format this list does not know. */
export const formatLabel = (id: string, description = id): string =>
  (importFormatIds as readonly string[]).includes(id) ? t(keyOf(`import.format.${id}`)) : description;

/** `formats` with a name of its own, as the dialog titles and the picker's filters show them. */
export const formatTitle = (format: ImportFormat): string => formatLabel(format.id, format.description);

/**
 * The format a file is imported as, as PXTOOL's `resolveImportFormatSelection`
 * decides it: the id when it names a format, else the first format that lists
 * the file's extension. `undefined` when neither does.
 */
export function resolveImportFormat(formats: ImportFormat[], formatId: string, extension: string): ImportFormat | undefined {
  const byId = formatId ? formats.find((f) => f.id === formatId) : undefined;
  if (byId) return byId;
  const ext = extension.replace(/^\./, "").toLowerCase();
  if (!ext) return undefined;
  return formats.find((f) => f.extensions.some((e) => e.replace(/^\*?\./, "").toLowerCase() === ext));
}

/** The format `path` is imported as when the user picked `formatId` ("" for Import Other Formats). */
export const resolveImportPath = (formats: ImportFormat[], formatId: string, path: string) =>
  resolveImportFormat(formats, formatId, extensionOf(path));

/**
 * The file types the open dialog offers for `format`; `undefined` (any file)
 * when the format takes any: PXTOOL's `*` filter.
 */
export function formatFilters(format: ImportFormat): PathFilter[] | undefined {
  return format.extensions.length > 0 ? [{ name: formatTitle(format), extensions: format.extensions }] : undefined;
}

/**
 * The file types Import Other Formats offers: every format's extensions
 * together first, then one entry per format with extensions. The formats that
 * take any file (binary, null) are chosen from their own menu items.
 */
export function allFilters(formats: ImportFormat[]): PathFilter[] | undefined {
  const withExtensions = formats.filter((f) => f.extensions.length > 0);
  if (withExtensions.length === 0) return undefined;
  const every = [...new Set(withExtensions.flatMap((f) => f.extensions))];
  return [{ name: t("import.allSupported"), extensions: every }, ...withExtensions.map((f) => ({ name: formatTitle(f), extensions: f.extensions }))];
}

/** The reason in a failed import's message (`import:parseFailed`), or `null` for any other error. */
export function reasonOf(message: string): string | null {
  const m = /^import:(\w+)$/.exec(message.trim());
  return m ? m[1] : null;
}

/** What went wrong in the words of the app's language; another message stays as the core gave it. */
export function reasonText(message: string): string {
  const reason = reasonOf(message);
  return reason && (importReasons as readonly string[]).includes(reason) ? t(keyOf(`import.reason.${reason}`)) : message;
}
