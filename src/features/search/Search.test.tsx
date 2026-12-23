// The Search panel on the demo device's captured data. The core is one per
// process: tests run in order and put back what they change (the pattern
// the demo generates, the collect mode, the view).
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";
import { jumpTo } from "./jump";

type Shell = Awaited<ReturnType<typeof open>>;
type Session = Awaited<ReturnType<typeof App.session>>;
const shell = () => open("../../../App.tsx", { platform: "macos", width: 1280, height: 1000 });

/** The demo channel with edges in the protocol pattern (the list is checked against the core's answer). */
const CHANNEL = 1;
const either = `${"X".repeat(CHANNEL)}C`;

const ready = async (app: Shell) => {
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  await app.waitUntil(() => app.accessibility("label:Sample rate")?.disabled === false, { timeout: 10000 });
  const config = await session.sampleConfig();
  if (config().workMode !== "logic") {
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
  }
  return { session, capture: await session.capture(), view: await session.viewState() };
};

const openSearch = async (app: Shell) => {
  await app.press("role:tab[Search]");
  await app.waitUntil(() => app.accessibility("role:tab[Search]")?.selected === true);
  await app.waitFor("id:search:panel");
};

const captured = async (app: Shell, session: Session) => {
  const capture = await session.capture();
  await session.setDemoPattern("protocol");
  await session.start(false);
  await app.waitUntil(() => capture().samples > 0 && capture().state === "stopped", { timeout: 30000 });
};

const setCondition = async (app: Shell, channel: number, title: string) => {
  await app.press(`label:Search condition of channel ${channel}`);
  await app.press(`role:option[${title}]`);
};

/** Whether `sample` is inside the waveform's view. */
const inView = (view: { offsetSamples: number; samplesPerPixel: number; width: number }, sample: number) =>
  sample >= view.offsetSamples - 1 && sample <= view.offsetSamples + view.width * view.samplesPerPixel + 1;

test("the jump keeps a close zoom, zooms in from far out and centers the hit", () => {
  const view = { width: 1000, samplesPerPixel: 10 } as Parameters<typeof jumpTo>[1];
  // Close enough: the zoom stays (10 samples per pixel at 1 MHz).
  expect(jumpTo(50000, view, 1e6)).toEqual({ scale: 10 / 1e6, offset: 50000 / 10 - 500 });
  // Far out: about 5 samples per pixel.
  const far = { width: 1000, samplesPerPixel: 4000 } as Parameters<typeof jumpTo>[1];
  expect(jumpTo(50000, far, 1e6)).toEqual({ scale: 5 / 1e6, offset: 50000 / 5 - 500 });
  // Without a width or a rate there is nothing to compute.
  expect(jumpTo(1, { width: 0, samplesPerPixel: 1 } as Parameters<typeof jumpTo>[1], 1e6)).toBeNull();
  expect(jumpTo(1, view, 0)).toBeNull();
  expect(jumpTo(1, undefined, 1e6)).toBeNull();
});

test("without data the panel says so and its controls are off", async () => {
  const app = await shell();
  const { capture } = await ready(app);
  await openSearch(app);
  expect(capture().haveData).toBe(false);
  await app.waitFor("Capture or open data to search it.");
  expect(app.accessibility("id:search:next")?.disabled).toBe(true);
  expect(app.accessibility("id:search:previous")?.disabled).toBe(true);
  expect(app.accessibility("id:search:all")?.disabled).toBe(true);
  await app.waitFor("No results");
}, 180000);

test("a channel list with a condition each; the count and Clear follow the conditions", async () => {
  const app = await shell();
  const { session, capture } = await ready(app);
  await captured(app, session);
  await openSearch(app);
  expect(capture().haveData).toBe(true);
  expect(app.count(`id:search:channel:${CHANNEL}`)).toBe(1);
  expect(app.count("label:Search condition of channel 15")).toBe(1);
  await app.waitFor("None set");
  // Nothing to search for yet.
  expect(app.accessibility("id:search:next")?.disabled).toBe(true);
  expect(app.accessibility("id:search:clear")?.disabled).toBe(true);
  await setCondition(app, CHANNEL, "Either edge");
  await app.waitFor("1 set");
  await setCondition(app, 3, "High");
  await app.waitFor("2 set");
  expect(app.accessibility("id:search:next")?.disabled).not.toBe(true);
  expect(app.accessibility("id:search:previous")?.disabled).not.toBe(true);
  expect(app.accessibility("id:search:all")?.disabled).not.toBe(true);
  await app.press("id:search:clear");
  await app.waitFor("None set");
  expect(app.accessibility("id:search:next")?.disabled).toBe(true);
}, 180000);

test("Next and Previous walk the matches and move the waveform's view to each", async () => {
  const app = await shell();
  const { session, view } = await ready(app);
  await captured(app, session);
  await openSearch(app);
  await setCondition(app, CHANNEL, "Either edge");
  const all = await session.searchAll(either, 100000);
  expect(all.hits.length).toBeGreaterThan(5);
  await session.zoomFit(false);
  await app.waitUntil(() => view().samplesPerPixel > 0, { timeout: 5000 });
  const fit = view().samplesPerPixel;
  // From the left edge of the view: the first match.
  await app.press("id:search:next");
  await app.waitUntil(() => view().samplesPerPixel < fit, { timeout: 5000 });
  await app.waitUntil(() => inView(view(), all.hits[0]!), { timeout: 5000 });
  // Zoomed in from far out: about 5 samples per pixel.
  expect(Math.abs(view().samplesPerPixel - 5)).toBeLessThan(0.01);
  // The hit is in the middle of the view.
  const middle = view().offsetSamples + (view().width * view().samplesPerPixel) / 2;
  expect(Math.abs(middle - all.hits[0]!)).toBeLessThan(view().samplesPerPixel * 2);
  await app.press("id:search:next");
  await app.waitUntil(() => Math.abs(view().offsetSamples + (view().width * view().samplesPerPixel) / 2 - all.hits[1]!) < 20, {
    timeout: 5000,
  });
  await app.press("id:search:next");
  await app.waitUntil(() => Math.abs(view().offsetSamples + (view().width * view().samplesPerPixel) / 2 - all.hits[2]!) < 20, {
    timeout: 5000,
  });
  await app.press("id:search:previous");
  await app.waitUntil(() => Math.abs(view().offsetSamples + (view().width * view().samplesPerPixel) / 2 - all.hits[1]!) < 20, {
    timeout: 5000,
  });
  // The close zoom is kept.
  expect(Math.abs(view().samplesPerPixel - 5)).toBeLessThan(0.01);
  // Back to the first match, then there is no earlier one.
  await app.press("id:search:previous");
  await app.waitUntil(() => Math.abs(view().offsetSamples + (view().width * view().samplesPerPixel) / 2 - all.hits[0]!) < 20, {
    timeout: 5000,
  });
  await app.press("id:search:previous");
  await app.waitFor("No earlier match.");
  // A miss does not move the view.
  expect(inView(view(), all.hits[0]!)).toBe(true);
  await session.zoomFit(false);
}, 180000);

test("Next after the last match says there is none, and editing the pattern clears the note", async () => {
  const app = await shell();
  const { session, view } = await ready(app);
  await captured(app, session);
  await openSearch(app);
  await setCondition(app, CHANNEL, "Either edge");
  const all = await session.searchAll(either, 100000);
  const last = all.hits[all.hits.length - 1]!;
  await session.zoomFit(false);
  await app.press("id:search:all");
  await app.waitFor(`${all.hits.length} results`, { timeout: 10000 });
  // End selects the last row, and the view goes to its match.
  await app.press(`${all.hits[1]!} >> nth=0`);
  await app.keyboard.press("end");
  await app.waitUntil(() => Math.abs(view().offsetSamples + (view().width * view().samplesPerPixel) / 2 - last) < 20, {
    timeout: 5000,
  });
  await app.press("id:search:next");
  await app.waitFor("No later match.");
  expect(app.count("id:search:note")).toBe(1);
  await setCondition(app, CHANNEL, "Rising");
  await app.waitUntil(() => app.count("id:search:note") === 0, { timeout: 5000 });
  await session.zoomFit(false);
}, 180000);

test("Search all lists every match; a row moves the view to its match", async () => {
  const app = await shell();
  const { session, view } = await ready(app);
  await captured(app, session);
  await openSearch(app);
  await setCondition(app, CHANNEL, "Either edge");
  const all = await session.searchAll(either, 10000);
  await session.zoomFit(false);
  await app.press("id:search:all");
  await app.waitFor(`${all.hits.length} results`, { timeout: 10000 });
  expect(app.count("role:grid[Search results]")).toBe(1);
  expect(app.count("role:columnheader[Time]")).toBe(1);
  // PXTOOL jumps to the first result.
  await app.waitUntil(() => inView(view(), all.hits[0]!) && view().samplesPerPixel < 100, { timeout: 5000 });
  // A row of the list shows its match.
  const target = all.hits[3]!;
  await app.press(`${target} >> nth=0`);
  await app.waitUntil(() => Math.abs(view().offsetSamples + (view().width * view().samplesPerPixel) / 2 - target) < 20, {
    timeout: 5000,
  });
  // Next goes on from the row's match.
  await app.press("id:search:next");
  await app.waitUntil(
    () => Math.abs(view().offsetSamples + (view().width * view().samplesPerPixel) / 2 - all.hits[4]!) < 20,
    { timeout: 5000 },
  );
  // Another pattern forgets the list.
  await setCondition(app, CHANNEL, "Rising");
  await app.waitFor("Search All lists every match.");
  await app.waitFor("No results");
  await session.zoomFit(false);
}, 180000);

test("a pattern with no match says so, and the buttons work from the keyboard", async () => {
  const app = await shell();
  const { session, view } = await ready(app);
  await captured(app, session);
  await openSearch(app);
  // Two channels with a rising edge on the same sample: the first pair of the demo's channels that never has one.
  let pair: [number, number] | null = null;
  for (let a = 0; a < 8 && !pair; a++) {
    for (let b = a + 1; b < 8 && !pair; b++) {
      const p = "X".repeat(a) + "R" + "X".repeat(b - a - 1) + "R";
      if ((await session.searchAll(p, 1)).hits.length === 0) pair = [a, b];
    }
  }
  expect(pair).not.toBeNull();
  await setCondition(app, pair![0], "Rising");
  await setCondition(app, pair![1], "Rising");
  await app.press("id:search:all");
  await app.waitFor("No match.", { timeout: 10000 });
  await app.press("id:search:next");
  await app.waitFor("No later match.", { timeout: 10000 });
  // One channel's edges: the arrow keys walk the list, and each row moves the view.
  await app.press("id:search:clear");
  await setCondition(app, CHANNEL, "Either edge");
  const all = await session.searchAll(either, 100000);
  await session.zoomFit(false);
  await app.press("id:search:all");
  await app.waitFor(`${all.hits.length} results`, { timeout: 10000 });
  await app.waitUntil(() => inView(view(), all.hits[0]!) && view().samplesPerPixel < 100, { timeout: 5000 });
  await app.press(`${all.hits[2]!} >> nth=0`);
  await app.keyboard.press("down");
  await app.waitUntil(() => Math.abs(view().offsetSamples + (view().width * view().samplesPerPixel) / 2 - all.hits[3]!) < 20, {
    timeout: 5000,
  });
  await app.press("id:search:clear");
  await app.waitFor("None set");
  await session.zoomFit(false);
}, 180000);

test("while capturing the panel is off and says why", async () => {
  const app = await shell();
  const { session, capture } = await ready(app);
  await captured(app, session);
  await openSearch(app);
  await setCondition(app, CHANNEL, "Either edge");
  // Repeat mode keeps the demo capturing until it is stopped.
  await session.setCollectMode("repeat");
  await app.press("label:Start Capture");
  await app.waitFor("label:Stop Capture", { timeout: 10000 });
  await app.waitFor("Search is off while capturing.", { timeout: 10000 });
  expect(app.accessibility("id:search:next")?.disabled).toBe(true);
  expect(app.accessibility("id:search:all")?.disabled).toBe(true);
  // A new capture replaces the data: the pattern is kept, the answers are not.
  await app.press("label:Stop Capture");
  await app.waitUntil(() => capture().state === "stopped", { timeout: 20000 });
  await app.waitFor("1 set");
  await session.setCollectMode("single");
  await app.press("id:search:clear");
}, 180000);

test("the core refuses a bad pattern and a search without data", async () => {
  const app = await shell();
  const { session } = await ready(app);
  await captured(app, session);
  await expect(session.search(0, true, "")).rejects.toThrow();
  await expect(session.search(0, true, "XXXX")).rejects.toThrow();
  await expect(session.search(0, true, "Z")).rejects.toThrow();
  await expect(session.searchAll("R", 0)).rejects.toThrow();
  expect(await session.search(0, true, either)).not.toBeNull();
}, 180000);
test("Mod+G and Mod+Shift+G step through matches as Next and Previous do, and show the panel", async () => {
  const app = await shell();
  const { session, view } = await ready(app);
  await captured(app, session);
  await openSearch(app);
  await setCondition(app, CHANNEL, "Either edge");
  // From the whole capture, as the other tests: a view left by an earlier test may lie past this capture's end.
  await session.zoomFit(false);
  await app.waitUntil(() => view().samplesPerPixel > 0, { timeout: 5000 });
  // Hide the sidebar: Mod+G shows the Search panel again and steps there.
  await app.press("role:tab[Search]");
  await app.waitUntil(() => app.count("id:search:panel") === 0);
  const before = view().offsetSamples;
  await app.keyboard.press("mod+g");
  await app.waitFor("id:search:panel", { timeout: 5000 });
  await app.waitUntil(() => view().offsetSamples !== before, { timeout: 10000 });
  const first = (await session.search(0, true, either))!;
  expect(first).not.toBeNull();
  const second = (await session.search(first, true, either))!;
  await app.keyboard.press("mod+g");
  await app.waitUntil(() => inView(view(), second), { timeout: 10000 });
  await app.keyboard.press("mod+shift+g");
  await app.waitUntil(() => inView(view(), first), { timeout: 10000 });
  // Put the pattern back to none for the next tests.
  await setCondition(app, CHANNEL, "Any");
}, 180000);
