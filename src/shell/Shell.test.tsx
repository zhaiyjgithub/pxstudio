// The shell: title bar, toolbar, dock, status bar and the commands behind
// the menu. `nsh test` runs the real core on its demo device; the core is one
// per process, so the tests share one session and run in order.
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";
const layoutKey = "pxstudio.layout.v1";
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
  await app.waitFor("Demo Device", { timeout: 20000 });
  await app.waitFor("id:waveform");
  expect(app.count("id:title-bar")).toBe(1);
  expect(app.accessibility("role:toolbar[Capture]")).not.toBeNull();
  expect(app.accessibility("label:Start Capture")).not.toBeNull();
  // The waveform is the dock's only center panel; the side panels are tabs.
  expect(app.accessibility("role:tab[Waveform]")?.selected).toBe(true);
  expect(app.count("role:tab[Device]")).toBe(1);
  expect(app.count("role:tab[Decoders]")).toBe(1);
  // The bottom dock starts closed.
  expect(app.count("role:tab[Protocol]")).toBe(0);
  await app.waitFor("0 samples");
}, 180000);
test("Start Capture runs a capture and the status bar follows it", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  await app.waitUntil(() => app.texts().some((t) => /^[1-9]\d* channels$/.test(t)), { timeout: 10000 });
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
  await app.keyboard.press("mod+r");
  await app.waitUntil(() => status().state === "recording", { timeout: 20000 });
  await app.waitFor("label:Stop Capture");
  await app.keyboard.press("mod+r");
  await app.waitUntil(() => status().state === "stopped", { timeout: 20000 });
  await session.setWorkMode(mode);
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
test("the dock toggles open and closed, and the layout is saved", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  expect(app.accessibility("label:Side Panels")?.pressed).toBe("true");
  expect(app.accessibility("label:Lists")?.pressed).toBe("false");
  await app.press("label:Lists");
  await app.waitFor("role:tab[Protocol]");
  expect(app.accessibility("label:Lists")?.pressed).toBe("true");
  await app.press("label:Side Panels");
  await app.waitUntil(() => app.count("role:tab[Decoders]") === 0);
  expect(app.accessibility("label:Side Panels")?.pressed).toBe("false");
  await app.waitUntil(() => savedLayout(app)?.right?.open === false, { timeout: 5000 });
  expect(savedLayout(app).bottom.open).toBe(true);
}, 180000);
test("a saved layout is restored", async () => {
  const saved = {
    center: { type: "tabs", panels: ["waveform"] },
    right: { layout: { type: "tabs", panels: ["device", "trigger", "measure", "decoders", "search"] }, size: 300, open: false },
    bottom: { layout: { type: "tabs", panels: ["protocol", "log"] }, size: 220, open: true },
  };
  const app = await shell({ [layoutKey]: JSON.stringify(saved) });
  await app.waitFor("id:status-bar", { timeout: 150000 });
  await app.waitFor("role:tab[Log]");
  expect(app.count("role:tab[Decoders]")).toBe(0);
  expect(app.accessibility("label:Side Panels")?.pressed).toBe("false");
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
