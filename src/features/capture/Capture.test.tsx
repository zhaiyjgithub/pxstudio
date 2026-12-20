// The capture toolbar's sampling controls and the Device panel, on the
// demo device. The core is one per process: tests run in order and put back
// what they change.
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";
import { formatDepth } from "./options";
const shell = () => open("../../../App.tsx", { platform: "macos", width: 1280, height: 800 });
// The test's own copy of a core signal follows the core's events; a sample
// depth change made by the app has none, so read the settings back through
// a call that settles them.
const settled = async (session: Awaited<ReturnType<typeof App.session>>) => {
  const config = await session.sampleConfig();
  await session.setCollectMode(config().collectMode);
  return config();
};
const ready = async (app: Awaited<ReturnType<typeof shell>>) => {
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  await app.waitUntil(() => app.accessibility("label:Sample rate")?.disabled === false, { timeout: 10000 });
  return { session, config: await session.sampleConfig(), traces: await session.traces() };
};
test("the sampling controls show the device's settings", async () => {
  const app = await shell();
  const { config } = await ready(app);
  await app.waitFor("25 MHz");
  expect(app.count("id:capture:depth")).toBe(1);
  expect(app.count("id:capture:collect")).toBe(1);
  expect(config().workMode).toBe("logic");
}, 180000);
test("choosing a sample depth sets it in the core", async () => {
  const app = await shell();
  const { config } = await ready(app);
  const before = config().sampleLimit;
  const target = config().sampleDepths.find((d) => d !== before)!;
  await app.press("id:capture:depth");
  await app.press(`role:option[${formatDepth(target)}]`);
  const session = await App.session();
  expect((await settled(session)).sampleLimit).toBe(target);
  await session.setSampleLimit(before);
  await app.waitUntil(() => config().sampleLimit === before, { timeout: 5000 });
}, 180000);
test("the depth Select lists the device's depths", async () => {
  const app = await shell();
  const { config } = await ready(app);
  expect(config().sampleDepths.length).toBeGreaterThan(1);
  expect(config().sampleDepths).toContain(config().sampleLimit);
  await app.press("id:capture:depth");
  expect(app.count("role:option")).toBe(config().sampleDepths.length);
  // Choosing the current depth closes the list and changes nothing.
  await app.press(`role:option[${formatDepth(config().sampleLimit)}]`);
}, 180000);
test("choosing how captures repeat sets the collect mode", async () => {
  const app = await shell();
  const { config } = await ready(app);
  await app.press("id:capture:collect");
  await app.press("role:option[Repeat]");
  await app.waitUntil(() => config().collectMode === "repeat", { timeout: 5000 });
  // The demo's interval is fixed at 0.1 s (PXTOOL): no interval control.
  expect(config().repeatFixed).toBe(true);
  expect(Math.abs(config().repeatInterval - 0.1) < 1e-6).toBe(true);
  expect(app.count("id:capture:interval")).toBe(0);
  await app.press("id:capture:collect");
  await app.press("role:option[Single]");
  await app.waitUntil(() => config().collectMode === "single", { timeout: 5000 });
}, 180000);
test("the work mode switches and the controls lock while capturing", async () => {
  const app = await shell();
  const { session, config } = await ready(app);
  await app.press("id:capture:mode");
  await app.press("role:option[Oscilloscope]");
  await app.waitUntil(() => config().workMode === "dso", { timeout: 10000 });
  // The oscilloscope demo captures until it is stopped.
  await app.press("label:Start Capture");
  await app.waitFor("label:Stop Capture", { timeout: 10000 });
  // The time per division changes while the scope runs; the rest locks.
  expect(app.accessibility("label:Time per division")?.disabled).toBe(false);
  expect(app.accessibility("label:Capture mode")?.disabled).toBe(true);
  await app.press("label:Stop Capture");
  await app.waitUntil(() => app.accessibility("label:Start Capture")?.disabled === false, { timeout: 20000 });
  await session.setWorkMode("logic");
  await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
}, 180000);
test("the Device panel lists the channels and switches them", async () => {
  const app = await shell();
  const { traces } = await ready(app);
  await app.waitFor("id:channel:0");
  expect(app.count("label:Capture channel 3")).toBe(1);
  await app.press("label:Capture channel 3");
  await app.waitUntil(() => traces()[3].enabled === false, { timeout: 5000 });
  await app.waitFor("15 of 16");
  await app.press("None");
  await app.waitUntil(() => traces().every((t) => !t.enabled), { timeout: 5000 });
  await app.press("All");
  await app.waitUntil(() => traces().every((t) => t.enabled), { timeout: 5000 });
  await app.waitFor("16 of 16");
}, 180000);
test("a channel is renamed in the Device panel", async () => {
  const app = await shell();
  const { traces } = await ready(app);
  const name = traces()[2].name;
  await app.clear("label:Name of channel 2");
  await app.type("label:Name of channel 2", "CLK");
  await app.waitUntil(() => traces()[2].name === "CLK", { timeout: 5000 });
  const session = await App.session();
  await session.setTrace(2, { name });
}, 180000);
test("the demo pattern is chosen in the Device panel", async () => {
  const app = await shell();
  const { config } = await ready(app);
  const before = config().pattern;
  const other = config().patterns.find((p) => p !== before)!;
  await app.press("id:device:pattern");
  await app.press(`role:option[${other}]`);
  await app.waitUntil(() => config().pattern === other, { timeout: 5000 });
  const session = await App.session();
  await session.setDemoPattern(before!);
}, 180000);
test("starting with no channel enabled says so in a toast", async () => {
  const app = await shell();
  const { session, traces } = await ready(app);
  await app.press("None");
  await app.waitUntil(() => traces().every((t) => !t.enabled), { timeout: 5000 });
  await app.press("label:Start Capture");
  // A toast says what to do; no capture starts.
  await app.waitFor("No channels are on", { timeout: 5000 });
  expect(app.texts()).toContain("No data");
  await app.press("All");
  await app.waitUntil(() => traces().every((t) => t.enabled), { timeout: 5000 });
  void session;
}, 180000);
test("the Device panel lists the driver's options by kind", async () => {
  const app = await shell();
  const { session } = await ready(app);
  const options = await session.deviceOptions();
  await app.waitFor("id:device:options");
  expect(options().map((o) => o.kind).sort()).toEqual(["bool", "choice", "number"]);
  expect(app.count("id:device-option:max_height")).toBe(1);
  expect(app.count("id:device-option:vth")).toBe(1);
  expect(app.count("id:device-option:clock_edge")).toBe(1);
  expect(app.count("label:Threshold Level")).toBe(1);
  // The pattern Select stays; it is not one of the options.
  expect(app.count("id:device:pattern")).toBe(1);
}, 180000);
test("a choice option is changed in the Device panel", async () => {
  const app = await shell();
  const { session } = await ready(app);
  const options = await session.deviceOptions();
  const before = options().find((o) => o.id === "max_height")!;
  const other = before.choices.find((c) => c.id !== before.choiceValue)!;
  await app.press("id:device-option:max_height");
  await app.press(`role:option[${other.label}]`);
  await app.waitUntil(() => options().find((o) => o.id === "max_height")?.choiceValue === other.id, { timeout: 5000 });
  await session.setDeviceOption("max_height", { choiceValue: before.choiceValue! });
  await app.waitUntil(() => options().find((o) => o.id === "max_height")?.choiceValue === before.choiceValue, { timeout: 5000 });
}, 180000);
test("a number option is typed in the Device panel", async () => {
  const app = await shell();
  const { session } = await ready(app);
  const options = await session.deviceOptions();
  const value = () => options().find((o) => o.id === "vth")?.numberValue;
  const before = value()!;
  await app.clear("label:Threshold Level");
  await app.type("label:Threshold Level", "3.3");
  await app.waitUntil(() => value() === 3.3, { timeout: 5000 });
  await session.setDeviceOption("vth", { numberValue: before });
  await app.waitUntil(() => value() === before, { timeout: 5000 });
}, 180000);
test("a bool option is switched in the Device panel", async () => {
  const app = await shell();
  const { session } = await ready(app);
  const options = await session.deviceOptions();
  const value = () => options().find((o) => o.id === "clock_edge")?.boolValue;
  const before = value()!;
  await app.press("label:Using Clock Negedge");
  await app.waitUntil(() => value() === !before, { timeout: 5000 });
  await app.press("label:Using Clock Negedge");
  await app.waitUntil(() => value() === before, { timeout: 5000 });
}, 180000);
test("the option controls lock while capturing", async () => {
  const app = await shell();
  const { session, config } = await ready(app);
  await session.setWorkMode("dso");
  await app.waitUntil(() => config().workMode === "dso", { timeout: 10000 });
  await app.press("label:Start Capture");
  await app.waitFor("label:Stop Capture", { timeout: 10000 });
  expect(app.accessibility("label:Using Clock Negedge")?.disabled).toBe(true);
  expect(app.accessibility("label:Threshold Level")?.disabled).toBe(true);
  await app.press("label:Stop Capture");
  await app.waitUntil(() => app.accessibility("label:Start Capture")?.disabled === false, { timeout: 20000 });
  await session.setWorkMode("logic");
  await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
}, 180000);
