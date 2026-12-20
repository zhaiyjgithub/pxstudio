// The shell: title bar, toolbar, dock, status bar and the commands behind
// the menu. `nsh test` runs the real core on its demo device; the core is one
// per process, so the tests share one session and run in order.
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";
const layoutKey = "pxstudio.layout.v2";
const sidebarKey = "pxstudio.sidebar.v1";
const shell = (storage: Record<string, string> = {}) =>
  open("../../App.tsx", { platform: "macos", width: 1280, height: 800, storage });
const savedLayout = (app: Awaited<ReturnType<typeof shell>>) => {
  const text = app.storage()[layoutKey];
  return text ? JSON.parse(text) : null;
};
test("the shell shows the title bar, toolbar, waveform and status bar", async () => {
  const app = await shell();
  // The first start of a freshly built runner can take a minute on macOS.
  await app.waitFor("id:status-bar", { timeout: 150000 });
  // The core may still be starting after the status bar shows (a freshly built runner).
  await app.waitFor("Demo Device", { timeout: 150000 });
  await app.waitFor("id:waveform");
  expect(app.count("id:title-bar")).toBe(1);
  expect(app.accessibility("role:toolbar[Capture]")).not.toBeNull();
  expect(app.accessibility("label:Start Capture")).not.toBeNull();
  // The waveform is the dock's center; the side panels are the activity bar's icons.
  expect(app.accessibility("role:tab[Waveform]")?.selected).toBe(true);
  expect(app.accessibility("role:tablist[Sidebar panels]")).not.toBeNull();
  for (const name of ["Device", "Trigger", "Measure", "Decoders", "Search"]) {
    expect(app.count(`role:tab[${name}]`)).toBe(1);
  }
  // The Device panel shows at first; the bottom dock starts closed.
  expect(app.accessibility("role:tab[Device]")?.selected).toBe(true);
  await app.waitFor("id:sidebar");
  expect(app.count("role:tab[Protocol]")).toBe(0);
  await app.waitFor("0 samples");
}, 180000);
test("Start Capture runs a capture and the status bar follows it", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  await app.waitUntil(() => app.texts().some((t) => /^[1-9]\d* channels$/.test(t)), { timeout: 150000 });
  await app.press("label:Start Capture");
  await app.waitUntil(() => app.texts().some((t) => /^[1-9][\d,]* samples$/.test(t)), { timeout: 20000 });
  await app.waitFor("Stopped", { timeout: 20000 });
  // The toolbar's action is Start again once the capture ended.
  expect(app.accessibility("label:Start Capture")).not.toBeNull();
}, 180000);
test("the application menu's shortcut starts a capture (Mod+R)", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  const status = await session.capture();
  const config = await session.sampleConfig();
  const mode = config().workMode;
  // The menu is set once the shell has rendered and the session is known.
  await app.waitUntil(() => app.accessibility("label:Start Capture")?.disabled === false, { timeout: 10000 });
  await new Promise((r) => setTimeout(r, 500));
  // The oscilloscope demo keeps capturing until it is stopped, so the shortcut's effect can be seen.
  await session.setWorkMode("dso");
  try {
    // The app hears the mode change through the core's events, after this realm does: a
    // shortcut pressed before then starts a logic capture, which ends before "recording"
    // can be seen. Wait until the app's own mode control says Oscilloscope.
    await app.waitFor("Oscilloscope", { timeout: 10000 });
    await app.waitUntil(() => app.accessibility("label:Start Capture")?.disabled === false, { timeout: 10000 });
    await app.keyboard.press("mod+r");
    await app.waitUntil(() => status().state === "recording", { timeout: 20000 });
    await app.waitFor("label:Stop Capture");
    await app.keyboard.press("mod+r");
    await app.waitUntil(() => status().state === "stopped", { timeout: 20000 });
  } finally {
    // A failure must not leave the demo in oscilloscope mode for the next tests.
    if (status().state === "recording") await session.stop();
    await session.setWorkMode(mode);
  }
}, 180000);
test("the zoom actions drive the view", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  const view = await session.viewState();
  await app.waitUntil(() => view().width > 100, { timeout: 10000 });
  await app.press("label:Zoom to Fit");
  await app.waitUntil(() => view().samplesPerPixel > 0, { timeout: 5000 });
  const fit = view().samplesPerPixel;
  await app.press("label:Zoom In");
  await app.waitUntil(() => view().samplesPerPixel < fit, { timeout: 5000 });
  await app.keyboard.press("mod+0");
  await app.waitUntil(() => view().samplesPerPixel === fit, { timeout: 5000 });
}, 180000);
test("the lists dock toggles open and closed, and the layout is saved", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  expect(app.accessibility("label:Lists")?.pressed).toBe("false");
  await app.press("label:Lists");
  await app.waitFor("role:tab[Protocol]");
  expect(app.accessibility("label:Lists")?.pressed).toBe("true");
  await app.waitUntil(() => savedLayout(app)?.bottom?.open === true, { timeout: 5000 });
  await app.keyboard.press("mod+j");
  await app.waitUntil(() => app.count("role:tab[Protocol]") === 0);
}, 180000);
test("a saved layout is restored", async () => {
  const saved = {
    center: { type: "tabs", panels: ["waveform"] },
    bottom: { layout: { type: "tabs", panels: ["protocol", "log"] }, size: 220, open: true },
  };
  const app = await shell({ [layoutKey]: JSON.stringify(saved) });
  await app.waitFor("id:status-bar", { timeout: 150000 });
  await app.waitFor("role:tab[Log]");
  expect(app.accessibility("label:Lists")?.pressed).toBe("true");
}, 180000);
test("a saved layout of another panel set is dropped for the default", async () => {
  const stale = { center: { type: "tabs", panels: ["waveform", "old-panel"] } };
  const app = await shell({ [layoutKey]: JSON.stringify(stale) });
  await app.waitFor("id:status-bar", { timeout: 150000 });
  await app.waitFor("role:tab[Decoders]");
  expect(app.count("role:tab[old-panel]")).toBe(0);
}, 180000);
test("the device tab lists the devices and marks the open one", async () => {
  const app = await shell();
  await app.waitFor("id:device-tab", { timeout: 150000 });
  await app.press("id:device-tab");
  await app.waitFor("Devices");
  const demo = app.accessibility("role:menuitemradio[Demo Device]");
  expect(demo?.checked).toBe("true");
  await app.press("role:menuitemradio[Demo Device]");
  await app.waitFor("Demo Device");
}, 180000);
test("an activity bar icon shows its panel; pressing it again hides the sidebar", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  await app.press("role:tab[Measure]");
  await app.waitUntil(() => app.accessibility("role:tab[Measure]")?.selected === true);
  expect(app.accessibility("role:tab[Device]")?.selected).toBe(false);
  expect(app.accessibility("id:sidebar")?.name).toContain("Measure");
  expect(JSON.parse(app.storage()[sidebarKey] ?? "{}").active ?? "measure").toBe("measure");
  await app.press("role:tab[Measure]");
  await app.waitUntil(() => app.count("id:sidebar") === 0);
  expect(app.accessibility("role:tab[Measure]")?.selected).toBe(false);
  expect(app.accessibility("label:Sidebar")?.pressed).toBe("false");
  // Mod+B brings back the last panel.
  await app.keyboard.press("mod+b");
  await app.waitFor("id:sidebar");
  expect(app.accessibility("role:tab[Measure]")?.selected).toBe(true);
}, 180000);
test("the sidebar's shortcuts and menu items choose its panel", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  await app.keyboard.press("mod+alt+4");
  await app.waitUntil(() => app.accessibility("role:tab[Decoders]")?.selected === true);
  await app.keyboard.press("mod+alt+1");
  await app.waitUntil(() => app.accessibility("role:tab[Device]")?.selected === true);
}, 180000);
test("a saved sidebar is restored, and a panel that no longer exists falls back", async () => {
  const app = await shell({ [sidebarKey]: JSON.stringify({ active: "search", width: 400 }) });
  await app.waitFor("id:status-bar", { timeout: 150000 });
  expect(app.accessibility("role:tab[Search]")?.selected).toBe(true);
  const hiddenApp = await shell({ [sidebarKey]: JSON.stringify({ active: null, width: 400 }) });
  await hiddenApp.waitFor("id:status-bar", { timeout: 150000 });
  expect(hiddenApp.count("id:sidebar")).toBe(0);
  const stale = await shell({ [sidebarKey]: JSON.stringify({ active: "old-panel", width: 400 }) });
  await stale.waitFor("id:status-bar", { timeout: 150000 });
  expect(stale.accessibility("role:tab[Device]")?.selected).toBe(true);
}, 180000);
test("the status bar shows the cursor delta once there are two cursors", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  const capture = await session.capture();
  if (capture().samples === 0) {
    await app.press("label:Start Capture");
    await app.waitUntil(() => capture().samples > 0 && capture().state === "stopped", { timeout: 30000 });
  }
  await session.clearCursors();
  expect(app.count("id:measure-readout")).toBe(0);
  // Cursors added through the app's own Measure panel reach its realm.
  await app.press("role:tab[Measure]");
  await app.waitFor("id:measure:add");
  await app.press("id:measure:add");
  await session.zoomFit(false);
  await app.press("id:measure:add");
  await app.waitFor("id:measure-readout", { timeout: 5000 });
  expect(app.texts().some((t) => t.startsWith("Δ "))).toBe(true);
  await session.clearCursors();
}, 180000);
test("the File toolbar and Mod+O open the files dialogs in the app", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  expect(app.accessibility("role:toolbar[Capture]")).not.toBeNull();
  await app.waitUntil(() => app.accessibility("label:Open…")?.disabled === false, { timeout: 10000 });
  await app.keyboard.press("mod+o");
  await app.waitFor("label:File path", { timeout: 5000 });
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.count("label:File path") === 0, { timeout: 5000 });
  await app.press("label:Open…");
  await app.waitFor("label:File path", { timeout: 5000 });
  await app.keyboard.press("escape");
}, 180000);
test("Mod+, opens Settings in the app, and a saved appearance is applied", async () => {
  const app = await shell({ "pxstudio.appearance.v1": "dark" });
  await app.waitFor("id:status-bar", { timeout: 150000 });
  await app.waitUntil(() => app.accessibility("label:Open…")?.disabled === false, { timeout: 10000 });
  await new Promise((r) => setTimeout(r, 500));
  await app.keyboard.press("mod+,");
  await app.waitFor("label:Settings sections", { timeout: 5000 });
  expect(app.accessibility("label:Appearance")).not.toBeNull();
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.count("label:Settings sections") === 0, { timeout: 5000 });
}, 180000);
test("the MCP panel is in the activity bar and the Log panel lists the messages", async () => {
  const saved = {
    center: { type: "tabs", panels: ["waveform"] },
    bottom: { layout: { type: "tabs", panels: ["protocol", "log"] }, size: 260, open: true },
  };
  const app = await shell({ [layoutKey]: JSON.stringify(saved) });
  await app.waitFor("id:status-bar", { timeout: 150000 });
  await app.press("role:tab[MCP]");
  await app.waitFor("Not available");
  await app.press("role:tab[Log]");
  await app.waitFor("label:Log messages", { timeout: 5000 });
  expect(app.count("Not available yet.")).toBe(0);
}, 180000);
