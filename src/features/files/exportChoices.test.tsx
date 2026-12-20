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
  exportRequest,
  normalizeChannels,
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
