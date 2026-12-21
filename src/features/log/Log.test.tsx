// The Log panel: lists what arrives, narrows by level and search, clears, and
// keeps its level. The messages are the fixture's (see testing/Fixture.tsx).
import { expect, open, test } from "nsh/test";
import { parseLevel } from "./log";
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
  expect(parseLevel(null)).toBe("info");
  expect(parseLevel("not json")).toBe("info");
  expect(parseLevel(JSON.stringify({ level: "verbose" }))).toBe("info");
  expect(parseLevel(JSON.stringify({ level: "warning" }))).toBe("warning");
});
