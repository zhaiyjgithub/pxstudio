// The path and name rules of the files feature: pure functions.
import { expect, test } from "nsh/test";
import type { ExportFormat } from "pxstudio-core";
import {
  baseName,
  checkOpenPath,
  configName,
  defaultName,
  dirName,
  extensionOf,
  formatForPath,
  formatsFor,
  initialFormat,
  joinPath,
  labelsOf,
  needsSavePrompt,
  percent,
  pushRecent,
  replaceExtension,
  stamp,
  withExtension,
} from "./names";

const fmt = (id: string, extensions: string[], logic = true, analog = false): ExportFormat => ({
  id,
  description: id.toUpperCase(),
  extensions,
  logic,
  analog,
  options: [],
});
const formats = [fmt("csv", ["csv"]), fmt("vcd", ["vcd"]), fmt("wav", ["wav"], false, true)];

test("paths split and join on both separators", () => {
  expect(baseName("/a/b/c.dsl")).toBe("c.dsl");
  expect(baseName("C:\\a\\c.dsl")).toBe("c.dsl");
  expect(baseName("c.dsl")).toBe("c.dsl");
  expect(dirName("/a/b/c.dsl")).toBe("/a/b");
  expect(dirName("/c.dsl")).toBe("/");
  expect(dirName("C:\\c.dsl")).toBe("C:\\");
  expect(dirName("c.dsl")).toBe("");
  expect(joinPath("/a", "c.dsl")).toBe("/a/c.dsl");
  expect(joinPath("/a/", "c.dsl")).toBe("/a/c.dsl");
  expect(joinPath("C:\\a", "c.dsl")).toBe("C:\\a\\c.dsl");
  expect(joinPath("", "c.dsl")).toBe("c.dsl");
});

test("extensions are found, added and replaced", () => {
  expect(extensionOf("/a/b.CSV")).toBe("csv");
  expect(extensionOf("/a.b/c")).toBe("");
  expect(extensionOf(".hidden")).toBe("");
  expect(withExtension("/a/b", "csv")).toBe("/a/b.csv");
  expect(withExtension("/a/b.txt", "csv")).toBe("/a/b.txt");
  expect(replaceExtension("/a/b.csv", "vcd")).toBe("/a/b.vcd");
  expect(replaceExtension("/a/b", "vcd")).toBe("/a/b.vcd");
});

test("default names carry the device, mode and time", () => {
  const now = new Date(2024, 0, 2, 3, 4, 5);
  expect(stamp(now)).toBe("240102-030405");
  expect(defaultName({ name: "Demo Device", workMode: "logic" }, now, "dsl")).toBe("Demo-Device-la-240102-030405.dsl");
  expect(defaultName({ name: " ", workMode: "unknown" }, now, "csv")).toBe("capture-240102-030405.csv");
  // PXTOOL's lower-case mode acronyms (parity decision B4).
  expect(defaultName({ name: "DSCope", workMode: "dso" }, now, "csv")).toBe("DSCope-osc-240102-030405.csv");
  expect(defaultName({ name: "DSCope", workMode: "analog" }, now, "csv")).toBe("DSCope-daq-240102-030405.csv");
  expect(defaultName(null, now, "csv")).toBe("capture-240102-030405.csv");
});

test("formats follow the work mode and the path's extension", () => {
  expect(formatsFor(formats, "logic").map((f) => f.id)).toEqual(["csv", "vcd"]);
  expect(formatsFor(formats, "dso").map((f) => f.id)).toEqual(["wav"]);
  expect(formatsFor(formats, "unknown")).toHaveLength(3);
  expect(formatForPath(formats, "/a/b.VCD")?.id).toBe("vcd");
  expect(formatForPath(formats, "/a/b.txt")).toBeUndefined();
  expect(initialFormat(formats, "vcd")?.id).toBe("vcd");
  expect(initialFormat(formats, "gone")?.id).toBe("csv");
  expect(initialFormat([fmt("x", ["x"])], null)?.id).toBe("x");
  expect(initialFormat([], null)).toBeUndefined();
});

test("the open dialog accepts .dsl paths only", () => {
  expect(checkOpenPath("")).not.toBeNull();
  expect(checkOpenPath("  ")).not.toBeNull();
  expect(checkOpenPath("/a/b.txt")).toBe("Only .dsl data files open here.");
  expect(checkOpenPath(" /a/b.DSL ")).toBeNull();
});

test("only unsaved hardware data is asked about", () => {
  expect(needsSavePrompt({ isHardware: true }, true)).toBe(true);
  expect(needsSavePrompt({ isHardware: true }, false)).toBe(false);
  expect(needsSavePrompt({ isHardware: false }, true)).toBe(false);
  expect(needsSavePrompt(null, true)).toBe(false);
});

test("recent files keep the newest first, once, and a limit", () => {
  expect(pushRecent(["/a", "/b"], "/b")).toEqual(["/b", "/a"]);
  expect(pushRecent(["/a"], "/c", 2)).toEqual(["/c", "/a"]);
  expect(pushRecent(["/a", "/b"], "/c", 2)).toEqual(["/c", "/a"]);
  expect(labelsOf(["/x/a.dsl", "/y/a.dsl", "/x/b.dsl"])).toEqual(["a.dsl (/x)", "a.dsl (/y)", "b.dsl"]);
  expect(percent(0.456)).toBe(46);
  expect(percent(2)).toBe(100);
  expect(percent(-1)).toBe(0);
});

test("a session configuration is named after the driver and the mode", () => {
  expect(configName({ driver: "virtual-demo", workMode: "logic" })).toBe("virtual-demo0.dsc");
  expect(configName({ driver: "DSCope", workMode: "dso" })).toBe("DSCope1.dsc");
  expect(configName({ driver: "my driver", workMode: "analog" })).toBe("my-driver2.dsc");
  expect(configName(null)).toBe("session.dsc");
});
