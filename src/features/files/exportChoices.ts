// What an export is limited to, as the Export dialog edits it: the sample
// range between two cursors, the channels, original or compressed rows, and
// the format's own options. Pure: nothing here touches the core or the disk,
// so the tests drive it directly.
import { t } from "../../i18n";
import type { Cursor, ExportFormat, ExportOption, ExportOptions, ExportOptionValue } from "pxstudio-core";
/** The values the user set for a format's options, by option id. */
export type OptionValues = Record<string, ExportOptionValue>;
/** A range end that is the capture's own edge, not a cursor. */
export const EDGE = "edge";
export interface ExportChoices {
  /** `EDGE` (the start of the capture) or a cursor's key. */
  from: string;
  /** `EDGE` (the end of the capture) or a cursor's key. */
  to: string;
  /** The channels to write; `null` for all of them. */
  channels: number[] | null;
  /** Every sample (`true`), or only the rows where the data changes. */
  original: boolean;
  values: OptionValues;
}
export const defaultChoices = (original = false): ExportChoices => ({
  from: EDGE,
  to: EDGE,
  channels: null,
  original,
  values: {},
});
/** The sample of the cursor with key `key`; `null` for the edge or a cursor that is gone. */
export function cursorSample(cursors: Cursor[], key: string): number | null {
  if (key === EDGE) return null;
  return cursors.find((c) => String(c.key) === key)?.sample ?? null;
}
/** What is wrong with the range: PXTOOL's "Data range error" for two cursors at one sample. */
export function rangeError(choices: ExportChoices, cursors: Cursor[]): string | null {
  const a = cursorSample(cursors, choices.from);
  const b = cursorSample(cursors, choices.to);
  return a !== null && b !== null && a === b ? t("files.rangeError") : null;
}
export function channelsError(choices: ExportChoices): string | null {
  return choices.channels !== null && choices.channels.length === 0 ? t("files.channelsError") : null;
}
/** The first thing that stops the export, for logic data. */
export function choicesError(choices: ExportChoices, cursors: Cursor[], logic: boolean): string | null {
  return logic ? (rangeError(choices, cursors) ?? channelsError(choices)) : null;
}
/** A channel list as `choices.channels` keeps it: `null` once every channel is chosen. */
export function normalizeChannels(chosen: number[], all: number[]): number[] | null {
  const sorted = [...new Set(chosen)].sort((a, b) => a - b);
  return all.length > 0 && all.every((c) => sorted.includes(c)) ? null : sorted;
}
/** The option's value now: the user's, else the format's default. */
export function currentValue(option: ExportOption, values: OptionValues): { bool: boolean; number: number; text: string } {
  const v = values[option.id];
  return {
    bool: v?.boolValue ?? option.boolDefault ?? false,
    number: v?.numberValue ?? option.numberDefault ?? 0,
    text: v?.textValue ?? option.textDefault ?? "",
  };
}
/** `values` with `option` set to `value`; a value equal to the default is left out. */
export function withValue(values: OptionValues, option: ExportOption, value: { bool?: boolean; number?: number; text?: string }): OptionValues {
  const next = { ...values };
  const same =
    (value.bool !== undefined && value.bool === (option.boolDefault ?? false)) ||
    (value.number !== undefined && value.number === (option.numberDefault ?? 0)) ||
    (value.text !== undefined && value.text === (option.textDefault ?? ""));
  if (same) {
    delete next[option.id];
    return next;
  }
  next[option.id] =
    value.bool !== undefined
      ? { id: option.id, boolValue: value.bool }
      : value.number !== undefined
        ? { id: option.id, numberValue: value.number }
        : { id: option.id, textValue: value.text ?? "" };
  return next;
}
/** The fields of `Session.export`'s options these choices set. */
export function exportRequest(
  choices: ExportChoices,
  format: ExportFormat,
  logic: boolean,
  cursors: Cursor[],
): Pick<ExportOptions, "startSample" | "endSample" | "channels" | "original" | "options"> {
  const request: Pick<ExportOptions, "startSample" | "endSample" | "channels" | "original" | "options"> = {};
  if (logic) {
    const start = cursorSample(cursors, choices.from);
    const end = cursorSample(cursors, choices.to);
    if (start !== null) request.startSample = start;
    if (end !== null) request.endSample = end;
    if (choices.channels !== null) request.channels = choices.channels;
    // Only the CSV module reads it.
    if (format.id === "csv") request.original = choices.original;
  }
  const known = new Set(format.options.map((o) => o.id));
  const options = Object.values(choices.values).filter((v) => known.has(v.id));
  if (options.length > 0) request.options = options;
  return request;
}

// The core names each option in English (libsigrok's output modules). The ones
// the formats have today are translated here; another option keeps the core's text.
const optionTexts: Record<string, { name: () => string; help: () => string; choices?: Record<string, () => string> }> = {
  width: { name: () => t("files.optWidth"), help: () => t("files.optWidthHelp") },
  charset: { name: () => t("files.optCharset"), help: () => t("files.optCharsetHelp") },
  scale: { name: () => t("files.optScale"), help: () => t("files.optScaleHelp") },
  digits: {
    name: () => t("files.optDigits"),
    help: () => t("files.optDigitsHelp"),
    choices: { all: () => t("files.optDigitsAll"), spec: () => t("files.optDigitsSpec") },
  },
};
/** The option's name in the app's language. */
export const optionName = (option: ExportOption): string => optionTexts[option.id]?.name() ?? option.name;
/** The option's sentence in the app's language. */
export const optionHelp = (option: ExportOption): string => optionTexts[option.id]?.help() ?? option.description;
/** A choice of the option as the user reads it. */
export const choiceTitle = (option: ExportOption, choice: string): string => optionTexts[option.id]?.choices?.[choice]?.() ?? choice;
