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
  expect(app.texts().some((t) => /^Channels: [1-9]/.test(t))).toBe(true);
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
