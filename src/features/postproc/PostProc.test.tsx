// The Filter panel on the demo device's captured data. The core is one per
// process: tests run in order and put back what they change (the filter,
// the pattern the demo generates).
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";
import { anySelected, canApply, changed, draftRows, statusText } from "./state";
type Shell = Awaited<ReturnType<typeof open>>;
type Session = Awaited<ReturnType<typeof App.session>>;
const shell = () => open("../../../App.tsx", { platform: "macos", width: 1280, height: 1100 });
/** The demo channel with edges in the protocol pattern. */
const CHANNEL = 1;
const rising = `${"X".repeat(CHANNEL)}R`;
const falling = `${"X".repeat(CHANNEL)}F`;
const ready = async (app: Shell) => {
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  await app.waitUntil(() => app.accessibility("label:Sample rate")?.disabled === false, { timeout: 10000 });
  const config = await session.sampleConfig();
  if (config().workMode !== "logic") {
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
  }
  return { session, capture: await session.capture(), filter: await session.glitchFilter() };
};
const openPanel = async (app: Shell) => {
  await app.press("role:tab[Filter]");
  await app.waitUntil(() => app.accessibility("role:tab[Filter]")?.selected === true);
  await app.waitFor("id:postproc:rows");
};
const captured = async (app: Shell, session: Session) => {
  const capture = await session.capture();
  await session.setDemoPattern("protocol");
  await session.start(false);
  await app.waitUntil(() => capture().samples > 0 && capture().state === "stopped", { timeout: 30000 });
};
const hits = async (session: Session, pattern: string) => (await session.searchAll(pattern, 100000)).hits;
test("the draft, the apply rule and the status text", () => {
  const row = (index: number, over: object = {}) => ({ index, invert: false, enabled: false, threshold: 3, mode: "both", ...over });
  const state = (over: object = {}) =>
    ({ channels: [row(0), row(1)], applied: false, regions: 0, block: "none", ...over }) as Parameters<typeof canApply>[0];
  // Edits lie over the core's settings.
  const rows = draftRows(state(), { 1: { invert: true } });
  expect(rows[0].invert).toBe(false);
  expect(rows[1].invert).toBe(true);
  expect(anySelected(draftRows(state(), {}))).toBe(false);
  expect(anySelected(rows)).toBe(true);
  // A removal switched on with a width counts, a width alone does not.
  expect(anySelected(draftRows(state(), { 0: { enabled: true } }))).toBe(true);
  expect(changed(rows, state())).toBe(true);
  expect(changed(draftRows(state(), {}), state())).toBe(false);
  // Apply: something selected, idle, with data.
  expect(canApply(state(), rows, false)).toBe(true);
  expect(canApply(state(), draftRows(state(), {}), false)).toBe(false);
  expect(canApply(state(), rows, true)).toBe(false);
  expect(canApply(state({ block: "noData" }), rows, false)).toBe(false);
  expect(canApply(undefined, [], false)).toBe(false);
  // An applied filter can be changed to nothing (which undoes it).
  const applied = state({ applied: true, channels: [row(0, { invert: true }), row(1)] });
  expect(canApply(applied, draftRows(applied, { 0: { invert: false } }), false)).toBe(true);
  expect(canApply(applied, draftRows(applied, {}), false)).toBe(true);
  // Status strings as PXTOOL's.
  expect(statusText(state(), false, "none")).toBe("Not applied");
  expect(statusText(state(), true, "none")).toBe("Applying…");
  expect(statusText(state({ block: "noData" }), false, "none")).toBe("No data");
  expect(statusText(state({ block: "capturing" }), false, "none")).toBe("Capture is running");
  expect(statusText(state({ block: "loop" }), false, "none")).toBe("Filter unavailable for loop captures");
  expect(statusText(state({ applied: true, regions: 5 }), false, "none")).toBe("Applied (5 regions flipped)");
  expect(statusText(state({ applied: true, regions: 1 }), false, "none")).toBe("Applied (1 region flipped)");
  expect(statusText(state(), false, "noGlitches")).toBe("No glitches found");
});
test("without data the panel lists the channels and Apply is off", async () => {
  const app = await shell();
  const { filter } = await ready(app);
  await openPanel(app);
  expect(filter().channels.length).toBe(16);
  expect(filter().block).toBe("noData");
  expect(app.count("id:postproc:row:0")).toBe(1);
  expect(app.count("id:postproc:row:15")).toBe(1);
  expect(app.texts()).toContain("No data");
  expect(app.accessibility("id:postproc:apply")?.disabled).toBe(true);
  expect(app.accessibility("id:postproc:clear")?.disabled).toBe(true);
  // The width and mode wait for the removal switch.
  expect(app.accessibility(`label:Glitch width of channel ${CHANNEL}`)?.disabled).toBe(true);
}, 180000);
test("invert swaps the edges, Apply and Clear change the data and put it back", async () => {
  const app = await shell();
  const { session, filter } = await ready(app);
  await captured(app, session);
  await openPanel(app);
  await app.waitUntil(() => filter().block === "none", { timeout: 10000 });
  // Nothing selected: Apply stays off.
  expect(app.accessibility("id:postproc:apply")?.disabled).toBe(true);
  const r0 = await hits(session, rising);
  const f0 = await hits(session, falling);
  expect(r0.length).toBeGreaterThan(2);
  try {
    await app.press(`label:Invert channel ${CHANNEL}`);
    await app.waitUntil(() => app.accessibility("id:postproc:apply")?.disabled === false, { timeout: 5000 });
    // The edit is a draft: the data has not changed.
    expect(filter().applied).toBe(false);
    expect(await hits(session, rising)).toEqual(r0);
    await app.press("id:postproc:apply");
    await app.waitUntil(() => filter().applied, { timeout: 20000 });
    await app.waitUntil(() => app.texts().some((t) => t.startsWith("Applied (")), { timeout: 5000 });
    expect(await hits(session, rising)).toEqual(f0);
    expect(await hits(session, falling)).toEqual(r0);
    expect(app.accessibility("id:postproc:clear")?.disabled).toBe(false);
    await app.press("id:postproc:clear");
    await app.waitUntil(() => !filter().applied, { timeout: 20000 });
    expect(await hits(session, rising)).toEqual(r0);
    expect(await hits(session, falling)).toEqual(f0);
    await app.waitFor("Not applied");
    expect(app.accessibility("id:postproc:clear")?.disabled).toBe(true);
  } finally {
    if (filter().applied) await session.clearGlitchFilter();
  }
}, 180000);
test("glitch removal takes a width and a mode, and Apply with nothing selected undoes it", async () => {
  const app = await shell();
  const { session, filter } = await ready(app);
  await captured(app, session);
  await openPanel(app);
  await app.waitUntil(() => filter().block === "none", { timeout: 10000 });
  try {
    await app.press(`label:Remove glitches on channel ${CHANNEL}`);
    await app.waitUntil(() => app.accessibility(`label:Glitch width of channel ${CHANNEL}`)?.disabled === false, { timeout: 5000 });
    await app.clear(`label:Glitch width of channel ${CHANNEL}`);
    await app.type(`label:Glitch width of channel ${CHANNEL}`, "9999");
    await app.press(`label:Glitch mode of channel ${CHANNEL}`);
    await app.press("role:option[High only]");
    await app.press("id:postproc:apply");
    await app.waitUntil(() => filter().channels[CHANNEL].enabled, { timeout: 20000 });
    expect(filter().channels[CHANNEL].threshold).toBe(9999);
    expect(filter().channels[CHANNEL].mode).toBe("high");
    // Switching it off and applying takes the filter out.
    if (filter().applied) {
      await app.press(`label:Remove glitches on channel ${CHANNEL}`);
      await app.waitUntil(() => app.accessibility("id:postproc:apply")?.disabled === false, { timeout: 5000 });
      await app.press("id:postproc:apply");
      await app.waitUntil(() => !filter().applied, { timeout: 20000 });
    }
  } finally {
    await session.clearGlitchFilter();
  }
}, 180000);
test("leaving logic mode turns the filter off", async () => {
  const app = await shell();
  const { session, filter } = await ready(app);
  await captured(app, session);
  await openPanel(app);
  await app.press(`label:Invert channel ${CHANNEL}`);
  await app.waitUntil(() => app.accessibility("id:postproc:apply")?.disabled === false, { timeout: 5000 });
  await session.setWorkMode("dso");
  try {
    await app.waitUntil(() => filter().block === "notLogic", { timeout: 10000 });
    // Without logic channels the panel says so, or Apply is off.
    await app.waitUntil(
      () => app.count("id:postproc:apply") === 0 || app.accessibility("id:postproc:apply")?.disabled === true,
      { timeout: 5000 },
    );
  } finally {
    await session.setWorkMode("logic");
    await app.waitUntil(() => filter().block !== "notLogic", { timeout: 10000 });
  }
}, 180000);
