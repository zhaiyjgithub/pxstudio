// Settings: opens with its shortcut (Mod+,), sets the appearance, rebinds a
// command's keys (a bad or taken keystroke is refused), resets, and reads its
// saved state back. Escape and Done close it.
import { expect, open, test } from "nsh/test";
import { checkShortcut, displayStorageKey, normalizeKeystroke, parseDisplay, parseOverrides } from "./settings";
const appearanceKey = "pxstudio.appearance.v1";
const settingsKey = "pxstudio.settings.v1";
const languageKey = "pxstudio.language.v1";
const fixture = (storage: Record<string, string> = {}) =>
  open("./testing/Fixture.tsx", { platform: "macos", width: 900, height: 700, storage });
type App = Awaited<ReturnType<typeof fixture>>;
const shown = async (app: App) => {
  await app.waitFor("Appearance: system", { timeout: 150000 });
  // The menu is set once the shell has rendered.
  await new Promise((r) => setTimeout(r, 500));
  await app.keyboard.press("mod+,");
  await app.waitFor("label:Settings sections");
};
const keyboardTab = async (app: App) => {
  await shown(app);
  await app.press("role:tab[Keyboard]");
  await app.waitFor("label:Shortcut for Zoom to Fit");
};
const saved = (app: App) => JSON.parse(app.storage()[settingsKey] ?? "null");
test("Mod+, opens Settings; Escape and Done close it", async () => {
  const app = await fixture();
  await shown(app);
  expect(app.accessibility("role:tab[General]")?.selected).toBe(true);
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.count("label:Settings sections") === 0, { timeout: 10000 });
  await app.keyboard.press("mod+,");
  await app.waitFor("label:Settings sections");
  await app.press("label:Done");
  await app.waitUntil(() => app.count("label:Settings sections") === 0, { timeout: 10000 });
}, 180000);
test("choosing an appearance applies and saves it", async () => {
  const app = await fixture();
  await shown(app);
  await app.press("Dark");
  await app.waitFor("Appearance: dark");
  await app.waitUntil(() => app.storage()[appearanceKey] === "dark", { timeout: 5000 });
  await app.press("Light");
  await app.waitFor("Appearance: light");
  expect(app.storage()[appearanceKey]).toBe("light");
}, 180000);
test("choosing a language shows it at once and saves it", async () => {
  const app = await fixture();
  await shown(app);
  expect(app.storage()[languageKey]).toBeUndefined();
  await app.press("id:language:zh-CN");
  await app.waitFor("label:设置分类");
  await app.waitUntil(() => app.storage()[languageKey] === "zh-CN", { timeout: 5000 });
  await app.press("id:language:en");
  await app.waitFor("label:Settings sections");
  await app.waitUntil(() => app.storage()[languageKey] === "en", { timeout: 5000 });
  // System forgets the choice; the system's language here is English.
  await app.press("id:language:system");
  await app.waitUntil(() => app.storage()[languageKey] === undefined, { timeout: 5000 });
  expect(app.count("label:Settings sections")).toBe(1);
}, 180000);
test("the saved language is read back at start", async () => {
  const app = await fixture({ [languageKey]: "zh-CN" });
  await app.waitFor("Appearance: system", { timeout: 150000 });
  await new Promise((r) => setTimeout(r, 500));
  await app.keyboard.press("mod+,");
  await app.waitFor("label:设置分类");
  expect(app.count("label:Settings sections")).toBe(0);
}, 180000);
test("a text that is not a language falls back to the system's", async () => {
  const app = await fixture({ [languageKey]: "klingon" });
  await shown(app);
  expect(app.count("label:Settings sections")).toBe(1);
}, 180000);
test("a command's keys are rebound, saved and reset", async () => {
  const app = await fixture();
  await keyboardTab(app);
  await app.waitFor("Fit keys: F10");
  await app.clear("label:Shortcut for Zoom to Fit");
  await app.type("label:Shortcut for Zoom to Fit", "mod+9");
  await app.keyboard.press("enter");
  await app.waitFor("Fit keys: ⌘9");
  await app.waitUntil(() => saved(app)?.shortcuts?.["view.fit"] === "mod+9", { timeout: 5000 });
  // Reset puts the default back and drops the saved override.
  await app.press("label:Reset Zoom to Fit shortcut");
  await app.waitFor("Fit keys: F10");
  await app.waitUntil(() => saved(app)?.shortcuts?.["view.fit"] === undefined, { timeout: 5000 });
}, 180000);
test("an empty field removes the shortcut", async () => {
  const app = await fixture();
  await keyboardTab(app);
  await app.clear("label:Shortcut for Zoom to Fit");
  await app.keyboard.press("enter");
  await app.waitFor("Fit keys: none");
  expect(saved(app).shortcuts["view.fit"]).toBe("");
}, 180000);
test("a keystroke another command has is refused", async () => {
  const app = await fixture();
  await keyboardTab(app);
  await app.clear("label:Shortcut for Zoom to Fit");
  // Zoom In has ⌘= (mod+plus) besides F8.
  await app.type("label:Shortcut for Zoom to Fit", "mod+plus");
  await app.keyboard.press("enter");
  await app.waitFor("⌘= is already used by another command.");
  expect(app.texts()).toContain("Fit keys: F10");
  expect(app.storage()[settingsKey]).toBeUndefined();
}, 180000);
test("a text that is not a keystroke is refused", async () => {
  const app = await fixture();
  await keyboardTab(app);
  await app.clear("label:Shortcut for Zoom to Fit");
  await app.type("label:Shortcut for Zoom to Fit", "banana");
  await app.keyboard.press("enter");
  await app.waitUntil(() => app.texts().some((t) => t.includes("is not a keystroke")), { timeout: 5000 });
  expect(app.texts()).toContain("Fit keys: F10");
}, 180000);
test("Reset all shortcuts restores every default", async () => {
  const app = await fixture({ [settingsKey]: JSON.stringify({ shortcuts: { "view.fit": "mod+9", "view.zoomIn": "" } }) });
  await keyboardTab(app);
  await app.waitFor("Fit keys: ⌘9");
  await app.waitFor("Zoom In keys: none");
  await app.press("label:Reset all shortcuts");
  await app.waitFor("Fit keys: F10");
  await app.waitFor("Zoom In keys: F8");
}, 180000);
test("the filter narrows the commands", async () => {
  const app = await fixture();
  await keyboardTab(app);
  await app.type("label:Filter commands", "zoom to");
  await app.waitUntil(() => app.count("label:Shortcut for Zoom In") === 0, { timeout: 5000 });
  expect(app.count("label:Shortcut for Zoom to Fit")).toBe(1);
}, 180000);
test("saved shortcuts are read back at start", async () => {
  const app = await fixture({ [settingsKey]: JSON.stringify({ shortcuts: { "view.fit": "mod+8" } }) });
  await app.waitFor("Fit keys: ⌘8", { timeout: 150000 });
}, 180000);
test("keystrokes are normalized, checked and parsed", () => {
  expect(normalizeKeystroke("  Mod + Shift + K ")).toBe("mod+shift+k");
  expect(checkShortcut("Mod+9", [], "macos")).toEqual({ keys: "mod+9" });
  expect(checkShortcut("", ["mod+0"], "macos")).toEqual({ keys: "" });
  expect("error" in checkShortcut("shift+mod+0", ["mod+shift+0"], "macos")).toBe(true);
  expect("error" in checkShortcut("mod+q", [], "macos")).toBe(true);
  expect("error" in checkShortcut("alt+f4", [], "windows")).toBe(true);
  expect("error" in checkShortcut("mod+kk", [], "macos")).toBe(true);
  expect(parseOverrides("not json")).toEqual({});
  expect(parseOverrides(JSON.stringify({ shortcuts: { a: "f1", b: 3 } }))).toEqual({ a: "f1" });
});

// ---- display options ----
// The core is one per test process: each test that changes an option puts it back.
const switchOf = (app: App, id: string) => app.accessibility(`id:${id}`)?.checked;
const restoreDisplay = async (app: App) => {
  for (const [id, want] of [
    ["display:auto-scroll", true],
    ["display:trig-middle", true],
    ["display:abort-data", false],
  ] as const) {
    if (switchOf(app, id) !== String(want)) await app.press(`id:${id}`);
    await app.waitUntil(() => switchOf(app, id) === String(want), { timeout: 10000 });
  }
};
test("the display options show the core's values: follow and centre on, keep aborted data off", async () => {
  const app = await fixture();
  await shown(app);
  await app.waitFor("Display");
  await app.waitUntil(() => app.accessibility("id:display:auto-scroll")?.disabled === false, { timeout: 20000 });
  expect(switchOf(app, "display:auto-scroll")).toBe("true");
  expect(switchOf(app, "display:trig-middle")).toBe("true");
  expect(switchOf(app, "display:abort-data")).toBe("false");
}, 180000);
test("each display option is sent to the core and saved", async () => {
  const app = await fixture();
  await shown(app);
  await app.waitUntil(() => app.accessibility("id:display:auto-scroll")?.disabled === false, { timeout: 20000 });
  try {
    await app.press("id:display:auto-scroll");
    await app.waitUntil(() => switchOf(app, "display:auto-scroll") === "false", { timeout: 10000 });
    await app.waitUntil(() => app.storage()[displayStorageKey] !== undefined, { timeout: 5000 });
    expect(JSON.parse(app.storage()[displayStorageKey])).toEqual({ autoScroll: false, trigPosMiddle: true, usedAbortData: false });
    await app.press("id:display:trig-middle");
    await app.waitUntil(() => switchOf(app, "display:trig-middle") === "false", { timeout: 10000 });
    await app.press("id:display:abort-data");
    await app.waitUntil(() => switchOf(app, "display:abort-data") === "true", { timeout: 10000 });
    await app.waitUntil(() => JSON.parse(app.storage()[displayStorageKey]).usedAbortData === true, { timeout: 5000 });
    expect(JSON.parse(app.storage()[displayStorageKey])).toEqual({ autoScroll: false, trigPosMiddle: false, usedAbortData: true });
  } finally {
    await restoreDisplay(app);
  }
}, 180000);
test("saved display options are applied to the core at start", async () => {
  const app = await fixture({ [displayStorageKey]: JSON.stringify({ autoScroll: false, trigPosMiddle: false, usedAbortData: true }) });
  await shown(app);
  try {
    await app.waitUntil(() => switchOf(app, "display:abort-data") === "true", { timeout: 20000 });
    expect(switchOf(app, "display:auto-scroll")).toBe("false");
    expect(switchOf(app, "display:trig-middle")).toBe("false");
  } finally {
    await restoreDisplay(app);
  }
}, 180000);
test("bad saved display options are none", () => {
  expect(parseDisplay(null)).toBeNull();
  expect(parseDisplay("not json")).toBeNull();
  expect(parseDisplay(JSON.stringify({ autoScroll: true }))).toBeNull();
  expect(parseDisplay(JSON.stringify({ autoScroll: "yes", trigPosMiddle: true, usedAbortData: false }))).toBeNull();
  expect(parseDisplay(JSON.stringify({ autoScroll: false, trigPosMiddle: true, usedAbortData: true }))).toEqual({
    autoScroll: false,
    trigPosMiddle: true,
    usedAbortData: true,
  });
});
test("the display options are named in Chinese", async () => {
  const app = await fixture({ [languageKey]: "zh-CN" });
  await app.waitFor("Appearance: system", { timeout: 150000 });
  await new Promise((r) => setTimeout(r, 500));
  await app.keyboard.press("mod+,");
  await app.waitFor("label:设置分类");
  await app.waitFor("label:跟随最新数据");
  await app.waitFor("label:触发位置居中");
  await app.waitFor("label:保留中止的重复采集");
}, 180000);
