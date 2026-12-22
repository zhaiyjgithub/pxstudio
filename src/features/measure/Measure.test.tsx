// The Measure panel, the context-menu helper and the readout, on the demo
// device. The core is one per process: tests run in order and put back what
// they change. `ready` captures once, so there is data.
//
// A measure point set or cleared in one realm reaches the other only through
// a call that returns the view state: the test reads the app's changes back
// with `fresh` (a cursor moved onto itself), and makes its own changes
// through the app's controls.
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";
import { cursorDeltas, deltaSamplesText, edgeRows, formatAt, formatMeasurement, formatTime, parseTime, pulseRows } from "./format";
const shell = () => open("../../../App.tsx", { platform: "macos", width: 1280, height: 800 });
type Session = Awaited<ReturnType<typeof App.session>>;
type Harness = { waitUntil: Awaited<ReturnType<typeof shell>>["waitUntil"] };
const captured = async (app: Harness, session: Session, start: () => Promise<unknown>) => {
  const capture = await session.capture();
  if (capture().samples === 0 || capture().state !== "stopped") {
    await start();
    await app.waitUntil(() => capture().samples > 0 && capture().state === "stopped", { timeout: 30000 });
  }
  return capture;
};
const ready = async (app: Awaited<ReturnType<typeof shell>>) => {
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  // The channels have loaded once the status bar counts them.
  await app.waitUntil(() => app.texts().some((t) => /^[1-9]\d* channels$/.test(t)), { timeout: 10000 });
  const capture = await captured(app, session, () => app.press("label:Start Capture"));
  await session.clearCursors();
  await session.clearMeasurePoint();
  await app.press("role:tab[Measure]");
  await app.waitFor("id:measure:add");
  return { session, capture, viewState: await session.viewState() };
};
const noCursors = "No cursors. Add one here or right-click the waveform.";
test("times, deltas and measurements are formatted with units", () => {
  expect(formatTime(1.25e-6)).toBe("1.25 µs");
  expect(formatTime(80e-6)).toBe("80 µs");
  expect(formatTime(0)).toBe("0 s");
  expect(formatTime(2.5e-9)).toBe("2.5 ns");
  expect(formatTime(3e-12)).toBe("3 ps");
  expect(formatTime(1.5)).toBe("1.5 s");
  expect(formatAt(1000, 25e6)).toBe("40 µs");
  expect(formatAt(1000, 0)).toBe("1000 samples");
  expect(formatMeasurement({ kind: "duty", value: 50, unit: "%", valid: true })).toBe("50 %");
  expect(formatMeasurement({ kind: "frequency", value: 12500, unit: "Hz", valid: true })).toBe("12.5 kHz");
  expect(formatMeasurement({ kind: "width", value: 0, unit: "s", valid: false })).toBe("—");
  expect(pulseRows([]).map((r) => r.text)).toEqual(["—", "—", "—", "—"]);
  const deltas = cursorDeltas(
    [
      { key: 7, sample: 3000 },
      { key: 9, sample: 1000 },
    ],
    25e6,
  );
  expect(deltas).toHaveLength(1);
  expect(deltas[0]).toMatchObject({ from: 9, to: 7, fromLabel: 2, toLabel: 1, samples: 2000, seconds: 80e-6 });
  expect(Math.round(deltas[0].hz!)).toBe(12500);
});
test("typed cursor times are parsed with units", () => {
  expect(parseTime("40 µs", 25e6)).toBe(1000);
  expect(parseTime("40us", 25e6)).toBe(1000);
  expect(parseTime("0.04ms", 25e6)).toBe(1000);
  expect(parseTime("4e-5", 25e6)).toBe(1000);
  expect(parseTime("1.5 s", 1000)).toBe(1500);
  // A bare number keeps the unit the field showed.
  expect(parseTime("80", 25e6, "40 µs")).toBe(2000);
  expect(parseTime("80", 25e6)).toBe(2e9);
  expect(parseTime("1000", 0)).toBe(1000);
  expect(parseTime("1000 samples", 0)).toBe(1000);
  expect(parseTime("5 µs", 0)).toBeNull();
  expect(parseTime("abc", 25e6)).toBeNull();
  expect(parseTime("-3 us", 25e6)).toBeNull();
  expect(parseTime("3 parsec", 25e6)).toBeNull();
  expect(parseTime("", 25e6)).toBeNull();
});
test("the Measure panel lists the cursors and the distance between them", async () => {
  const app = await shell();
  const { session, capture, viewState } = await ready(app);
  const rate = capture().sampleRate;
  expect(rate).toBeGreaterThan(0);
  await app.waitFor(noCursors, { timeout: 5000 });
  expect(app.accessibility("id:measure:clear")?.disabled).toBe(true);
  const a = await session.addCursor(1000);
  const b = await session.addCursor(3000);
  await app.waitUntil(() => viewState().cursors.length === 2, { timeout: 5000 });
  await app.waitFor(`id:cursor:${a}`);
  await app.waitFor(`id:cursor:${b}`);
  await app.waitUntil(() => app.value(`id:cursor-time:${a}`) === formatAt(1000, rate), { timeout: 5000 });
  await app.waitUntil(() => app.value(`id:cursor-time:${b}`) === formatAt(3000, rate), { timeout: 5000 });
  const delta = cursorDeltas(viewState().cursors, rate)[0];
  await app.waitFor(`Δ ${formatTime(delta.seconds!)}`);
  // The distance in samples sits next to the time.
  await app.waitFor("(2000 samples)", { timeout: 5000 });
  expect(app.count("id:measure:deltas")).toBe(1);
  expect(app.count("C1 → C2")).toBe(1);
  await session.clearCursors();
}, 180000);
test("the distance in samples is shown beside the time, and alone without a rate", () => {
  const [d] = cursorDeltas([{ key: 1, sample: 1000 }, { key: 2, sample: 3000 }] as never, 1e6);
  expect(deltaSamplesText(d)).toBe("(2000 samples)");
  const [bare] = cursorDeltas([{ key: 1, sample: 1000 }, { key: 2, sample: 3000 }] as never, 0);
  expect(deltaSamplesText(bare)).toBeNull();
});
test("add, jump, remove and clear change the session's cursors", async () => {
  const app = await shell();
  const { session, viewState } = await ready(app);
  await app.press("id:measure:add");
  await app.waitUntil(() => viewState().cursors.length === 1, { timeout: 5000 });
  await app.press("id:measure:add");
  await app.waitUntil(() => viewState().cursors.length === 2, { timeout: 5000 });
  // Jumping to a cursor puts it inside the visible samples.
  const first = viewState().cursors[0];
  await session.showRegion(0, 1000);
  await app.press("label:Jump to cursor 1");
  await app.waitUntil(
    () => {
      const v = viewState();
      return first.sample >= v.offsetSamples && first.sample <= v.offsetSamples + v.samplesPerPixel * v.width;
    },
    { timeout: 5000 },
  );
  await app.press("label:Remove cursor 1");
  await app.waitUntil(() => viewState().cursors.length === 1, { timeout: 5000 });
  expect(app.count("label:Remove cursor 2")).toBe(0);
  await app.press("id:measure:clear");
  await app.waitUntil(() => viewState().cursors.length === 0, { timeout: 5000 });
  await app.waitFor(noCursors);
  await session.zoomFit(false);
}, 180000);
test("a typed cursor time moves the cursor; text that is not a time changes nothing", async () => {
  const app = await shell();
  const { session, capture, viewState } = await ready(app);
  const rate = capture().sampleRate;
  const cursor = await session.addCursor(1000);
  const field = `id:cursor-time:${cursor}`;
  await app.waitFor(field);
  expect(app.accessibility("label:Time of cursor 1")).not.toBeNull();
  await app.clear("label:Time of cursor 1");
  await app.type("label:Time of cursor 1", formatTime(3000 / rate));
  await app.submit("label:Time of cursor 1");
  await app.waitUntil(() => viewState().cursors[0]?.sample === 3000, { timeout: 5000 });
  await app.waitUntil(() => app.value(field) === formatAt(3000, rate), { timeout: 5000 });
  // Text that is not a time changes nothing.
  await app.clear("label:Time of cursor 1");
  await app.type("label:Time of cursor 1", "soon");
  await app.submit("label:Time of cursor 1");
  expect(viewState().cursors[0].sample).toBe(3000);
  await session.clearCursors();
}, 180000);
test("the pulse card shows the measurements and Clear removes the measure point", async () => {
  const app = await shell();
  const { session } = await ready(app);
  expect(app.count("id:measure:card")).toBe(0);
  const cursor = await session.addCursor(2000);
  const fresh = () => session.moveCursor(cursor, 2000);
  await app.waitFor(`id:cursor:${cursor}`);
  expect(app.accessibility("label:Measure channel")).not.toBeNull();
  await app.press("label:Measure pulse at cursor 1");
  await app.waitFor("id:measure:card");
  expect((await fresh()).measurePoint).toEqual({ channel: 0, sample: 2000 });
  const ms = await session.measurements();
  expect(ms.length).toBeGreaterThan(0);
  for (const r of pulseRows(ms)) await app.waitFor(r.text, { timeout: 5000 });
  for (const kind of ["width", "period", "frequency", "duty"]) expect(app.count(`id:measure:${kind}`)).toBe(1);
  await app.press("id:measure:clear-point");
  await app.waitUntil(() => app.count("id:measure:card") === 0, { timeout: 5000 });
  expect((await fresh()).measurePoint ?? null).toBeNull();
  await session.clearCursors();
}, 180000);
test("the measure channel select chooses the channel a cursor measures", async () => {
  const app = await shell();
  const { session } = await ready(app);
  const traces = await session.traces();
  const cursor = await session.addCursor(500);
  await app.waitFor("label:Measure pulse at cursor 1");
  await app.press("id:measure:channel");
  await app.press(`role:option[${traces()[1].name}]`);
  await app.press("label:Measure pulse at cursor 1");
  await app.waitFor("id:measure:card");
  expect((await session.moveCursor(cursor, 500)).measurePoint?.channel).toBe(1);
  await app.press("id:measure:clear-point");
  await app.waitUntil(() => app.count("id:measure:card") === 0, { timeout: 5000 });
  await session.clearCursors();
}, 180000);
test("the readout shows nothing, then the cursor distance and the pulse numbers", async () => {
  const app = await open("./Readout.main.tsx", { platform: "macos", width: 600, height: 600 });
  await app.waitFor("id:measure:add", { timeout: 150000 });
  const session = await App.session();
  const capture = await captured(app, session, () => session.start());
  const viewState = await session.viewState();
  await session.clearCursors();
  await session.clearMeasurePoint();
  await app.waitUntil(() => app.count("id:measure:card") === 0, { timeout: 5000 });
  expect(app.count("id:measure-readout")).toBe(0);
  const rate = capture().sampleRate;
  // One cursor is no distance yet.
  await session.addCursor(1000);
  await app.waitFor("C1");
  expect(app.count("id:measure-readout")).toBe(0);
  await session.addCursor(3000);
  const delta = cursorDeltas(viewState().cursors, rate)[0];
  await app.waitFor("id:measure-readout", { timeout: 5000 });
  expect(app.accessibility("label:Measurements")).not.toBeNull();
  await app.waitFor(`Δ ${formatTime(delta.seconds!)} · 12.5 kHz`, { timeout: 5000 });
  await app.waitFor("(2000 samples)", { timeout: 5000 });
  await app.press("label:Measure pulse at cursor 1");
  await app.waitFor("id:measure:card");
  const ms = await session.measurements();
  for (const r of pulseRows(ms)) await app.waitFor(`${r.label} ${r.text}`, { timeout: 5000 });
  await app.press("id:measure:clear-point");
  await session.clearCursors();
  await app.waitUntil(() => app.count("id:measure-readout") === 0, { timeout: 5000 });
}, 180000);
test("a cursor added with the panel's button is the active one: F4 from it finds the next", async () => {
  const app = await shell();
  const { session, viewState } = await ready(app);
  await session.showRegion(0, 500);
  await app.press("id:measure:add");
  await app.waitUntil(() => viewState().cursors.length === 1, { timeout: 5000 });
  const added = viewState().cursors[0];
  await session.addCursor(added.sample + 20000);
  await app.waitUntil(() => viewState().cursors.length === 2, { timeout: 5000 });
  await app.keyboard.press("f4");
  await app.waitUntil(
    () => {
      const v = viewState();
      return v.offsetSamples <= added.sample + 20000 && added.sample + 20000 <= v.offsetSamples + v.samplesPerPixel * v.width;
    },
    { timeout: 5000 },
  );
  await session.clearCursors();
  await session.zoomFit(false);
}, 180000);
test("times count from the trigger: negative before it, typed times come back with the origin", () => {
  // A trigger at sample 1000 of a 1 MHz capture.
  expect(formatAt(1000, 1e6, 1000)).toBe("0 s");
  expect(formatAt(500, 1e6, 1000)).toBe("−500 µs");
  expect(formatAt(3000, 1e6, 1000)).toBe("2 ms");
  expect(formatAt(500, 0, 1000)).toBe("-500 samples");
  expect(formatAt(500, 1e6)).toBe("500 µs");
  expect(parseTime("−500 µs", 1e6, "", 1000)).toBe(500);
  expect(parseTime("-500us", 1e6, "", 1000)).toBe(500);
  expect(parseTime("2 ms", 1e6, "", 1000)).toBe(3000);
  expect(parseTime("-2 ms", 1e6, "", 1000)).toBeNull();
  expect(parseTime("-1 µs", 1e6)).toBeNull();
  // The distance between two cursors does not depend on the origin.
  const [d] = cursorDeltas([{ key: 1, sample: 1000 }, { key: 2, sample: 3000 }] as never, 1e6);
  expect(Math.abs(d.seconds! - 2e-3)).toBeLessThan(1e-12);
});
test("the time origin control follows the trigger: disabled and reading as the start without one", async () => {
  const app = await shell();
  const { session, capture, viewState } = await ready(app);
  const rate = capture().sampleRate;
  await app.waitFor("id:measure:origin");
  const trigger = viewState().triggerSample;
  if (trigger == null) {
    expect(app.accessibility("id:measure:origin")?.disabled).toBe(true);
    await app.waitFor("This capture has no trigger: times count from the capture start.");
    // The times stay on the capture start.
    const a = await session.addCursor(1000);
    await app.waitUntil(() => app.value(`id:cursor-time:${a}`) === formatAt(1000, rate), { timeout: 5000 });
    expect(app.count("id:measure-readout:origin")).toBe(0);
    await session.clearCursors();
  } else {
    expect(app.accessibility("id:measure:origin")?.disabled).toBeFalsy();
    const a = await session.addCursor(Math.round(trigger) + 1000);
    await app.press("id:measure:origin");
    await app.press("Trigger");
    await app.waitUntil(() => app.value(`id:cursor-time:${a}`) === formatAt(trigger + 1000, rate, trigger), { timeout: 5000 });
    await app.press("id:measure:origin");
    await app.press("Capture start");
    await app.waitUntil(() => app.value(`id:cursor-time:${a}`) === formatAt(trigger + 1000, rate), { timeout: 5000 });
    await session.clearCursors();
  }
}, 180000);
test("edge rows read rising, falling and total, and a dash when not counted", () => {
  expect(edgeRows({ valid: true, rising: 3, falling: 2, total: 5 }).map((r) => `${r.label} ${r.text}`)).toEqual(["Rising 3", "Falling 2", "Total 5"]);
  expect(edgeRows({ valid: false, rising: 0, falling: 0, total: 0 }).map((r) => r.text)).toEqual(["—", "—", "—"]);
  expect(edgeRows(null).map((r) => r.text)).toEqual(["—", "—", "—"]);
});
test("the Edges card counts the edges between two cursors on the chosen channel", async () => {
  const app = await shell();
  const { session, capture, viewState } = await ready(app);
  const traces = await session.traces();
  const last = capture().samples - 1;
  await app.waitFor(`Add two cursors to count the edges between them on the channel above.`);
  expect(app.count("id:measure:edges-card")).toBe(0);
  // Cursors added in the reverse order count the same range.
  const b = await session.addCursor(last - 100);
  const a = await session.addCursor(100);
  await app.waitUntil(() => viewState().cursors.length === 2, { timeout: 5000 });
  await app.waitFor("id:measure:edges-card", { timeout: 5000 });
  const check = async (channel: number) => {
    const want = await session.countEdges(channel, 100, last - 100);
    expect(want.valid).toBe(true);
    expect(want.total).toBe(want.rising + want.falling);
    for (const r of edgeRows(want)) {
      await app.waitUntil(() => app.texts().includes(r.text) && app.count(`id:measure:edges-${r.kind}`) === 1, { timeout: 5000 });
    }
    return want;
  };
  const first = await check(traces()[0].index);
  expect(first.total).toBeGreaterThan(0);
  await app.press("id:measure:edges-channel");
  await app.press(`role:option[${traces()[1].name}]`);
  await app.waitFor(`id:measure:edges-card`);
  await check(traces()[1].index);
  // The same range, reversed, counts the same; a one-sample range counts at most one edge.
  expect(await session.countEdges(traces()[0].index, last - 100, 100)).toEqual(first);
  expect((await session.countEdges(traces()[0].index, 5, 5)).total).toBe(0);
  await session.removeCursor(a);
  await session.removeCursor(b);
  await app.waitFor(`Add two cursors to count the edges between them on the channel above.`, { timeout: 5000 });
}, 180000);
