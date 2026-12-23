// The capture toolbar's sampling controls and the Device panel, on the
// demo device. The core is one per process: tests run in order and put back
// what they change.
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";
import { zhCN } from "../../i18n/zh-CN";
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
  expect(app.accessibility("label:Sample depth")?.disabled).toBe(true);
  // How captures repeat is a logic mode choice (PXTOOL hides MODE in DSO).
  expect(app.count("label:Capture mode")).toBe(0);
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
test("each sampling Select has its caption on its left, PXTOOL's DEVICE, SAMPLE RATE, BUFFER and MODE", async () => {
  const app = await shell();
  await ready(app);
  for (const [caption, control] of [
    ["device", "id:capture:device"],
    ["workMode", "label:Work mode"],
    ["sampleRate", "label:Sample rate"],
    ["buffer", "label:Sample depth"],
    ["mode", "label:Capture mode"],
  ]) {
    const c = app.layout(`id:capture:caption:${caption}`);
    const s = app.layout(control);
    expect(c).not.toBeNull();
    expect(c!.x + c!.width).toBeLessThanOrEqual(s!.x);
    // On the same line: the caption's middle is inside the Select's height.
    expect(Math.abs(c!.y + c!.height / 2 - (s!.y + s!.height / 2))).toBeLessThan(4);
  }
  // The eye is the toolbar's first control.
  const eye = app.layout("id:capture:triggers-visible")!;
  expect(eye.x).toBeLessThan(app.layout("id:capture:caption:device")!.x);
  // Upper case in English, as PXTOOL's toolbar labels.
  for (const text of ["DEVICE", "SAMPLE RATE", "BUFFER", "MODE"]) expect(app.texts()).toContain(text);
  // PXTOOL's Chinese captions.
  expect([zhCN["capture.caption.device"], zhCN["capture.caption.sampleRate"], zhCN["capture.caption.buffer"], zhCN["capture.caption.mode"]]).toEqual([
    "设备",
    "采样率",
    "缓存",
    "模式",
  ]);
  // The device Select names the open device; File and View still fit beside the run buttons.
  await app.waitFor("Demo Device");
  expect(app.count("label:Open…")).toBe(1);
  expect(app.count("label:Zoom In")).toBe(1);
}, 180000);
test("Instant starts an instant capture; it reads Single in DSO and stops its own capture", async () => {
  const app = await shell();
  const { session, config } = await ready(app);
  const status = await session.capture();
  await app.waitUntil(() => app.accessibility("label:Instant Capture")?.disabled === false, { timeout: 10000 });
  expect(app.texts()).toContain("Instant");
  // A logic capture of the demo ends before its status can be seen running: a new depth shows it ran
  // (on a generated pattern; the protocol pattern has a fixed length).
  const depth = config().sampleLimit;
  const pattern = config().pattern;
  const generated = config().patterns.find((p) => p !== "protocol")!;
  await session.setDemoPattern(generated);
  const other = config().sampleDepths.find((d) => d !== depth)!;
  await session.setSampleLimit(other);
  await app.waitUntil(() => app.accessibility("label:Instant Capture")?.disabled === false, { timeout: 10000 });
  await app.press("label:Instant Capture");
  await app.waitUntil(() => status().samples === other && status().state === "stopped", { timeout: 30000 });
  await session.setSampleLimit(depth);
  if (pattern) await session.setDemoPattern(pattern);
  try {
    await session.setWorkMode("dso");
    await app.waitUntil(() => config().workMode === "dso", { timeout: 10000 });
    await app.waitFor("label:Single Capture", { timeout: 10000 });
    expect(app.texts()).toContain("Single");
    // A single capture of the scope: data comes, the scope does not keep running.
    // (The demo's ends too fast to see it running; ButtonsFixture covers the running looks.)
    expect(status().haveData).toBe(false);
    await app.press("label:Single Capture");
    await app.waitUntil(() => status().haveData && status().state === "stopped", { timeout: 30000 });
    await app.waitFor("label:Single Capture", { timeout: 20000 });
    expect(app.accessibility("id:capture:start")?.disabled).toBe(false);
    // PXTOOL has no Instant in analog mode.
    if (config().workModes.includes("analog")) {
      await session.setWorkMode("analog");
      await app.waitUntil(() => config().workMode === "analog", { timeout: 10000 });
      await app.waitUntil(() => app.count("id:capture:instant") === 0, { timeout: 5000 });
    }
  } finally {
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
  }
  await app.waitFor("label:Instant Capture", { timeout: 5000 });
}, 240000);
test("the run buttons show the capture state: primary Start, destructive Stop, secondary Instant", async () => {
  const app = await shell();
  const { session, config } = await ready(app);
  const status = await session.capture();
  const bg = (id: string) => app.viewStyle(`id:capture:${id}`)?.backgroundColor;
  await app.waitUntil(() => app.accessibility("label:Start Capture")?.disabled === false, { timeout: 10000 });
  const idle = bg("start");
  expect(idle).toBeDefined();
  expect(bg("instant")).toBeDefined();
  expect(bg("instant")).not.toBe(idle);
  expect(app.accessibility("id:capture:start")?.busy).toBe(false);
  try {
    // The oscilloscope demo captures until it is stopped.
    await session.setWorkMode("dso");
    await app.waitUntil(() => config().workMode === "dso", { timeout: 10000 });
    await app.press("label:Start Capture");
    await app.waitUntil(() => status().state === "recording", { timeout: 20000 });
    await app.waitFor("label:Stop Capture");
    expect(app.texts()).toContain("Stop");
    expect(bg("start")).not.toBe(idle);
    expect(app.accessibility("id:capture:start")?.busy).toBe(false);
    // A normal capture runs: Instant waits.
    expect(app.accessibility("id:capture:instant")?.disabled).toBe(true);
    await app.press("label:Stop Capture");
    await app.waitUntil(() => app.accessibility("label:Start Capture")?.disabled === false, { timeout: 20000 });
    expect(bg("start")).toBe(idle);
    expect(app.accessibility("id:capture:start")?.busy).toBe(false);
  } finally {
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
  }
}, 180000);
