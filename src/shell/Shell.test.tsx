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
  await app.waitFor("Connect an AI tool");
  await app.press("role:tab[Log]");
  await app.waitFor("label:Log messages", { timeout: 5000 });
  expect(app.count("Not available yet.")).toBe(0);
}, 180000);
// ---- keyboard (parity decision B5) ----
const sidebarSaved = (app: Awaited<ReturnType<typeof shell>>) => JSON.parse(app.storage()[sidebarKey] ?? "{}").active as string | undefined;
// A shell with a capture on the demo device, no cursors, and the waveform laid out.
const prepared = async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  await app.waitUntil(() => app.texts().some((t) => /^[1-9]\d* channels$/.test(t)), { timeout: 150000 });
  const capture = await session.capture();
  if (capture().samples === 0 || capture().state !== "stopped") {
    await app.press("label:Start Capture");
    await app.waitUntil(() => capture().samples > 0 && capture().state === "stopped", { timeout: 30000 });
  }
  const view = await session.viewState();
  await app.waitUntil(() => view().width > 100, { timeout: 10000 });
  await session.clearCursors();
  // The menu and the key bindings are set once the shell has rendered.
  await new Promise((r) => setTimeout(r, 500));
  return { app, session, view };
};
const inView = (v: { offsetSamples: number; samplesPerPixel: number; width: number }, sample: number) =>
  sample >= v.offsetSamples && sample <= v.offsetSamples + v.samplesPerPixel * v.width;
test("F8, F9 and F10 zoom in, out and to fit", async () => {
  const { app, session, view } = await prepared();
  await session.zoomFit();
  await app.waitUntil(() => view().samplesPerPixel > 0, { timeout: 5000 });
  const fit = view().samplesPerPixel;
  await app.keyboard.press("f8");
  await app.waitUntil(() => view().samplesPerPixel < fit, { timeout: 5000 });
  await app.keyboard.press("f10");
  await app.waitUntil(() => view().samplesPerPixel === fit, { timeout: 5000 });
  await app.keyboard.press("f8");
  await app.waitUntil(() => view().samplesPerPixel < fit, { timeout: 5000 });
  const zoomed = view().samplesPerPixel;
  await app.keyboard.press("f9");
  await app.waitUntil(() => view().samplesPerPixel > zoomed, { timeout: 5000 });
  // The old keys still work: Mod+0 fits, Left zooms in, Right zooms out.
  await app.keyboard.press("mod+0");
  await app.waitUntil(() => view().samplesPerPixel === fit, { timeout: 5000 });
  await app.keyboard.press("left");
  await app.waitUntil(() => view().samplesPerPixel < fit, { timeout: 5000 });
  const inned = view().samplesPerPixel;
  await app.keyboard.press("right");
  await app.waitUntil(() => view().samplesPerPixel > inned, { timeout: 5000 });
  await session.zoomFit();
}, 180000);
test("F1 starts and F2 stops a capture", async () => {
  const { app, session } = await prepared();
  const status = await session.capture();
  const config = await session.sampleConfig();
  const mode = config().workMode;
  await app.waitUntil(() => app.accessibility("label:Start Capture")?.disabled === false, { timeout: 10000 });
  // The oscilloscope demo keeps capturing until it is stopped.
  await session.setWorkMode("dso");
  try {
    await app.waitFor("Oscilloscope", { timeout: 10000 });
    await app.waitUntil(() => app.accessibility("label:Start Capture")?.disabled === false, { timeout: 10000 });
    await app.keyboard.press("f1");
    await app.waitUntil(() => status().state === "recording", { timeout: 20000 });
    await app.waitFor("label:Stop Capture");
    await app.keyboard.press("f2");
    await app.waitUntil(() => status().state === "stopped", { timeout: 20000 });
  } finally {
    if (status().state === "recording") await session.stop();
    await session.setWorkMode(mode);
  }
}, 180000);
test("View > Zoom to Selection shows the region between the active cursor and the next one", async () => {
  const app = await open("../../App.tsx", { platform: "windows", width: 1280, height: 800 });
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  await app.waitUntil(() => app.texts().some((t) => /^[1-9]\d* channels$/.test(t)), { timeout: 150000 });
  const capture = await session.capture();
  if (capture().samples === 0 || capture().state !== "stopped") {
    await app.press("label:Start Capture");
    await app.waitUntil(() => capture().samples > 0 && capture().state === "stopped", { timeout: 30000 });
  }
  const view = await session.viewState();
  await app.waitUntil(() => view().width > 100, { timeout: 10000 });
  await session.clearCursors();
  try {
    // Fewer than two cursors: the item is disabled.
    await session.addCursor(20000);
    await app.waitUntil(() => view().cursors.length === 1, { timeout: 5000 });
    await app.press("text:View");
    await app.waitFor("role:menuitem[Zoom to Selection]");
    expect(app.accessibility("role:menuitem[Zoom to Selection]")?.disabled).toBe(true);
    await app.keyboard.press("escape");
    await session.addCursor(30000);
    await app.waitUntil(() => view().cursors.length === 2, { timeout: 5000 });
    await session.showRegion(0, 8000);
    await app.waitUntil(() => !inView(view(), 20000), { timeout: 5000 });
    await app.press("text:View");
    await app.press("role:menuitem[Zoom to Selection]");
    await app.waitUntil(() => inView(view(), 20000) && inView(view(), 30000), { timeout: 5000 });
    // It shows the region, not the whole capture.
    expect(view().samplesPerPixel * view().width).toBeLessThan(capture().samples);
  } finally {
    await session.clearCursors();
  }
}, 180000);
test("View > Time from Trigger is disabled and unchecked while the capture has no trigger", async () => {
  const app = await open("../../App.tsx", { platform: "windows", width: 1280, height: 800 });
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  await app.waitUntil(() => app.texts().some((t) => /^[1-9]\d* channels$/.test(t)), { timeout: 150000 });
  const capture = await session.capture();
  if (capture().samples === 0 || capture().state !== "stopped") {
    await app.press("label:Start Capture");
    await app.waitUntil(() => capture().samples > 0 && capture().state === "stopped", { timeout: 30000 });
  }
  await app.press("text:View");
  await app.waitFor("role:menuitemcheckbox[Time from Trigger]");
  const item = app.accessibility("role:menuitemcheckbox[Time from Trigger]");
  expect(item?.disabled).toBe(true);
  expect(String(item?.checked ?? false)).toBe("false");
  await app.keyboard.press("escape");
}, 180000);
test("F3 and F4 move the view to the previous and next cursor, and Delete removes the active one", async () => {
  const { app, session, view } = await prepared();
  const a = await session.addCursor(12000);
  const b = await session.addCursor(40000);
  await app.waitUntil(() => view().cursors.length === 2, { timeout: 5000 });
  await session.showRegion(0, 8000);
  await app.waitUntil(() => !inView(view(), 40000), { timeout: 5000 });
  // No cursor is active yet: Delete does nothing.
  await app.keyboard.press("delete");
  await new Promise((r) => setTimeout(r, 300));
  expect(view().cursors.length).toBe(2);
  await app.keyboard.press("f4");
  await app.waitUntil(() => inView(view(), 12000), { timeout: 5000 });
  await app.keyboard.press("f4");
  await app.waitUntil(() => inView(view(), 40000), { timeout: 5000 });
  await app.keyboard.press("f3");
  await app.waitUntil(() => inView(view(), 12000), { timeout: 5000 });
  await app.waitUntil(() => !inView(view(), 40000), { timeout: 5000 });
  // Cursor `a` is the active one now.
  await app.keyboard.press("delete");
  await app.waitUntil(() => view().cursors.length === 1, { timeout: 5000 });
  expect(view().cursors[0].key).toBe(b);
  expect(view().cursors.some((c) => c.key === a)).toBe(false);
  await session.clearCursors();
  await session.zoomFit();
}, 180000);
test("Ctrl+H adds a cursor at the centre of the view and Delete removes it", async () => {
  const { app, session, view } = await prepared();
  await session.showRegion(1000, 1500);
  await app.waitUntil(() => view().offsetSamples > 0, { timeout: 5000 });
  await app.keyboard.press("ctrl+h");
  await app.waitUntil(() => view().cursors.length === 1, { timeout: 5000 });
  const v = view();
  const centre = v.offsetSamples + (v.samplesPerPixel * v.width) / 2;
  expect(Math.abs(v.cursors[0].sample - centre)).toBeLessThan(v.samplesPerPixel * 2);
  await app.keyboard.press("delete");
  await app.waitUntil(() => view().cursors.length === 0, { timeout: 5000 });
  await session.zoomFit();
}, 180000);
test("F7 shows the start; Page Down and Page Up pan by a view width", async () => {
  const { app, session, view } = await prepared();
  await session.showRegion(1000, 1500);
  await app.waitUntil(() => view().offset > 0, { timeout: 5000 });
  await app.keyboard.press("f7");
  await app.waitUntil(() => view().offset === 0, { timeout: 5000 });
  await app.keyboard.press("pagedown");
  await app.waitUntil(() => view().offset > 0, { timeout: 5000 });
  const paged = view().offset;
  expect(Math.abs(paged - view().width)).toBeLessThan(2);
  await app.keyboard.press("pageup");
  await app.waitUntil(() => view().offset < paged, { timeout: 5000 });
  await session.zoomFit();
}, 180000);
test("bare keys show the sidebar panels, and do nothing while an input has the focus", async () => {
  const { app } = await prepared();
  for (const [key, tab] of [
    ["t", "Trigger"],
    ["d", "Decoders"],
    ["m", "Measure"],
    ["r", "Search"],
    ["o", "Device"],
  ]) {
    await app.keyboard.press(key);
    await app.waitUntil(() => app.accessibility(`role:tab[${tab}]`)?.selected === true, { timeout: 5000 });
  }
  // Typing in Settings' filter reaches the field: `o` and `m` do not show panels.
  await app.keyboard.press("mod+,");
  await app.waitFor("label:Settings sections", { timeout: 5000 });
  await app.press("role:tab[Keyboard]");
  await app.waitFor("label:Filter commands");
  await app.type("label:Filter commands", "zoom");
  await app.waitUntil(() => app.count("label:Shortcut for Zoom In") === 1 && app.count("label:Shortcut for Open…") === 0, { timeout: 5000 });
  expect(sidebarSaved(app)).toBe("device");
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.count("label:Settings sections") === 0, { timeout: 5000 });
}, 180000);
test("Settings lists the B5 keys, Mod+F and the others show their panels", async () => {
  const { app } = await prepared();
  await app.keyboard.press("mod+f");
  await app.waitUntil(() => app.accessibility("role:tab[Search]")?.selected === true, { timeout: 5000 });
  await app.keyboard.press("ctrl+g");
  await app.waitUntil(() => app.accessibility("role:tab[Measure]")?.selected === true, { timeout: 5000 });
  await app.keyboard.press("mod+,");
  await app.waitFor("label:Settings sections", { timeout: 5000 });
  await app.press("role:tab[Keyboard]");
  for (const name of ["Start", "Stop", "Previous Cursor", "Next Cursor", "Jump to Start", "Add Cursor", "Delete Cursor", "Page Left"]) {
    await app.type("label:Filter commands", name);
    await app.waitFor(`label:Shortcut for ${name}`, { timeout: 5000 });
    await app.clear("label:Filter commands");
  }
  await app.keyboard.press("escape");
}, 180000);
test("0 picks an oscilloscope channel's V/div dial; Up and Down step it", async () => {
  const { app, session } = await prepared();
  const config = await session.sampleConfig();
  const mode = config().workMode;
  await session.setWorkMode("dso");
  let original: number | undefined;
  try {
    await app.waitFor("Oscilloscope", { timeout: 10000 });
    const configs = await session.channelConfigs();
    await app.waitUntil(() => configs().some((c) => c.index === 0 && c.enabled), { timeout: 10000 });
    const c0 = () => configs().find((c) => c.index === 0)!;
    const steps = [...c0().vdivsMv].sort((x, y) => x - y);
    original = c0().vdivMv;
    const middle = steps[Math.floor(steps.length / 2)];
    await session.setChannelConfig(0, { vdivMv: middle });
    await app.waitUntil(() => c0().vdivMv === middle, { timeout: 5000 });
    await new Promise((r) => setTimeout(r, 500));
    // Up and Down do nothing until a dial is picked.
    await app.keyboard.press("up");
    await new Promise((r) => setTimeout(r, 300));
    expect(c0().vdivMv).toBe(middle);
    await app.keyboard.press("0");
    await app.keyboard.press("up");
    await app.waitUntil(() => c0().vdivMv > middle, { timeout: 5000 });
    await app.keyboard.press("down");
    await app.waitUntil(() => c0().vdivMv === middle, { timeout: 5000 });
    await app.keyboard.press("down");
    await app.waitUntil(() => c0().vdivMv < middle, { timeout: 5000 });
  } finally {
    if (original !== undefined) await session.setChannelConfig(0, { vdivMv: original });
    await session.setWorkMode(mode);
  }
}, 180000);
test("in oscilloscope mode the zoom items say they change the time per division", async () => {
  // Windows draws the application menu in the title bar, so the test can read it. A menu item's name ends with its keys.
  const app = await open("../../App.tsx", { platform: "windows", width: 1280, height: 800 });
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  const config = await session.sampleConfig();
  const mode = config().workMode;
  await app.waitUntil(() => app.accessibility("label:Sample rate")?.disabled === false, { timeout: 10000 });
  try {
    await app.press("text:View");
    await app.waitFor("role:menuitem[Zoom In F8]");
    expect(app.count("role:menuitem[Zoom In: shorter time per division F8]")).toBe(0);
    await app.keyboard.press("escape");
    await session.setWorkMode("dso");
    await app.waitFor("Oscilloscope", { timeout: 10000 });
    await app.press("text:View");
    await app.waitFor("role:menuitem[Zoom In: shorter time per division F8]");
    expect(app.count("role:menuitem[Zoom Out: longer time per division F9]")).toBe(1);
    expect(app.count("role:menuitem[Zoom to Fit: fits 10 divisions at the current time per division F10]")).toBe(1);
    await app.keyboard.press("escape");
    // The toolbar buttons keep their names; their hint says what they do.
    expect(app.accessibility("label:Zoom In")).not.toBeNull();
    await app.hover("id:toolbar:view.zoomIn");
    await app.waitFor("text:Zoom In: shorter time per division", { timeout: 5000 });
  } finally {
    if (config().workMode !== mode) {
      await session.setWorkMode(mode);
      await app.waitUntil(() => config().workMode === mode, { timeout: 10000 });
    }
  }
}, 180000);
test("the shell shows the language saved in the settings, in the window and in the menu", async () => {
  // Windows draws the application menu in the title bar, so the test can read it.
  const app = await open("../../App.tsx", {
    platform: "windows",
    width: 1280,
    height: 800,
    storage: { "pxstudio.language.v1": "zh-CN" },
  });
  await app.waitFor("id:status-bar", { timeout: 150000 });
  await app.waitFor("label:开始采集", { timeout: 150000 });
  expect(app.accessibility("role:tab[波形]")?.selected).toBe(true);
  expect(app.accessibility("role:tablist[侧边栏面板]")).not.toBeNull();
  await app.waitFor("0 个采样点");
  await app.press("text:视图");
  await app.waitFor("role:menuitem[放大 F8]");
  await app.keyboard.press("escape");
  expect(app.count("role:menuitem[Zoom In F8]")).toBe(0);
}, 180000);
test("Mod+T, F5, F6 and Mod+W drive the session tabs from the menu's commands", async () => {
  const app = await shell();
  await app.waitFor("id:session-tabs", { timeout: 150000 });
  const live = await App.sessions();
  await app.waitUntil(() => live().length >= 1, { timeout: 10000 });
  const start = live().length;
  try {
    await app.keyboard.press("mod+t");
    await app.waitUntil(() => live().length === start + 1, { timeout: 10000 });
    const added = live().find((s) => s.active)!.id;
    await app.keyboard.press("f5");
    await app.waitUntil(() => live().find((s) => s.active)?.id !== added, { timeout: 10000 });
    await app.keyboard.press("f6");
    await app.waitUntil(() => live().find((s) => s.active)?.id === added, { timeout: 10000 });
    await app.keyboard.press("mod+w");
    await app.waitUntil(() => live().length === start, { timeout: 10000 });
  } finally {
    const [first, ...rest] = live().map((s) => s.id);
    for (const id of rest.slice(start - 1)) await App.closeSession(id).catch(() => undefined);
    if (first !== undefined && !live()[0]?.active) await App.activateSession(first).catch(() => undefined);
  }
}, 180000);
test("the File menu lists the session configuration items and the sessions", async () => {
  // Windows draws the application menu in the title bar, so the test can open it.
  const app = await open("../../App.tsx", { platform: "windows", width: 1280, height: 800 });
  await app.waitFor("id:status-bar", { timeout: 150000 });
  await app.press("text:File");
  await app.waitFor("text:New Session");
  expect(app.texts()).toContain("Close Session");
  expect(app.texts()).toContain("Session Configuration");
  await app.keyboard.press("escape");
}, 180000);
