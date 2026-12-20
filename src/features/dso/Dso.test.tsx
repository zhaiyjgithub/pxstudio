// The oscilloscope's controls on the demo device: the time per division in
// the capture toolbar, the Scope panel (channel settings, measurements) and
// the Trigger panel's level and Auto set. The core is one per process: tests
// run in order, switch to oscilloscope mode and restore logic mode in a
// `finally`. A DSO capture is stopped only once its first data has come (a
// stop before the first frame can hang the demo).
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";
import { couplingTitles, formatHertz, formatMeasure, formatTimebase, formatTime, formatVdiv, formatVolts } from "./format";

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
  return {
    session,
    config,
    configs: await session.channelConfigs(),
    measurements: await session.dsoMeasurements(),
    trigger: await session.trigger(),
    capture: await session.capture(),
    view: await session.viewState(),
  };
};

const toDso = async (app: Shell, session: Awaited<ReturnType<typeof App.session>>, config: () => { workMode: string }) => {
  await session.setWorkMode("dso");
  await app.waitUntil(() => config().workMode === "dso", { timeout: 10000 });
  await app.waitFor("id:capture:timebase", { timeout: 10000 });
};

const openScope = async (app: Shell) => {
  await app.press("role:tab[Scope]");
  await app.waitUntil(() => app.accessibility("role:tab[Scope]")?.selected === true);
};

test("times, volts and measurements are formatted with units", () => {
  expect(formatTimebase(500)).toBe("500 ns/div");
  expect(formatTimebase(2e6)).toBe("2 ms/div");
  expect(formatTimebase(1e10)).toBe("10 s/div");
  expect(formatTime(2.5e-6)).toBe("2.5 µs");
  expect(formatVdiv(500)).toBe("500 mV");
  expect(formatVdiv(2000)).toBe("2 V");
  expect(formatVolts(0.0025)).toBe("2.5 mV");
  expect(formatHertz(1.25e6)).toBe("1.25 MHz");
  expect(formatMeasure("frequency", 1500)).toBe("1.5 kHz");
  expect(formatMeasure("positiveDuty", 50)).toBe("50 %");
  expect(formatMeasure("pulseCount", 3)).toBe("3");
  expect(formatMeasure("period", null)).toBe("--");
  expect(formatMeasure("period", undefined)).toBe("--");
  expect(couplingTitles.ac).toBe("AC");
});

test("logic mode has no time per division and the Scope panel is empty", async () => {
  const app = await shell();
  const { config } = await ready(app);
  expect(config().workMode).toBe("logic");
  expect(app.count("id:capture:timebase")).toBe(0);
  expect(app.count("id:capture:rate")).toBe(1);
  await openScope(app);
  await app.waitFor("No scope channels");
  expect(app.count("id:scope:panel")).toBe(0);
}, 180000);

test("the time per division Select sets the timebase and the view follows", async () => {
  const app = await shell();
  const { session, config, view } = await ready(app);
  try {
    await toDso(app, session, config);
    expect(config().timebases.length).toBeGreaterThan(3);
    expect(config().timebases).toContain(config().timebaseNs);
    // The sample rate is shown, not chosen.
    expect(app.count("id:capture:rate")).toBe(0);
    expect(app.count("id:capture:rate-text")).toBe(1);
    const before = config().timebaseNs;
    const target = config().timebases.find((t) => t !== before)!;
    await app.press("id:capture:timebase");
    await app.press(`role:option[${formatTimebase(target)}]`);
    await app.waitUntil(() => config().timebaseNs === target, { timeout: 10000 });
    await app.waitUntil(() => Math.abs(view().scale * view().width - (target * 10) / 1e9) < (target * 10) / 1e9 / 100, { timeout: 5000 });
    // The same choice again changes nothing.
    await app.press("id:capture:timebase");
    await app.press(`role:option[${formatTimebase(target)}]`);
    expect(config().timebaseNs).toBe(target);
    await session.setTimebase(before);
    await app.waitUntil(() => config().timebaseNs === before, { timeout: 5000 });
  } finally {
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
  }
}, 180000);

test("Zoom In and Zoom Out step the timebase", async () => {
  const app = await shell();
  const { session, config } = await ready(app);
  try {
    await toDso(app, session, config);
    const list = config().timebases;
    // A middle step, so both directions have room. The zoom happens in the app's realm, so what
    // it did is read from the toolbar's Select.
    const i = Math.floor(list.length / 2);
    await session.setTimebase(list[i]);
    await app.waitFor(formatTimebase(list[i]), { timeout: 5000 });
    await app.press("label:Zoom In");
    await app.waitFor(formatTimebase(list[i + 1]), { timeout: 5000 });
    await app.press("label:Zoom Out");
    await app.waitFor(formatTimebase(list[i]), { timeout: 5000 });
    await app.press("label:Zoom Out");
    await app.waitFor(formatTimebase(list[i - 1]), { timeout: 5000 });
    await session.setTimebase(500);
  } finally {
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
  }
}, 180000);

test("a channel card's controls round-trip through the core", async () => {
  const app = await shell();
  const { session, config, configs } = await ready(app);
  try {
    await toDso(app, session, config);
    await openScope(app);
    await app.waitFor("id:scope:panel", { timeout: 10000 });
    await app.waitUntil(() => configs().some((c) => c.kind === "dso"), { timeout: 10000 });
    const c = configs().find((x) => x.kind === "dso" && x.enabled)!;
    const i = c.index;
    // Every control names its channel.
    for (const what of ["V/div", "Offset", "Coupling", "Probe factor"]) {
      expect(app.count(`label:${what} of channel ${i}`)).toBe(1);
    }
    const vdiv = c.vdivsMv.find((v) => v !== c.vdivMv)!;
    await app.press(`label:V/div of channel ${i}`);
    await app.press(`role:option[${formatVdiv(vdiv)}]`);
    await app.waitUntil(() => configs().find((x) => x.index === i)?.vdivMv === vdiv, { timeout: 5000 });
    const factor = c.factors.find((f) => f !== c.factor)!;
    await app.press(`label:Probe factor of channel ${i}`);
    await app.press(`role:option[${factor}×]`);
    await app.waitUntil(() => configs().find((x) => x.index === i)?.factor === factor, { timeout: 5000 });
    const coupling = c.couplings.find((k) => k !== c.coupling)!;
    await app.press(`label:Coupling of channel ${i}`);
    await app.press(`role:option[${couplingTitles[coupling]}]`);
    await app.waitUntil(() => configs().find((x) => x.index === i)?.coupling === coupling, { timeout: 5000 });
    const offset = c.offset + 5 <= c.offsetMax ? c.offset + 5 : c.offset - 5;
    await app.clear(`label:Offset of channel ${i}`);
    await app.type(`label:Offset of channel ${i}`, String(offset));
    await app.waitUntil(() => configs().find((x) => x.index === i)?.offset === offset, { timeout: 5000 });
    await session.setChannelConfig(i, { vdivMv: c.vdivMv, factor: c.factor, coupling: c.coupling, offset: c.offset });
  } finally {
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
  }
}, 180000);

test("measurements fill after the first frame", async () => {
  const app = await shell();
  const { session, config, capture, measurements } = await ready(app);
  try {
    await toDso(app, session, config);
    await openScope(app);
    await app.waitFor("id:scope:measurements", { timeout: 10000 });
    // The demo captures until it is stopped.
    await app.press("label:Start Capture");
    await app.waitFor("label:Stop Capture", { timeout: 10000 });
    await app.waitUntil(() => capture().haveData, { timeout: 15000 });
    await app.waitUntil(() => measurements().some((m) => m.value !== null && m.value !== undefined), { timeout: 15000 });
    await app.waitFor("id:scope:measure:peakToPeak", { timeout: 5000 });
    await app.waitUntil(() => app.texts().some((t) => /^-?[\d.]+ (V|mV|µV)$/.test(t)), { timeout: 10000 });
    await app.press("label:Stop Capture");
    await app.waitUntil(() => app.accessibility("label:Start Capture")?.disabled === false, { timeout: 20000 });
  } finally {
    if (capture().state === "recording") await session.stop();
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 20000 });
  }
}, 180000);

test("the Trigger panel's level and Auto set", async () => {
  const app = await shell();
  const { session, config, trigger, capture } = await ready(app);
  try {
    await toDso(app, session, config);
    await app.press("role:tab[Trigger]");
    await app.waitFor("label:Trigger level", { timeout: 10000 });
    // Auto set needs a running scope.
    expect(app.accessibility("label:Auto set")?.disabled).toBe(true);
    const t = trigger().dso;
    const level = Math.round((t.levelMin + t.levelMax) / 2);
    await app.clear("label:Trigger level");
    await app.type("label:Trigger level", String(level));
    await app.waitUntil(() => Math.abs(trigger().dso.level - level) < Math.abs(t.levelMax - t.levelMin) / 100, { timeout: 5000 });
    await app.press("label:Start Capture");
    await app.waitFor("label:Stop Capture", { timeout: 10000 });
    await app.waitUntil(() => capture().haveData, { timeout: 15000 });
    await app.waitUntil(() => app.accessibility("label:Auto set")?.disabled === false, { timeout: 5000 });
    await app.press("label:Auto set");
    await app.waitUntil(() => capture().haveData, { timeout: 5000 });
    await app.press("label:Stop Capture");
    await app.waitUntil(() => app.accessibility("label:Start Capture")?.disabled === false, { timeout: 20000 });
    await app.waitUntil(() => app.accessibility("label:Auto set")?.disabled === true, { timeout: 5000 });
  } finally {
    if (capture().state === "recording") await session.stop();
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 20000 });
  }
}, 180000);
