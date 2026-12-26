// The Function panel over the demo oscilloscope: Math, FFT and Lissajous
// through the UI and their effect on the waveform's views. The core is one
// per process: tests run in order, switch to oscilloscope mode and restore
// logic mode and the functions in a `finally`. Nothing here starts a capture.
import { expect, open, test } from "nsh/test";
import { App, type TraceInfo } from "pxstudio-core";
import { defaultLaneSizes, layoutLanes } from "../../waveform/lanes";
import { channelName, formatCount, formatDbv, formatMathVdiv, opTitles, unitTitle, windowTitles, yModeTitles } from "./format";

const shell = () => open("../../../App.tsx", { platform: "macos", width: 1280, height: 1000 });
type Shell = Awaited<ReturnType<typeof shell>>;
const ready = async (app: Shell) => {
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  await app.waitUntil(() => app.accessibility("label:Sample rate")?.disabled === false, { timeout: 10000 });
  const config = await session.sampleConfig();
  if (config().workMode !== "logic") {
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
  }
  return { session, config, functions: await session.functions() };
};
const toDso = async (app: Shell, session: Awaited<ReturnType<typeof App.session>>, config: () => { workMode: string }) => {
  await session.setWorkMode("dso");
  await app.waitUntil(() => config().workMode === "dso", { timeout: 10000 });
  await app.waitFor("id:capture:timebase", { timeout: 10000 });
};
const openFunction = async (app: Shell) => {
  await app.press("role:tab[Function]");
  await app.waitUntil(() => app.accessibility("role:tab[Function]")?.selected === true);
};
const off = async (session: Awaited<ReturnType<typeof App.session>>) => {
  const f = await session.functions();
  const fn = f();
  if (fn.xy.enabled) await session.setXy({ enabled: false }).catch(() => {});
  if (fn.fft.enabled) await session.setFft({ enabled: false }).catch(() => {});
  if (fn.math.enabled) await session.setMath({ enabled: false }).catch(() => {});
};
const trace = (index: number, extra: Partial<TraceInfo> = {}): TraceInfo => ({
  index,
  name: `CH${index}`,
  baseName: `CH${index}`,
  custom: false,
  kind: "dso",
  enabled: true,
  color: "#ff0000ff",
  ...extra,
});

test("names and numbers of the controls are formatted", () => {
  expect(opTitles.sub).toBe("Subtract");
  expect(windowTitles.flatTop).toBe("Flat top");
  expect(yModeTitles.dbv).toBe("dBV RMS");
  expect(formatMathVdiv(500, "V")).toBe("500 mV");
  expect(formatMathVdiv(2000, "V")).toBe("2 V");
  expect(formatMathVdiv(500, "V*V")).toBe("500 mV²");
  expect(unitTitle("V/V")).toBe("V/V");
  expect(formatDbv(120)).toBe("120 dB");
  expect(channelName([trace(2, { name: "Probe" })], 2)).toBe("Probe");
  expect(channelName([], 5)).toBe("Channel 5");
});

test("layoutLanes adds a math lane after the traces only with math on and XY off", () => {
  const traces = [trace(0), trace(1)];
  const math = { enabled: true } as never;
  const xy = (enabled: boolean) => ({ enabled }) as never;
  const lanes = layoutLanes(traces, [], defaultLaneSizes, {}, { math, xy: xy(false) });
  expect(lanes.map((l) => [l.kind, l.y, l.height])).toEqual([
    ["dso", 24, 96],
    ["dso", 120, 96],
    ["math", 216, 96],
  ]);
  expect(lanes[2].label).toBe("Math");
  expect(layoutLanes(traces, [], defaultLaneSizes, {}, { math, xy: xy(true) }).length).toBe(2);
  expect(layoutLanes(traces, [], defaultLaneSizes, {}, { math: { enabled: false } as never, xy: xy(false) }).length).toBe(2);
  expect(layoutLanes(traces, []).length).toBe(2);
});

test("logic mode shows the empty state", async () => {
  const app = await shell();
  const { config } = await ready(app);
  expect(config().workMode).toBe("logic");
  await openFunction(app);
  await app.waitFor("Function needs oscilloscope mode");
  expect(app.count("id:function:panel")).toBe(0);
  expect(app.count("id:spectrum")).toBe(0);
  expect(app.count("id:xy")).toBe(0);
}, 180000);

test("math: enable adds a lane and header, op and V/div reach the bridge", async () => {
  const app = await shell();
  const { session, config, functions } = await ready(app);
  try {
    await toDso(app, session, config);
    await openFunction(app);
    await app.waitFor("id:function:panel", { timeout: 10000 });
    await app.waitUntil(() => functions().math.available, { timeout: 10000 });
    expect(app.count("id:trace-header:math")).toBe(0);
    const before = app.layout("label:Trace headers")!.height;
    await app.press("label:Enable math");
    await app.waitUntil(() => functions().math.enabled, { timeout: 10000 });
    await app.waitFor("id:trace-header:math", { timeout: 5000 });
    expect(app.count("label:Trace header Math")).toBe(1);
    expect(app.layout("label:Trace headers")!.height).toBe(before);
    const op = functions().math.op === "sub" ? "Add" : "Subtract";
    await app.press("label:Math operation");
    await app.press(`role:option[${op}]`);
    await app.waitUntil(() => functions().math.op === (op === "Add" ? "add" : "sub"), { timeout: 5000 });
    const m = functions().math;
    const vdiv = m.vdivs.find((v) => v !== m.vdiv)!;
    await app.press("label:Math V/div");
    await app.press(`role:option[${formatMathVdiv(vdiv, m.unit)}]`);
    await app.waitUntil(() => functions().math.vdiv === vdiv, { timeout: 5000 });
    await app.press("label:Enable math");
    await app.waitUntil(() => !functions().math.enabled, { timeout: 5000 });
    await app.waitUntil(() => app.count("id:trace-header:math") === 0, { timeout: 5000 });
  } finally {
    await off(session);
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
  }
}, 180000);

test("FFT: enable shows the spectrum, options reach the bridge, Reset zoom fits", async () => {
  const app = await shell();
  const { session, config, functions } = await ready(app);
  try {
    await toDso(app, session, config);
    await openFunction(app);
    await app.waitFor("id:function:panel", { timeout: 10000 });
    await app.waitUntil(() => functions().fft.available, { timeout: 10000 });
    expect(app.count("id:spectrum")).toBe(0);
    await app.press("label:Enable FFT");
    await app.waitUntil(() => functions().fft.enabled, { timeout: 10000 });
    await app.waitFor("id:spectrum", { timeout: 5000 });
    expect(app.count("label:Spectrum")).toBeGreaterThan(0);
    // The spectrum sits under the waveform.
    expect(app.layout("id:spectrum")!.y).toBeGreaterThan(app.layout("id:waveform")!.y);
    const f = functions().fft;
    const window = f.window === "hann" ? "Hamming" : "Hann";
    await app.press("label:FFT window");
    await app.press(`role:option[${window}]`);
    await app.waitUntil(() => functions().fft.window === (window === "Hann" ? "hann" : "hamming"), { timeout: 5000 });
    const length = f.lengths.find((n) => n !== f.length)!;
    await app.press("label:FFT length");
    await app.press(`role:option[${length}]`);
    await app.waitUntil(() => functions().fft.length === length, { timeout: 5000 });
    // The dBV range follows the Y axis.
    expect(app.accessibility("label:FFT dBV range")?.disabled).toBe(true);
    await app.press("label:FFT Y axis");
    await app.press(`role:option[${f.yMode === "dbv" ? "Linear RMS" : "dBV RMS"}]`);
    await app.waitUntil(() => functions().fft.yMode !== f.yMode, { timeout: 5000 });
    await app.waitUntil(() => app.accessibility("label:FFT dBV range")?.disabled === (functions().fft.yMode !== "dbv"), { timeout: 5000 });
    const dc = functions().fft.dcIgnored;
    await app.press("label:FFT DC ignored");
    await app.waitUntil(() => functions().fft.dcIgnored === !dc, { timeout: 5000 });
    // Reset zoom is for a zoomed spectrum.
    expect(app.accessibility("label:Reset FFT zoom")?.disabled).toBe(true);
    await session.fftZoom(2, 0.5);
    await app.waitUntil(() => functions().fft.scale < 1, { timeout: 5000 });
    await app.waitUntil(() => app.accessibility("label:Reset FFT zoom")?.disabled === false, { timeout: 5000 });
    await app.press("label:Reset FFT zoom");
    await app.waitUntil(() => functions().fft.scale === 1, { timeout: 5000 });
    await app.press("label:Enable FFT");
    await app.waitUntil(() => !functions().fft.enabled, { timeout: 5000 });
    await app.waitUntil(() => app.count("id:spectrum") === 0, { timeout: 5000 });
  } finally {
    await off(session);
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
  }
}, 180000);

test("Lissajous replaces the time view and disabling restores it", async () => {
  const app = await shell();
  const { session, config, functions } = await ready(app);
  try {
    await toDso(app, session, config);
    await openFunction(app);
    await app.waitFor("id:function:panel", { timeout: 10000 });
    await app.waitUntil(() => functions().xy.available, { timeout: 10000 });
    expect(app.count("id:xy")).toBe(0);
    expect(app.count("id:waveform")).toBe(1);
    await app.press("label:Enable Lissajous");
    await app.waitUntil(() => functions().xy.enabled, { timeout: 10000 });
    await app.waitFor("id:xy", { timeout: 5000 });
    await app.waitUntil(() => app.count("id:waveform") === 0, { timeout: 5000 });
    expect(app.count("label:Trace headers")).toBe(0);
    const xy = functions().xy;
    const percent = xy.percentMin < 100 ? Math.max(xy.percentMin, 50) : 100;
    await session.setXy({ percent });
    await app.waitUntil(() => functions().xy.percent === percent, { timeout: 5000 });
    await app.press("label:Enable Lissajous");
    await app.waitUntil(() => !functions().xy.enabled, { timeout: 5000 });
    await app.waitFor("id:waveform", { timeout: 5000 });
    expect(app.count("id:xy")).toBe(0);
    expect(app.count("label:Trace headers")).toBe(1);
  } finally {
    await off(session);
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
  }
}, 180000);
// Opens the select `label` and picks the option named `title`.
const pick = async (app: Shell, label: string, title: string) => {
  await app.press(`label:${label}`);
  await app.press(`role:option[${title}]`);
};
test("math: both sources are chosen through the UI", async () => {
  const app = await shell();
  const { session, config, functions } = await ready(app);
  try {
    await toDso(app, session, config);
    await openFunction(app);
    await app.waitFor("id:function:panel", { timeout: 10000 });
    await app.waitUntil(() => functions().math.available, { timeout: 10000 });
    const traces = await session.traces();
    await app.press("label:Enable math");
    await app.waitUntil(() => functions().math.enabled, { timeout: 10000 });
    const m = functions().math;
    const other1 = m.sources.find((i) => i !== m.source1)!;
    await pick(app, "Math source 1", channelName(traces(), other1));
    await app.waitUntil(() => functions().math.source1 === other1, { timeout: 5000 });
    const other2 = m.sources.find((i) => i !== m.source2)!;
    await pick(app, "Math source 2", channelName(traces(), other2));
    await app.waitUntil(() => functions().math.source2 === other2, { timeout: 5000 });
  } finally {
    await off(session);
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
  }
}, 180000);
test("FFT: source, sample interval and dBV range are chosen through the UI", async () => {
  const app = await shell();
  const { session, config, functions } = await ready(app);
  try {
    await toDso(app, session, config);
    await openFunction(app);
    await app.waitFor("id:function:panel", { timeout: 10000 });
    await app.waitUntil(() => functions().fft.available, { timeout: 10000 });
    const traces = await session.traces();
    await app.press("label:Enable FFT");
    await app.waitUntil(() => functions().fft.enabled, { timeout: 10000 });
    const f = functions().fft;
    const source = f.sources.find((i) => i !== f.source)!;
    await pick(app, "FFT source", channelName(traces(), source));
    await app.waitUntil(() => functions().fft.source === source, { timeout: 5000 });
    // The intervals shrink with the length: take the smallest transform.
    const length = Math.min(...functions().fft.lengths);
    if (functions().fft.length !== length) {
      await pick(app, "FFT length", String(length));
      await app.waitUntil(() => functions().fft.length === length, { timeout: 5000 });
    }
    const interval = functions().fft.intervals.find((n) => n !== functions().fft.interval)!;
    await pick(app, "FFT sample interval", formatCount(interval));
    await app.waitUntil(() => functions().fft.interval === interval, { timeout: 5000 });
    if (functions().fft.yMode !== "dbv") {
      await pick(app, "FFT Y axis", "dBV RMS");
      await app.waitUntil(() => functions().fft.yMode === "dbv", { timeout: 5000 });
    }
    await app.waitUntil(() => app.accessibility("label:FFT dBV range")?.disabled === false, { timeout: 5000 });
    const range = functions().fft.dbvRanges.find((n) => n !== functions().fft.dbvRange)!;
    await pick(app, "FFT dBV range", formatDbv(range));
    await app.waitUntil(() => functions().fft.dbvRange === range, { timeout: 5000 });
  } finally {
    await off(session);
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
  }
}, 180000);
test("FFT: wheel zooms, Shift+wheel and drag pan, double click fits", async () => {
  const app = await shell();
  const { session, config, functions } = await ready(app);
  try {
    await toDso(app, session, config);
    await openFunction(app);
    await app.waitFor("id:function:panel", { timeout: 10000 });
    await app.waitUntil(() => functions().fft.available, { timeout: 10000 });
    await app.press("label:Enable FFT");
    await app.waitUntil(() => functions().fft.enabled, { timeout: 10000 });
    await app.waitFor("id:spectrum", { timeout: 5000 });
    expect(functions().fft.scale).toBe(1);
    await app.wheel("id:spectrum", { y: -120 });
    await app.waitUntil(() => functions().fft.scale < 1, { timeout: 5000 });
    const zoomed = functions().fft;
    await app.keyboard.down("shift");
    await app.wheel("id:spectrum", { x: 60 });
    await app.keyboard.up("shift");
    await app.waitUntil(() => functions().fft.offset !== zoomed.offset, { timeout: 5000 });
    const panned = functions().fft.offset;
    await app.drag("id:spectrum", { x: 80, y: 0 });
    await app.waitUntil(() => functions().fft.offset !== panned, { timeout: 5000 });
    await app.press("id:spectrum");
    await app.press("id:spectrum");
    await app.waitUntil(() => functions().fft.scale === 1, { timeout: 5000 });
  } finally {
    await off(session);
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
  }
}, 180000);
test("Lissajous: X and Y channels and the percent slider through the UI", async () => {
  const app = await shell();
  const { session, config, functions } = await ready(app);
  const limit = config().sampleLimit;
  try {
    await toDso(app, session, config);
    // The slider has a range only above 16 K samples, deeper than the demo
    // oscilloscope's depth list (10 K at most), which the core still takes.
    const deepest = 65536;
    await session.setSampleLimit(deepest);
    await app.waitUntil(() => config().sampleLimit === deepest, { timeout: 5000 });
    await openFunction(app);
    await app.waitFor("id:function:panel", { timeout: 10000 });
    await app.waitUntil(() => functions().xy.available, { timeout: 10000 });
    const traces = await session.traces();
    await app.press("label:Enable Lissajous");
    await app.waitUntil(() => functions().xy.enabled, { timeout: 10000 });
    const xy = functions().xy;
    const x = xy.sources.find((i) => i !== xy.x)!;
    await pick(app, "Lissajous X channel", channelName(traces(), x));
    await app.waitUntil(() => functions().xy.x === x, { timeout: 5000 });
    const y = functions().xy.sources.find((i) => i !== functions().xy.y)!;
    await pick(app, "Lissajous Y channel", channelName(traces(), y));
    await app.waitUntil(() => functions().xy.y === y, { timeout: 5000 });
    // The drag starts at the middle of the slider: put the thumb there first.
    const middle = Math.round((functions().xy.percentMin + 100) / 2);
    await session.setXy({ percent: middle });
    await app.waitUntil(() => functions().xy.percent === middle, { timeout: 5000 });
    // While held, the label follows the thumb and the core keeps its value;
    // the release commits it.
    await app.dragAndHold("label:Lissajous percent", { x: -30, y: 0 });
    expect(functions().xy.percent).toBe(middle);
    expect(app.count(`text:Percent of the capture: ${middle} %`)).toBe(0);
    await app.drop();
    await app.waitUntil(() => functions().xy.percent < middle, { timeout: 5000 });
    await app.waitFor(`text:Percent of the capture: ${functions().xy.percent} %`, { timeout: 5000 });
  } finally {
    await session.setSampleLimit(limit).catch(() => {});
    await off(session);
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
  }
}, 180000);
