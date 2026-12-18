// `nsh test` runs this file in a headless runner linked with
// `ext/pxstudio-core`: the real core, on its demo device, no hardware. The
// core is one per process, so the tests run in order on one session.
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";

test("the dev screen shows the devices and runs a capture", async () => {
  const app = await open("./App.tsx");
  // The first start of a freshly built runner can take a minute on macOS
  // (the system scans the new binary before it runs).
  await app.waitFor("Demo Device (open)", { timeout: 150000 });
  await app.waitFor("Samples: 0");
  await app.waitUntil(() => app.texts().some((t) => /^Channels: [1-9]/.test(t)), { timeout: 10000 });
  await app.press("Capture");
  await app.waitUntil(() => app.texts().some((t) => /^Samples: [1-9]/.test(t)), {
    timeout: 20000,
  });
  await app.waitFor("Capture: stopped", { timeout: 20000 });
}, 180000);

test("the core lists the demo device and captures from it", async () => {
  await App.session(); // resolves once the core has started and the signals are written
  const devices = await App.devices();
  const demo = devices().find((d) => d.name === "Demo Device");
  expect(demo).toBeDefined();

  const session = await App.openDevice(demo!.id);
  const capture = await session.capture();
  const traces = await session.traces();
  expect(traces().length).toBeGreaterThan(0);

  await session.setDemoPattern("protocol");
  await session.start();
  const done = await session.waitForCapture(20000);
  expect(done.haveData).toBe(true);
  expect(done.samples).toBe(131072);
  // The pump has written the signal by the time the call resolves.
  expect(capture().samples).toBe(131072);
  expect(capture().haveData).toBe(true);

  // Channel changes reach the traces signal.
  const name = traces()[0].name;
  await session.setTrace(0, { name: "probe" });
  expect(traces()[0].name).toBe("probe");
  await session.setTrace(0, { name });
}, 60000);

test("the dev screen opens the Gallery in a window of its own", async () => {
  const app = await open("./App.tsx", { platform: "macos" });
  await app.waitFor("Demo Device (open)", { timeout: 150000 });
  await app.press("Gallery");
  await app.waitUntil(() => app.windowIds().includes("gallery"));
}, 180000);

test("the waveform zooms, pans, moves a cursor and opens its menu", async () => {
  // A desktop, where a mouse wheel and a secondary button exist.
  const app = await open("./App.tsx", { platform: "macos", width: 1200, height: 800 });
  await app.waitFor("Demo Device (open)", { timeout: 150000 });
  await app.waitFor("id:waveform");
  const session = await App.session();
  const view = await session.viewState();
  await session.setDemoPattern("protocol");
  await session.start();
  await session.waitForCapture(20000);

  // The waveform reported its width; Fit shows the whole capture.
  await app.press("Fit");
  await app.waitUntil(() => view().width > 100, { timeout: 5000 });
  const fit = view().samplesPerPixel;
  expect(fit).toBeGreaterThan(0);

  // Wheel up zooms in around the pointer.
  await app.wheel("id:waveform", { y: -300 });
  await app.waitUntil(() => view().samplesPerPixel < fit * 0.5, { timeout: 5000 });
  const zoomed = view();

  // A drag to the left pans toward later samples, at the same zoom.
  await app.drag("id:waveform", { x: -120 });
  await app.waitUntil(() => view().offsetSamples > zoomed.offsetSamples, { timeout: 5000 });
  expect(view().samplesPerPixel).toBe(zoomed.samplesPerPixel);

  // The context menu adds a cursor where the pointer is.
  await app.rightClick("id:waveform");
  const menu = app.menu() ?? [];
  expect(menu.some((m) => m.label === "Add Cursor Here")).toBe(true);
  await app.chooseMenuItem("Add Cursor Here");
  await app.waitUntil(() => view().cursors.length === 1, { timeout: 5000 });
  const cursor = view().cursors[0];
  const at = (cursor.sample - view().offsetSamples) / view().samplesPerPixel;
  expect(Math.abs(at - view().width / 2)).toBeLessThan(2);

  // Dragging from the middle now moves the cursor, not the view.
  const before = view().offsetSamples;
  await app.drag("id:waveform", { x: 40 });
  await app.waitUntil(() => view().cursors[0].sample > cursor.sample, { timeout: 5000 });
  expect(view().offsetSamples).toBe(before);

  // Zoom Out and Fit animate back.
  await app.press("Zoom Out");
  await app.waitUntil(() => view().samplesPerPixel > zoomed.samplesPerPixel, { timeout: 5000 });
  await app.press("Fit");
  await app.waitUntil(() => view().samplesPerPixel === fit, { timeout: 5000 });
}, 180000);
