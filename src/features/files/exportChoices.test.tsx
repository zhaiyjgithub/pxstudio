// The Export dialog's choices, without a core: the range, the channels, the
// option values and the options the export is called with.
import { expect, test } from "nsh/test";
import type { ExportFormat, ExportOption } from "pxstudio-core";
import {
  EDGE,
  channelsError,
  choicesError,
  currentValue,
  defaultChoices,
  choiceTitle,
  exportRequest,
  normalizeChannels,
  optionHelp,
  optionName,
  rangeError,
  withValue,
} from "./exportChoices";
const cursors = [
  { key: 3, sample: 1000 },
  { key: 4, sample: 3000 },
  { key: 5, sample: 1000 },
];
const width = { id: "width", name: "Width", description: "", kind: "number", numberDefault: 64, choices: [] } as unknown as ExportOption;
const charset = { id: "charset", name: "Charset", description: "", kind: "text", textDefault: ".#", choices: [] } as unknown as ExportOption;
const csv = { id: "csv", description: "CSV", extensions: ["csv"], logic: true, analog: true, options: [] } as ExportFormat;
const ascii = { id: "ascii", description: "ASCII", extensions: ["txt"], logic: true, analog: false, options: [width, charset] } as ExportFormat;
test("two cursors at one sample are a range error, the edges and one cursor are not", () => {
  const c = defaultChoices();
  expect(rangeError(c, cursors)).toBeNull();
  expect(rangeError({ ...c, from: "3", to: "4" }, cursors)).toBeNull();
  expect(rangeError({ ...c, from: "3", to: "5" }, cursors)).toContain("Data range error");
  expect(rangeError({ ...c, from: "3", to: "3" }, cursors)).toContain("Data range error");
  expect(rangeError({ ...c, from: "3", to: EDGE }, cursors)).toBeNull();
  // A cursor that is gone counts as the edge.
  expect(rangeError({ ...c, from: "99", to: "3" }, cursors)).toBeNull();
});
test("no channel is an error and all channels are kept as null", () => {
  expect(channelsError({ ...defaultChoices(), channels: [] })).toContain("at least one");
  expect(channelsError({ ...defaultChoices(), channels: [1] })).toBeNull();
  expect(choicesError({ ...defaultChoices(), channels: [] }, cursors, true)).not.toBeNull();
  // Not logic data: the channel and range choices do not apply.
  expect(choicesError({ ...defaultChoices(), channels: [] }, cursors, false)).toBeNull();
  expect(normalizeChannels([2, 0, 1, 1], [0, 1, 2])).toBeNull();
  expect(normalizeChannels([2, 0], [0, 1, 2])).toEqual([0, 2]);
  expect(normalizeChannels([], [0, 1, 2])).toEqual([]);
});
test("an option value equal to the default is not kept", () => {
  let values = withValue({}, width, { number: 20 });
  expect(values.width).toEqual({ id: "width", numberValue: 20 });
  expect(currentValue(width, values).number).toBe(20);
  expect(currentValue(width, {}).number).toBe(64);
  values = withValue(values, width, { number: 64 });
  expect(values.width).toBeUndefined();
  values = withValue(withValue(values, charset, { text: "01" }), width, { number: 8 });
  expect(Object.keys(values).sort()).toEqual(["charset", "width"]);
  expect(currentValue(charset, values).text).toBe("01");
});
test("the export request carries the range, the channels, the rows and the options", () => {
  // Nothing chosen: nothing but the rows (CSV) goes.
  expect(exportRequest(defaultChoices(), csv, true, cursors)).toEqual({ original: false });
  const c = { ...defaultChoices(true), from: "3", to: "4", channels: [0, 2] };
  expect(exportRequest(c, csv, true, cursors)).toEqual({ startSample: 1000, endSample: 3000, channels: [0, 2], original: true });
  // One end at the edge is left out; another format has no rows.
  expect(exportRequest({ ...c, from: EDGE }, ascii, true, cursors)).toEqual({ endSample: 3000, channels: [0, 2] });
  // Not logic data: no range, channels or rows.
  expect(exportRequest(c, csv, false, cursors)).toEqual({});
  // Options: only those of the format that were changed.
  const values = withValue(withValue({}, width, { number: 20 }), { ...charset, id: "other" } as ExportOption, { text: "x" });
  expect(exportRequest({ ...defaultChoices(), values }, ascii, true, cursors)).toEqual({
    options: [{ id: "width", numberValue: 20 }],
  });
});

test("a bool option is kept when it differs from its default and sent as a bool", () => {
  const flag = { id: "flag", name: "Flag", description: "", kind: "bool", boolDefault: true, choices: [] } as unknown as ExportOption;
  const format = { ...ascii, options: [flag] } as ExportFormat;
  expect(currentValue(flag, {}).bool).toBe(true);
  let values = withValue({}, flag, { bool: false });
  expect(values.flag).toEqual({ id: "flag", boolValue: false });
  expect(currentValue(flag, values).bool).toBe(false);
  expect(exportRequest({ ...defaultChoices(), values }, format, true, cursors).options).toEqual([{ id: "flag", boolValue: false }]);
  values = withValue(values, flag, { bool: true });
  expect(values.flag).toBeUndefined();
  expect(exportRequest({ ...defaultChoices(), values }, format, true, cursors).options).toBeUndefined();
});
test("a choice option keeps the picked choice and its default is left out", () => {
  const digits = { id: "digits", name: "Digits", description: "", kind: "choice", textDefault: "all", choices: ["all", "spec"] } as unknown as ExportOption;
  const format = { ...ascii, options: [digits] } as ExportFormat;
  expect(currentValue(digits, {}).text).toBe("all");
  const values = withValue({}, digits, { text: "spec" });
  expect(values.digits).toEqual({ id: "digits", textValue: "spec" });
  expect(exportRequest({ ...defaultChoices(), values }, format, true, cursors).options).toEqual([{ id: "digits", textValue: "spec" }]);
  expect(withValue(values, digits, { text: "all" }).digits).toBeUndefined();
});
test("a value for an option the format does not have is not sent", () => {
  const values = withValue({}, width, { number: 20 });
  expect(exportRequest({ ...defaultChoices(), values }, csv, true, cursors).options).toBeUndefined();
});
test("the known options are named in the app's language, the others keep the core's words", () => {
  expect(optionName(width)).toBe("Width");
  expect(optionHelp(width)).toBe("Number of samples per line");
  expect(optionName(charset)).toBe("Charset");
  const digits = { id: "digits", name: "core", description: "core help", kind: "choice", choices: ["all", "spec"] } as unknown as ExportOption;
  expect(optionName(digits)).toBe("Digits");
  expect(choiceTitle(digits, "spec")).toBe("As the channel's precision");
  expect(choiceTitle(digits, "unknown")).toBe("unknown");
  const unknown = { id: "other", name: "Other", description: "Does a thing", kind: "text", choices: [] } as unknown as ExportOption;
  expect(optionName(unknown)).toBe("Other");
  expect(optionHelp(unknown)).toBe("Does a thing");
});
