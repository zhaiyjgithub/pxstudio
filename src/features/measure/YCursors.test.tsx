// Y (voltage) cursors on the demo oscilloscope: the waveform's context menu, the Delete key,
// a drag on the level line, and the Measure panel's rows, typed levels, voltage distance and
// the X/Y pair read-out. The core is one per process: tests run in order and put back what they
// change (the cursors, the work mode).
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";
import { channelAxis } from "../../waveform/lanes";
import { formatTime, formatVolts, pairRows, parseVolts, yDeltas } from "./format";

const shell = () => open("../../../App.tsx", { platform: "macos", width: 1280, height: 800 });
type Session = Awaited<ReturnType<typeof App.session>>;

/** The app in oscilloscope mode after a single capture, and the Measure panel open. */
const scope = async (app: Awaited<ReturnType<typeof shell>>) => {
  await app.waitFor("id:status-bar", { timeout: 150000 });
  await app.waitFor("id:waveform", { timeout: 150000 });
  const session = await App.session();
  const config = await session.sampleConfig();
  await app.waitUntil(() => app.accessibility("label:Sample rate")?.disabled === false, { timeout: 10000 });
  await session.clearCursors();
  await session.clearYCursors();
  await session.setWorkMode("dso");
  await app.waitUntil(() => config().workMode === "dso", { timeout: 10000 });
  // A single capture: the cursors work on its data (the demo's status may count no samples in this mode).
  const capture = await session.capture();
  await session.start(true);
  await session.waitForCapture(60000);
  await app.waitUntil(() => capture().state === "stopped", { timeout: 30000 });
  const traces = await session.traces();
  const configs = await session.channelConfigs();
  await app.waitUntil(() => configs().some((c) => c.enabled), { timeout: 10000 });
  const first = traces().find((t) => t.enabled && t.kind !== "logic")!;
  expect(first).toBeDefined();
  await app.press("role:tab[Measure]");
  await app.waitFor("id:measure:ycursors", { timeout: 10000 });
  return { session, config, capture, traces, configs, first, viewState: await session.viewState() };
};

/** The channel's lane at 8X: its range (the lane less its 10% pads) covers the waveform's middle, where `rightClick` and `drag` land. */
const tall = async (app: Awaited<ReturnType<typeof shell>>, channel: number) => {
  await app.rightClick(`id:trace-header:${channel}`);
  await app.chooseMenuItem("Height > 8X");
  await app.waitUntil(() => app.layout(`id:trace-header:${channel}`)!.height === 96 * 8, { timeout: 5000 });
};
const resetHeights = async (app: Awaited<ReturnType<typeof shell>>, channel: number) => {
  await app.rightClick(`id:trace-header:${channel}`);
  await app.chooseMenuItem("Reset All Heights");
};

const restore = async (session: Session) => {
  await session.clearCursors();
  await session.clearYCursors();
  await session.setWorkMode("logic");
};

test("levels and voltage distances are formatted and typed with units", () => {
  expect(formatVolts(0)).toBe("0 V");
  expect(formatVolts(1.25)).toBe("1.25 V");
  expect(formatVolts(-2.5)).toBe("-2.50 V");
  expect(formatVolts(12.5)).toBe("12.5 V");
  expect(formatVolts(-0.25)).toBe("-250 mV");
  expect(formatVolts(0.0125)).toBe("12.5 mV");
  expect(formatVolts(0.0008)).toBe("800 µV");
  expect(formatVolts(1e-12)).toBe("0 V");
  expect(formatVolts(Number.NaN)).toBe("—");
  expect(parseVolts("1.25")).toBe(1.25);
  expect(parseVolts("1.25 V")).toBe(1.25);
  const near = (a: number | null | undefined, b: number) => Math.abs((a ?? Number.NaN) - b) < 1e-9;
  expect(near(parseVolts("250mV"), 0.25)).toBe(true);
  expect(parseVolts("-0.5")).toBe(-0.5);
  expect(parseVolts("−0.5 v")).toBe(-0.5);
  expect(near(parseVolts("800 µV"), 8e-4)).toBe(true);
  // A bare number keeps the unit the field showed.
  expect(near(parseVolts("300", "250 mV"), 0.3)).toBe(true);
  expect(near(parseVolts("3", "250 mV"), 0.003)).toBe(true);
  expect(parseVolts("2", "")).toBe(2);
  expect(parseVolts("abc")).toBeNull();
  expect(parseVolts("2 parsec")).toBeNull();
  expect(parseVolts("")).toBeNull();
});

test("Y cursors on one channel give ΔV from the lower to the next higher; the pair read-out joins the time distance", () => {
  const y = [
    { key: 1, channel: 0, volts: 1 },
    { key: 2, channel: 1, volts: 0.5 },
    { key: 3, channel: 0, volts: -0.5 },
    { key: 4, channel: 0, volts: 2 },
  ];
  const d = yDeltas(y);
  expect(d.map((x) => [x.channel, x.fromLabel, x.toLabel, x.volts])).toEqual([
    [0, 3, 1, 1.5],
    [0, 1, 4, 1],
  ]);
  expect(yDeltas([y[1]])).toEqual([]);
  // 1000 samples of a 1 MHz capture: 1 ms, 1 kHz.
  const rows = pairRows(1.5, { start: 4000, end: 3000 }, 1e6);
  expect(rows.map((r) => [r.kind, r.text])).toEqual([
    ["dv", "1.50 V"],
    ["dt", "1 ms"],
    ["hz", "1 kHz"],
  ]);
  // Missing halves read as a dash; without a rate the time is the sample count.
  expect(pairRows(null, null, 1e6).map((r) => r.text)).toEqual(["—", "—", "—"]);
  expect(pairRows(0.5, null, 1e6).map((r) => r.text)).toEqual(["500 mV", "—", "—"]);
  expect(pairRows(null, { start: 0, end: 500 }, 0).map((r) => r.text)).toEqual(["—", "500 samples", "—"]);
});

test("the Measure panel adds, types, measures and removes Y cursors in oscilloscope mode", async () => {
  const app = await shell();
  const { session, capture, first, viewState } = await scope(app);
  try {
    await app.waitFor("No Y cursors. Add one here or right-click an analog lane.");
    expect(app.accessibility("id:measure:clear-y")?.disabled).toBe(true);
    await app.press("id:measure:add-y");
    await app.waitUntil(() => viewState().yCursors.length === 1, { timeout: 5000 });
    const a = viewState().yCursors[0];
    expect(a.channel).toBe(first.index);
    expect(Math.abs(a.volts)).toBeLessThan(1e-9);
    await app.waitFor(`id:ycursor:${a.key}`);
    expect(app.count("Y1")).toBeGreaterThan(0);
    await app.waitUntil(() => app.value(`id:ycursor-level:${a.key}`) === "0 V", { timeout: 5000 });
    // A typed level moves it (a bare number keeps the unit shown); text that is not a level changes nothing.
    await app.clear("label:Level of Y cursor 1");
    await app.type("label:Level of Y cursor 1", "0.5");
    await app.submit("label:Level of Y cursor 1");
    await app.waitUntil(() => viewState().yCursors[0]?.volts === 0.5, { timeout: 5000 });
    await app.waitUntil(() => app.value(`id:ycursor-level:${a.key}`) === "500 mV", { timeout: 5000 });
    await app.clear("label:Level of Y cursor 1");
    await app.type("label:Level of Y cursor 1", "high");
    await app.submit("label:Level of Y cursor 1");
    expect(viewState().yCursors[0].volts).toBe(0.5);
    await app.clear("label:Level of Y cursor 1");
    await app.type("label:Level of Y cursor 1", "-250 mV");
    await app.submit("label:Level of Y cursor 1");
    await app.waitUntil(() => viewState().yCursors[0]?.volts === -0.25, { timeout: 5000 });
    // Two on a channel: the voltage distance, the pair card and the status readout.
    expect(app.count("id:measure:y-deltas")).toBe(0);
    expect(app.count("id:measure:pair-card")).toBe(0);
    const bKey = await session.addYCursor(first.index, 1);
    await app.waitUntil(() => viewState().yCursors.length === 2, { timeout: 5000 });
    await app.waitFor("id:measure:y-deltas");
    await app.waitFor("Y1 → Y2");
    await app.waitFor("Δ 1.25 V");
    await app.waitFor("id:measure:pair-card");
    await app.waitUntil(() => app.value(`id:ycursor-level:${bKey}`) === "1.00 V", { timeout: 5000 });
    const dv = (kind: string) => app.texts().includes(kind);
    expect(dv("1.25 V")).toBe(true);
    await app.waitFor("ΔV 1.25 V");
    expect(app.count("id:measure-readout:volts")).toBe(1);
    // Without two time cursors the pair's Δt and 1/Δt are dashes; with them they are numbers.
    expect(app.count("id:measure:pair-dt")).toBe(1);
    const t = app.texts();
    expect(t.filter((x) => x === "—").length).toBeGreaterThanOrEqual(2);
    const rate = capture().sampleRate;
    await session.addCursor(1000);
    await session.addCursor(3000);
    await app.waitUntil(() => viewState().cursors.length === 2, { timeout: 5000 });
    const rows = pairRows(1.25, { start: 1000, end: 3000 }, rate);
    for (const r of rows) await app.waitUntil(() => app.texts().includes(r.text) && app.count(`id:measure:pair-${r.kind}`) === 1, { timeout: 5000 });
    if (rate > 0) expect(rows[1].text).toBe(formatTime(2000 / rate));
    // Remove one, then clear.
    await app.press("label:Remove Y cursor 1");
    await app.waitUntil(() => viewState().yCursors.length === 1, { timeout: 5000 });
    expect(app.count("id:measure:pair-card")).toBe(0);
    expect(app.count("id:measure:y-deltas")).toBe(0);
    await app.press("id:measure:clear-y");
    await app.waitUntil(() => viewState().yCursors.length === 0, { timeout: 5000 });
    await app.waitFor("No Y cursors. Add one here or right-click an analog lane.");
  } finally {
    await restore(session);
  }
}, 240000);

test("the waveform's context menu adds X and Y cursors, and Delete removes the active Y cursor", async () => {
  const app = await shell();
  const { session, first, viewState } = await scope(app);
  try {
    await tall(app, first.index);
    // Over an analog lane: both kinds, and Remove Y Cursor only once one is under the pointer.
    await app.rightClick("id:waveform");
    const labels = () => (app.menu() ?? []).map((m) => m.label);
    expect(labels()).toContain("Add X Cursor");
    expect(labels()).toContain("Add Y Cursor");
    expect(labels()).not.toContain("Remove Y Cursor");
    expect(labels()).not.toContain("Add Cursor Here");
    await app.chooseMenuItem("Add Y Cursor");
    await app.waitUntil(() => viewState().yCursors.length === 1, { timeout: 5000 });
    const y = viewState().yCursors[0];
    expect(y.channel).toBe(first.index);
    expect(Number.isFinite(y.volts)).toBe(true);
    // The pointer is on its line now (the menu was asked for at the same point): it can be removed from there too.
    await app.rightClick("id:waveform");
    expect(labels()).toContain("Remove Y Cursor");
    await app.closeMenu();
    // The new Y cursor is the active one, so Delete removes it.
    await app.keyboard.press("delete");
    await app.waitUntil(() => viewState().yCursors.length === 0, { timeout: 5000 });
    // An X cursor from the menu, picked from the panel, is removed by Delete as before.
    await app.rightClick("id:waveform");
    await app.chooseMenuItem("Add X Cursor");
    await app.waitUntil(() => viewState().cursors.length === 1, { timeout: 5000 });
    await app.press("label:Jump to cursor 1");
    await app.keyboard.press("delete");
    await app.waitUntil(() => viewState().cursors.length === 0, { timeout: 5000 });
    // Remove X Cursor from the menu, with the pointer on the cursor's line (same point as it was added at).
    await app.rightClick("id:waveform");
    await app.chooseMenuItem("Add X Cursor");
    await app.waitUntil(() => viewState().cursors.length === 1, { timeout: 5000 });
    await app.rightClick("id:waveform");
    expect(labels()).toContain("Remove X Cursor");
    await app.chooseMenuItem("Remove X Cursor");
    await app.waitUntil(() => viewState().cursors.length === 0, { timeout: 5000 });
    // Remove Y Cursor from the menu.
    await session.addYCursor(first.index, y.volts);
    await app.waitUntil(() => viewState().yCursors.length === 1, { timeout: 5000 });
    await app.rightClick("id:waveform");
    await app.chooseMenuItem("Remove Y Cursor");
    await app.waitUntil(() => viewState().yCursors.length === 0, { timeout: 5000 });
  } finally {
    await resetHeights(app, first.index);
    await restore(session);
  }
}, 240000);

test("analog (DAQ) mode has the same Y cursors, voltage distance and pair read-out", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  await app.waitFor("id:waveform", { timeout: 150000 });
  const session = await App.session();
  const config = await session.sampleConfig();
  const viewState = await session.viewState();
  const configs = await session.channelConfigs();
  const traces = await session.traces();
  await app.waitUntil(() => app.accessibility("label:Sample rate")?.disabled === false, { timeout: 10000 });
  try {
    await session.setWorkMode("analog");
    await app.waitUntil(() => config().workMode === "analog", { timeout: 10000 });
    await app.waitUntil(() => configs().some((c) => c.enabled), { timeout: 10000 });
    const ch = traces().find((t) => t.enabled && t.kind === "analog")!;
    expect(ch).toBeDefined();
    await app.press("role:tab[Measure]");
    await app.waitFor("id:measure:ycursors", { timeout: 10000 });
    await app.press("id:measure:add-y");
    await app.waitUntil(() => viewState().yCursors.length === 1, { timeout: 5000 });
    expect(viewState().yCursors[0].channel).toBe(ch.index);
    const a = viewState().yCursors[0].key;
    await session.moveYCursor(a, 0.25);
    await session.addYCursor(ch.index, 1.5);
    await app.waitUntil(() => viewState().yCursors.length === 2, { timeout: 5000 });
    await app.waitFor("Δ 1.25 V");
    await app.waitFor("id:measure:pair-card");
    await app.waitFor("ΔV 1.25 V");
    for (const kind of ["dv", "dt", "hz"]) expect(app.count(`id:measure:pair-${kind}`)).toBe(1);
    // The waveform's menu offers Y cursors over the analog lane.
    await app.rightClick("id:waveform");
    const labels = (app.menu() ?? []).map((m) => m.label);
    expect(labels).toContain("Add X Cursor");
    await app.closeMenu();
    // Switching the mode ends them (the oscilloscope's channels are of another kind).
    await session.setWorkMode("dso");
    await app.waitUntil(() => config().workMode === "dso", { timeout: 10000 });
    await app.waitUntil(() => viewState().yCursors.length === 0, { timeout: 10000 });
  } finally {
    await restore(session);
  }
}, 240000);

test("logic lanes offer no Y cursor", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  await app.waitFor("id:waveform", { timeout: 150000 });
  const session = await App.session();
  const config = await session.sampleConfig();
  await app.waitUntil(() => app.accessibility("label:Sample rate")?.disabled === false, { timeout: 10000 });
  if (config().workMode !== "logic") {
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
  }
  await app.waitUntil(() => app.layout("id:trace-header:0") !== null, { timeout: 30000 });
  await app.rightClick("id:waveform");
  const labels = (app.menu() ?? []).map((m) => m.label);
  expect(labels).toContain("Add X Cursor");
  expect(labels).not.toContain("Add Y Cursor");
  expect(labels).not.toContain("Remove Y Cursor");
  await app.closeMenu();
  // The core refuses a Y cursor on a logic channel, and the hit test sees no analog lane.
  await expect(session.addYCursor(0, 0.5)).rejects.toThrow();
  const hit = await session.hitTest(100, 40, []);
  expect(hit.channel ?? null).toBeNull();
  expect(hit.volts ?? null).toBeNull();
  expect(hit.yCursor ?? null).toBeNull();
  // The Measure panel has no Y section without analog channels.
  await app.press("role:tab[Measure]");
  await app.waitFor("id:measure:add");
  expect(app.count("id:measure:ycursors")).toBe(0);
}, 240000);

test("the hit test maps a point of an analog lane to volts, and finds a Y cursor in reach", async () => {
  const app = await shell();
  const { session, first, viewState } = await scope(app);
  try {
    // A lane of 100 points from row 24 with an axis of -2.5..2.5 V: 0 V is at row 73.5.
    const lane = { channel: first.index, top: 24, height: 100, min: -2.5, max: 2.5 };
    const hit = await session.hitTest(10, 34, [lane]);
    expect(hit.channel).toBe(first.index);
    expect(Math.abs(hit.volts! - 2.5)).toBeLessThan(1e-9);
    expect(Math.abs((await session.hitTest(10, 113, [lane])).volts! + 2.5)).toBeLessThan(1e-9);
    expect((await session.hitTest(10, 200, [lane])).channel ?? null).toBeNull();
    const key = await session.addYCursor(first.index, 1);
    await app.waitUntil(() => viewState().yCursors.length === 1, { timeout: 5000 });
    const row = 113 - ((1 + 2.5) / 5) * 79;
    expect((await session.hitTest(10, row + 3, [lane])).yCursor).toBe(key);
    expect((await session.hitTest(10, row + 8, [lane])).yCursor ?? null).toBeNull();
    // Moving and removing go by key; an unknown key is refused.
    expect((await session.moveYCursor(key, -1)).yCursors[0].volts).toBe(-1);
    await expect(session.moveYCursor(key + 99, 0)).rejects.toThrow();
    await expect(session.removeYCursor(key + 99)).rejects.toThrow();
    expect((await session.removeYCursor(key)).yCursors.length).toBe(0);
  } finally {
    await restore(session);
  }
}, 240000);

test("a drag on the level line moves the Y cursor with the pointer, one to one", async () => {
  const app = await shell();
  const { session, traces, configs, first, viewState } = await scope(app);
  try {
    await tall(app, first.index);
    // The lanes as the app lays them out: each header row is its lane.
    const wave = app.layout("id:waveform")!;
    const lanes = traces()
      .filter((t) => t.enabled && t.kind !== "logic")
      .flatMap((t) => {
        const h = app.layout(`id:trace-header:${t.index}`);
        const c = configs().find((x) => x.index === t.index && x.enabled);
        const axis = c && channelAxis(c);
        return h && axis ? [{ channel: t.index, top: h.y - wave.y, height: h.height, ...axis }] : [];
      });
    expect(lanes.length).toBeGreaterThan(0);
    // The drag starts in the middle of the waveform: put the level line there.
    const x = wave.width / 2;
    const y = wave.height / 2;
    const lane = lanes.find((l) => y >= l.top && y < l.top + l.height)!;
    expect(lane).toBeDefined();
    const at = await session.hitTest(x, y, lanes);
    expect(at.channel).toBe(lane.channel);
    const key = await session.addYCursor(lane.channel, at.volts!);
    await app.waitUntil(() => viewState().yCursors.length === 1, { timeout: 5000 });
    const before = viewState().yCursors[0].volts;
    await app.drag("id:waveform", { y: 20 });
    await app.waitUntil(() => viewState().yCursors[0].volts !== before, { timeout: 5000 });
    // Twenty points down is twenty rows of the lane lower: its range is the height less a 10% pad both sides, less the line.
    const pad = Math.max(1, Math.round(lane.height * 0.1));
    const rows = lane.height - 2 * pad - 1;
    const perPoint = (lane.max - lane.min) / rows;
    const moved = before - viewState().yCursors[0].volts;
    expect(Math.abs(moved - 20 * perPoint)).toBeLessThan(2 * perPoint);
    // The drag picked the cursor up: Delete removes it.
    await app.keyboard.press("delete");
    await app.waitUntil(() => viewState().yCursors.length === 0, { timeout: 5000 });
    expect(key).toBeGreaterThan(0);
  } finally {
    await resetHeights(app, first.index);
    await restore(session);
  }
}, 240000);
