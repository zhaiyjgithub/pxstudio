// "Save captured data?" before a quit and a device switch, with the real core
// on the demo device (which the fixture lets count as hardware).
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";

const fixture = () => open("./testing/GuardFixture.tsx", { platform: "macos", width: 1000, height: 700 });
type Fixture = Awaited<ReturnType<typeof fixture>>;

const ready = async (app: Fixture) => {
  await app.waitFor("Unsaved: no", { timeout: 150000 });
  // The device comes with the core's first start: up to a minute for a freshly built runner.
  await app.waitUntil(() => app.accessibility("label:Instant Capture")?.disabled === false, { timeout: 150000 });
};
/** An instant capture, so there is data nothing has saved. */
const capture = async (app: Fixture) => {
  const status = await (await App.session()).capture();
  await app.press("label:Instant Capture");
  await app.waitFor("Unsaved: yes", { timeout: 10000 });
  await app.waitUntil(() => status().haveData && status().state === "stopped", { timeout: 30000 });
};
const gone = (app: Fixture) => app.waitUntil(() => app.count("label:Cancel") === 0, { timeout: 5000 });

test("a quit with nothing unsaved quits at once", async () => {
  const app = await fixture();
  await ready(app);
  await app.quitRequest();
  expect(app.quit()).toBe(true);
  expect(app.count("label:Cancel")).toBe(0);
}, 180000);

test("a quit with unsaved data asks; Cancel keeps the app", async () => {
  const app = await fixture();
  await ready(app);
  await capture(app);
  await app.quitRequest();
  await app.waitFor("Save captured data?");
  await app.waitFor("The last capture has not been saved. Quitting discards it.");
  expect(app.quit()).toBe(false);
  await app.press("label:Cancel");
  await gone(app);
  expect(app.quit()).toBe(false);
}, 180000);

test("Don't Save quits", async () => {
  const app = await fixture();
  await ready(app);
  await capture(app);
  await app.quitRequest();
  await app.waitFor("Save captured data?");
  await app.press("label:Don't Save");
  await app.waitUntil(() => app.quit(), { timeout: 5000 });
}, 180000);

test("Save… opens the Save dialog and the app stays until the file is written", async () => {
  const app = await fixture();
  await ready(app);
  await capture(app);
  await app.quitRequest();
  await app.press("role:button[Save…]");
  await app.waitFor("label:Cancel");
  expect(app.quit()).toBe(false);
  // Closing the Save dialog calls the quit off.
  await app.keyboard.press("escape");
  await gone(app);
  expect(app.quit()).toBe(false);
  expect(app.texts()).toContain("Unsaved: yes");
}, 180000);

test("a device switch with unsaved data asks; Cancel keeps the device, Don't Save switches", async () => {
  const app = await fixture();
  await ready(app);
  const first = app.texts().find((t) => t.startsWith("Device: "));
  await capture(app);
  await app.press("label:Switch device");
  await app.waitFor("Save captured data?");
  await app.waitFor("The last capture has not been saved. Switching the device discards it.");
  await app.press("label:Cancel");
  await gone(app);
  expect(app.texts()).toContain(first);
  await app.press("label:Switch device");
  await app.press("label:Don't Save");
  await app.waitUntil(() => !app.texts().includes(first!), { timeout: 20000 });
  // Put the demo device back for the next tests.
  const demo = (await App.devices())().find((d) => `Device: ${d.name}` === first);
  if (demo) await App.openDevice(demo.id);
}, 180000);

test("a device switch with nothing unsaved switches at once", async () => {
  const app = await fixture();
  await ready(app);
  const first = app.texts().find((t) => t.startsWith("Device: "));
  try {
    await app.press("label:Switch device");
    await app.waitUntil(() => !app.texts().includes(first!), { timeout: 20000 });
    expect(app.count("label:Cancel")).toBe(0);
  } finally {
    const demo = (await App.devices())().find((d) => `Device: ${d.name}` === first);
    if (demo) await App.openDevice(demo.id);
  }
}, 180000);
