// The import formats' pure rules, without a core: which format a file is, the
// file types each dialog offers and the text of a failure.
import { expect, test } from "nsh/test";
import type { ImportFormat } from "pxstudio-core";
import { allFilters, formatFilters, importFormatIds, reasonOf, reasonText, resolveImportFormat } from "./formats";

const make = (id: string, extensions: string[]) => ({ id, description: id, extensions, options: [] }) as ImportFormat;
const formats = [make("binary", []), make("csv", ["csv"]), make("saleae", ["csv"]), make("vcd", ["vcd"]), make("wav", ["wav"]), make("null", [])];

test("the format is the id's, else the first that lists the extension", () => {
  expect(resolveImportFormat(formats, "vcd", "csv")?.id).toBe("vcd");
  expect(resolveImportFormat(formats, "", "csv")?.id).toBe("csv");
  expect(resolveImportFormat(formats, "", ".WAV")?.id).toBe("wav");
  // An id no format has falls back to the extension.
  expect(resolveImportFormat(formats, "nope", "vcd")?.id).toBe("vcd");
});

test("a file no format claims has no format", () => {
  expect(resolveImportFormat(formats, "", "txt")).toBeUndefined();
  expect(resolveImportFormat(formats, "", "")).toBeUndefined();
  expect(resolveImportFormat(formats, "nope", "")).toBeUndefined();
});

test("a format with no extension offers any file", () => {
  expect(formatFilters(formats[0])).toBeUndefined();
  expect(formatFilters(formats[1])?.[0].extensions).toEqual(["csv"]);
});

test("Import Other Formats offers every extension, then each format's own", () => {
  const filters = allFilters(formats) ?? [];
  expect(filters[0].extensions).toEqual(["csv", "vcd", "wav"]);
  expect(filters.length).toBe(5);
  expect(allFilters([formats[0]])).toBeUndefined();
});

test("the ids are the 13 formats in the core's order", () => {
  expect(importFormatIds.length).toBe(13);
  expect(importFormatIds[0]).toBe("binary");
  expect(importFormatIds[12]).toBe("wav");
});

test("a failure's reason is read from the core's message", () => {
  expect(reasonOf("import:parseFailed")).toBe("parseFailed");
  expect(reasonOf("no such file")).toBeNull();
  expect(reasonText("import:emptyFile")).toBe("The file is empty.");
  expect(reasonText("option samplerate takes a decimal whole number")).toBe("option samplerate takes a decimal whole number");
  expect(reasonText("import:somethingNew")).toBe("import:somethingNew");
});
