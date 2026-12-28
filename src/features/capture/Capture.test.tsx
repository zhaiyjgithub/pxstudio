// The capture toolbar's sampling controls and the Device panel, on the
// demo device. The core is one per process: tests run in order and put back
// what they change.
import { expect, open, test } from "nsh/test";
import { App, type SampleConfig } from "pxstudio-core";
import { zhCN } from "../../i18n/zh-CN";
import { formatTime } from "../measure/format";
import { depthItems, formatDepth } from "./options";
const shell = () => open("../../../App.tsx", { platform: "macos", width: 1280, height: 800 });
// The test's own copy of a core signal follows the core's events; a sample
// depth change made by the app has none, so read the settings back through
// a call that settles them.
const settled = async (session: Awaited<ReturnType<typeof App.session>>) => {
  const config = await session.sampleConfig();
  await session.setCollectMode(config().collectMode);
  return config();
};
// A Select's chevron lies within the Select's box.
const chevronInside = (app: Awaited<ReturnType<typeof shell>>, id: string) => {
  const box = app.layout(`id:${id}`);
  const chevron = app.layout(`id:${id}:chevron`);
  expect(box).not.toBeNull();
  expect(chevron).not.toBeNull();
  expect(chevron!.x).toBeGreaterThanOrEqual(box!.x);
  expect(chevron!.x + chevron!.width).toBeLessThanOrEqual(box!.x + box!.width);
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
test("depths read in steps of 1024 with K, M and G; the rows add the duration (samples / sample rate)", () => {
  expect(formatDepth(131072)).toBe("128K");
  expect(formatDepth(1048576)).toBe("1M");
  expect(formatDepth(16777216)).toBe("16M");
  expect(formatDepth(4 * 1024 ** 3)).toBe("4G");
  expect(formatDepth(100000)).toBe("97.7K");
  expect(formatDepth(1536)).toBe("1.5K");
  expect(formatDepth(1000)).toBe("1,000");
  const config = { sampleRate: 25e6, sampleLimit: 131072, sampleDepths: [1048576, 131072, 16777216] } as SampleConfig;
  expect(depthItems(config).map((i) => [i.title, i.detail])).toEqual([
    ["128K", "5.243 ms"],
    ["1M", "41.94 ms"],
    ["16M", "671.1 ms"],
  ]);
  expect(depthItems({ ...config, sampleRate: 0 })[0].detail).toBeUndefined();
});
test("at the demo's 25 MHz the Buffer Select lists each depth with its duration and shows the depth closed", async () => {
  const app = await shell();
  const { config } = await ready(app);
  await app.waitUntil(() => config().sampleRate === 25e6, { timeout: 5000 });
  const limit = config().sampleLimit;
  // Closed: the depth only (the compact form), the chevron inside the box.
  await app.waitFor(formatDepth(limit));
  chevronInside(app, "capture:depth");
  await app.press("id:capture:depth");
  for (const n of config().sampleDepths) {
    expect(app.count(`role:option[${formatDepth(n)}]`)).toBe(1);
    expect(app.texts()).toContain(`· ${formatTime(n / 25e6)}`);
  }
  expect(app.texts().some((t) => /^\d+(\.\d+)?[KMG]$/.test(t))).toBe(true);
  // Choosing the current depth closes the list and changes nothing.
  await app.press(`role:option[${formatDepth(limit)}]`);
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
test("on the demo the collect mode sets the pattern and its decoders, as PXTOOL", async () => {
  const app = await shell();
  const { session, config } = await ready(app);
  const decoders = await session.decoders();
  const names = () => decoders().map((d) => d.name).join(",");
  const protocol = "1:I²C,1:UART,1:SPI,CAN-FD";
  const now = (mode: string, pattern: string, loaded: string) =>
    config().collectMode === mode && config().pattern === pattern && names() === loaded;
  // The protocol pattern collects once (Single) with its decoders.
  await session.setDemoPattern("protocol");
  await app.waitUntil(() => now("single", "protocol", protocol), { timeout: 10000 });
  // Repeat and Loop show the random pattern, which has no decoders.
  await app.press("id:capture:collect");
  await app.press("role:option[Repeat]");
  await app.waitUntil(() => now("repeat", "random", ""), { timeout: 10000 });
  await app.waitUntil(() => app.texts().includes("random"), { timeout: 5000 });
  await app.press("id:capture:collect");
  await app.press("role:option[Loop]");
  await app.waitUntil(() => now("loop", "random", ""), { timeout: 10000 });
  // Single brings the protocol pattern and its decoders back.
  await app.press("id:capture:collect");
  await app.press("role:option[Single]");
  await app.waitUntil(() => now("single", "protocol", protocol), { timeout: 10000 });
  // A protocol pattern chosen in the Device panel afterwards collects once; random keeps the mode.
  await app.press("id:capture:collect");
  await app.press("role:option[Repeat]");
  await app.waitUntil(() => now("repeat", "random", ""), { timeout: 10000 });
  await app.press("id:device:pattern");
  await app.press("role:option[protocol]");
  await app.waitUntil(() => now("single", "protocol", protocol), { timeout: 10000 });
  await app.press("id:device:pattern");
  await app.press("role:option[random]");
  await app.waitUntil(() => now("single", "random", ""), { timeout: 10000 });
  await session.setDemoPattern("protocol");
  await app.waitUntil(() => now("single", "protocol", protocol), { timeout: 10000 });
}, 180000);
test("the work mode switches and the controls lock while capturing", async () => {
  const app = await shell();
  const { session, config } = await ready(app);
  await app.press("id:capture:mode");
  await app.press("role:option[Oscilloscope]");
  await app.waitUntil(() => config().workMode === "dso", { timeout: 10000 });
  await app.waitFor("id:capture:timebase");
  chevronInside(app, "capture:timebase");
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
test("a channel is renamed in the Device panel; an empty name goes back to the automatic one", async () => {
  const app = await shell();
  const { traces } = await ready(app);
  // The demo's I²C decoder reads channel 0: the field is empty and its placeholder is the decoder's name.
  await app.waitUntil(() => traces()[0].name === "I²C SDA", { timeout: 5000 });
  expect(traces()[0].baseName).toBe("SDA");
  expect(app.value("label:Name of channel 0")).toBe("");
  expect(app.count("text:I²C SDA")).toBeGreaterThan(0);
  // A typed name wins and stays in the field.
  await app.type("label:Name of channel 0", "CLK");
  await app.submit("label:Name of channel 0");
  await app.waitUntil(() => traces()[0].name === "CLK" && traces()[0].custom, { timeout: 5000 });
  expect(app.value("label:Name of channel 0")).toBe("CLK");
  // Cleared, the automatic name comes back.
  await app.clear("label:Name of channel 0");
  await app.submit("label:Name of channel 0");
  await app.waitUntil(() => traces()[0].name === "I²C SDA" && !traces()[0].custom, { timeout: 5000 });
  expect(app.value("label:Name of channel 0")).toBe("");
  // A channel no decoder reads goes back to the driver's name.
  await app.type("label:Name of channel 2", "CLK");
  await app.submit("label:Name of channel 2");
  await app.waitUntil(() => traces()[2].name === "CLK", { timeout: 5000 });
  await app.clear("label:Name of channel 2");
  await app.submit("label:Name of channel 2");
  await app.waitUntil(() => traces()[2].name === "2" && !traces()[2].custom, { timeout: 5000 });
}, 180000);
test("the channel list follows a device switch and a device option change", async () => {
  const app = await shell();
  await ready(app);
  await app.waitFor("16 of 16");
  await app.type("label:Name of channel 3", "data");
  await app.submit("label:Name of channel 3");
  await app.waitUntil(() => app.value("label:Name of channel 3") === "data", { timeout: 5000 });
  const devices = await App.devices();
  const upstream = devices().find((d) => d.name === "Upstream Compat Demo")!;
  const demo = devices().find((d) => d.name === "Demo Device")!;
  let session = await App.openDevice(upstream.id);
  await app.waitFor("8 of 8", { timeout: 10000 });
  expect(app.count("label:Name of channel 8")).toBe(0);
  expect(app.value("label:Name of channel 3")).toBe("");
  expect(app.count("text:D3")).toBeGreaterThan(0);
  session = await App.openDevice(demo.id);
  await app.waitFor("16 of 16", { timeout: 10000 });
  // The typed name stayed with the other device.
  expect(app.value("label:Name of channel 3")).toBe("");
  const traces = await session.traces();
  expect(traces()[3]).toMatchObject({ name: "3", custom: false });
  // An option change keeps the list.
  const options = await session.deviceOptions();
  const height = options().find((o) => o.id === "max_height")!;
  const other = height.choices.find((c) => c.id !== height.choiceValue)!.id;
  await session.setDeviceOption("max_height", { choiceValue: other });
  await app.waitFor("16 of 16");
  await session.setDeviceOption("max_height", { choiceValue: height.choiceValue! });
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
test("the Device panel lists the driver's options: the demo's Max Height", async () => {
  const app = await shell();
  const { session } = await ready(app);
  const options = await session.deviceOptions();
  await app.waitFor("id:device:options");
  // PXTOOL's demo driver lists the pattern and Max Height; number and bool options are tested in Options.test.tsx.
  expect(options().map((o) => o.id)).toEqual(["max_height"]);
  expect(app.count("id:device-option:max_height")).toBe(1);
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
test("the option controls lock while capturing", async () => {
  const app = await shell();
  const { session, config } = await ready(app);
  await session.setWorkMode("dso");
  await app.waitUntil(() => config().workMode === "dso", { timeout: 10000 });
  await app.press("label:Start Capture");
  await app.waitFor("label:Stop Capture", { timeout: 10000 });
  expect(app.accessibility("id:device-option:max_height")?.disabled).toBe(true);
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
  // Every Select keeps its chevron inside its box; the Device Select grows to the device name (up to max-w-56).
  for (const id of ["capture:device", "capture:mode", "capture:rate", "capture:depth", "capture:collect"]) chevronInside(app, id);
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
