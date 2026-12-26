// The Log panel: lists what arrives, narrows by level and search, clears, and
// keeps its level. The log lines are the fixture's (see testing/Fixture.tsx); the
// real core's are in LogReal.test.tsx.
import { expect, open, test } from "nsh/test";
import { App as CoreApp } from "pxstudio-core";
import { fileStorageKey, parseFileSettings, parseLevel } from "./log";
const fixture = (storage: Record<string, string> = {}) =>
  open("./testing/Fixture.tsx", { platform: "macos", width: 900, height: 600, storage });
type App = Awaited<ReturnType<typeof fixture>>;
const send = async (app: App) => {
  await app.press("label:Send info");
  await app.press("label:Send warning");
  await app.press("label:Send error");
  await app.waitFor("Kept: 3");
};
test("a message the core emits is listed with its level", async () => {
  const app = await fixture();
  await app.waitFor("label:Log messages", { timeout: 150000 });
  await app.waitFor("No messages");
  expect(app.accessibility("label:Clear log")?.disabled).toBe(true);
  await app.press("label:Send info");
  await app.waitFor("Capture started");
  await app.waitFor("Info");
  expect(app.accessibility("label:Clear log")?.disabled).toBe(false);
}, 180000);
test("the level filter shows entries at or above it", async () => {
  const app = await fixture();
  await app.waitFor("label:Log level", { timeout: 150000 });
  await send(app);
  await app.waitFor("Sample rate lowered");
  await app.press("label:Log level");
  await app.press("role:option[Errors only]");
  await app.waitFor("Level: error");
  await app.waitFor("Device lost");
  expect(app.texts()).not.toContain("Capture started");
  expect(app.texts()).not.toContain("Sample rate lowered");
  await app.press("label:Log level");
  await app.press("role:option[Warnings and errors]");
  await app.waitFor("Sample rate lowered");
  expect(app.texts()).not.toContain("Capture started");
  expect(JSON.parse(app.storage()["pxstudio.log.v1"])).toEqual({ level: "warning" });
}, 180000);
test("the search narrows the list", async () => {
  const app = await fixture();
  await app.waitFor("label:Search log", { timeout: 150000 });
  await send(app);
  await app.type("label:Search log", "lost");
  await app.waitFor("Device lost");
  expect(app.texts()).not.toContain("Capture started");
  await app.clear("label:Search log");
  await app.type("label:Search log", "nothing like it");
  await app.waitFor("No messages match");
}, 180000);
test("Next and Previous move through the matches, around the ends", async () => {
  const app = await fixture();
  await app.waitFor("label:Search log", { timeout: 150000 });
  await send(app);
  expect(app.accessibility("label:Next match")?.disabled).toBe(true);
  await app.type("label:Search log", "e");
  await app.waitFor("label:Next match");
  expect(app.accessibility("label:Next match")?.disabled).toBe(false);
  await app.press("label:Next match");
  await app.waitFor("1 of 3");
  await app.press("label:Next match");
  await app.waitFor("2 of 3");
  await app.press("label:Next match");
  await app.press("label:Next match");
  await app.waitFor("1 of 3");
  await app.press("label:Previous match");
  await app.waitFor("3 of 3");
  // A new query starts over.
  await app.type("label:Search log", "d");
  expect(app.texts()).not.toContain("3 of 3");
}, 180000);
test("Enter in the search field goes to the next match", async () => {
  const app = await fixture();
  await app.waitFor("label:Search log", { timeout: 150000 });
  await send(app);
  await app.type("label:Search log", "e");
  await app.keyboard.press("enter");
  await app.waitFor("1 of 3");
}, 180000);
test("Exact matches case and whole words only", async () => {
  const app = await fixture();
  await app.waitFor("label:Search log", { timeout: 150000 });
  await send(app);
  await app.type("label:Search log", "ample");
  await app.waitFor("Sample rate lowered");
  await app.press("label:Exact");
  await app.waitFor("No messages match");
  await app.clear("label:Search log");
  await app.type("label:Search log", "lost");
  await app.waitFor("Device lost");
  await app.clear("label:Search log");
  await app.type("label:Search log", "Lost");
  await app.waitFor("No messages match");
  await app.press("label:Exact");
  await app.waitFor("Device lost");
}, 180000);
test("the match controls are named in Chinese", async () => {
  const app = await fixture({ "pxstudio.language.v1": "zh-CN" });
  await app.waitFor("label:上一个匹配", { timeout: 150000 });
  await app.waitFor("label:下一个匹配");
  await app.waitFor("label:精确匹配");
}, 180000);
test("Clear empties the list", async () => {
  const app = await fixture();
  await app.waitFor("label:Clear log", { timeout: 150000 });
  await send(app);
  await app.press("label:Clear log");
  await app.waitFor("Kept: 0");
  await app.waitFor("No messages");
  expect(app.accessibility("label:Clear log")?.disabled).toBe(true);
  // Messages after a clear are listed again.
  await app.press("label:Send error");
  await app.waitFor("Device lost");
}, 180000);
test("a saved level is read back", async () => {
  const app = await fixture({ "pxstudio.log.v1": JSON.stringify({ level: "error" }) });
  await app.waitFor("Level: error", { timeout: 150000 });
  await send(app);
  await app.waitFor("Device lost");
  expect(app.texts()).not.toContain("Capture started");
}, 180000);
test("a bad saved level falls back to all", () => {
  expect(parseLevel(null)).toBe("detail");
  expect(parseLevel("not json")).toBe("detail");
  expect(parseLevel(JSON.stringify({ level: "verbose" }))).toBe("detail");
  expect(parseLevel(JSON.stringify({ level: "warning" }))).toBe("warning");
  expect(parseLevel(JSON.stringify({ level: "debug" }))).toBe("debug");
});

// ---- the log file options ----
// The core is one per test process: each test that changes the settings puts
// them back (info, saved) before it ends.
const fileKey = fileStorageKey;
const options = async (app: App, started = true) => {
  await app.waitFor("label:Log options", { timeout: 150000 });
  // The core's start takes a while; changing the options waits for it.
  if (started) await coreStarted();
  await app.press("label:Log options");
  await app.waitFor("label:Save log to file");
};
const coreStarted = () => CoreApp.session().then(() => undefined, () => undefined);
/** The size the options show: "123 bytes". */
const sizeShown = (app: App) => {
  const text = app.texts().find((x) => /^\d+ bytes$/.test(x));
  return text === undefined ? undefined : Number(text.split(" ")[0]);
};
const restore = async (app: App) => {
  if (app.accessibility("label:Save log to file")?.checked === "false") await app.press("label:Save log to file");
  await app.waitUntil(() => app.accessibility("label:Save log to file")?.checked === "true", { timeout: 10000 });
  await app.press("label:Level written to the file");
  await app.press("role:option[Info]");
  await app.waitUntil(() => JSON.parse(app.storage()[fileKey] ?? "{}").level === 3, { timeout: 5000 });
};
test("the options show this start's log file, saved by default, and no append option", async () => {
  const app = await fixture();
  await options(app);
  // The file of this start exists from the start of the app: `logs/<start time>.jsonl`.
  await app.waitUntil(() => app.texts().some((x) => x.endsWith(".jsonl")), { timeout: 150000 });
  await app.waitUntil(() => sizeShown(app) !== undefined, { timeout: 10000 });
  expect(sizeShown(app)).toBeGreaterThan(0);
  expect(app.accessibility("label:Save log to file")?.checked).toBe("true");
  expect(app.accessibility("label:Add to the existing file")).toBeNull();
  expect(app.accessibility("id:log:open-file")?.disabled).toBe(false);
  expect(app.accessibility("id:log:clear-file")?.disabled).toBe(false);
}, 180000);
test("saving off and on, Clear file empties the file, and the settings are saved", async () => {
  const app = await fixture();
  await options(app);
  await app.waitUntil(() => sizeShown(app) !== undefined, { timeout: 150000 });
  try {
    await app.press("label:Save log to file");
    await app.waitUntil(() => app.accessibility("label:Save log to file")?.checked === "false", { timeout: 10000 });
    await app.waitUntil(() => app.storage()[fileKey] !== undefined, { timeout: 5000 });
    expect(JSON.parse(app.storage()[fileKey])).toEqual({ level: 3, saveToFile: false });
    await app.press("label:Save log to file");
    await app.waitUntil(() => app.accessibility("label:Save log to file")?.checked === "true", { timeout: 10000 });
    // A level change is logged by the core, so the file grows.
    const before = sizeShown(app) ?? 0;
    await app.press("label:Level written to the file");
    await app.press("role:option[Debug]");
    await app.waitUntil(() => (sizeShown(app) ?? 0) > before, { timeout: 10000 });
    await app.waitUntil(() => JSON.parse(app.storage()[fileKey]).level === 4, { timeout: 5000 });
    expect(JSON.parse(app.storage()[fileKey])).toEqual({ level: 4, saveToFile: true });
    // Clear leaves the first line of the file only: smaller than before.
    const grown = sizeShown(app) ?? 0;
    await app.press("id:log:clear-file");
    await app.waitUntil(() => (sizeShown(app) ?? grown) < grown, { timeout: 10000 });
    expect(sizeShown(app)).toBeGreaterThan(0);
  } finally {
    await restore(app);
  }
}, 180000);
test("saved settings are applied at startup, and the append the first version saved is ignored", async () => {
  const app = await fixture({ [fileKey]: JSON.stringify({ level: 5, saveToFile: false, append: true }) });
  await options(app, false);
  try {
    await app.waitUntil(() => app.accessibility("label:Save log to file")?.checked === "false", { timeout: 150000 });
    await app.waitFor("Detail");
    expect(app.accessibility("label:Add to the existing file")).toBeNull();
  } finally {
    await restore(app);
  }
}, 180000);
test("bad saved log file settings are none, and a saved append is dropped", () => {
  expect(parseFileSettings(null)).toBeNull();
  expect(parseFileSettings("not json")).toBeNull();
  expect(parseFileSettings(JSON.stringify({ level: 9, saveToFile: true }))).toBeNull();
  expect(parseFileSettings(JSON.stringify({ level: 2.5, saveToFile: true }))).toBeNull();
  expect(parseFileSettings(JSON.stringify({ level: 2, saveToFile: "yes" }))).toBeNull();
  expect(parseFileSettings(JSON.stringify({ level: 2 }))).toBeNull();
  // The settings of the first version had `append`: they are read, and it is ignored.
  expect(parseFileSettings(JSON.stringify({ level: 2, saveToFile: false, append: true }))).toEqual({ level: 2, saveToFile: false });
  expect(parseFileSettings(JSON.stringify({ level: 4, saveToFile: true, append: false }))).toEqual({ level: 4, saveToFile: true });
  expect(parseFileSettings(JSON.stringify({ level: 4, saveToFile: true }))).toEqual({ level: 4, saveToFile: true });
});
test("the log options are named in Chinese", async () => {
  const app = await fixture({ "pxstudio.language.v1": "zh-CN" });
  await app.waitFor("label:日志选项", { timeout: 150000 });
  await app.press("label:日志选项");
  await app.waitFor("label:保存日志到文件");
  await app.waitFor("label:写入文件的级别");
  await app.waitFor("打开日志文件夹");
  await app.waitFor("清空文件");
}, 180000);
