// The edge arrows over the waveform: hovering a logic lane of a stopped
// capture shows them; Next moves the search marker to the channel's next
// edge, again to the one after it, and Previous back.
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";
import { edgePattern, edgeScroll, edgeStarts } from "./EdgeNav";
const shell = () => open("../../../App.tsx", { platform: "macos", width: 1280, height: 1000 });
const view = { width: 1000, scale: 1e-6, offset: 0, samplesPerPixel: 10, offsetSamples: 5000, maxScale: 1, cursors: [], yCursors: [] };

test("where a step starts and when the view scrolls", () => {
  expect(edgePattern(0)).toBe("C");
  expect(edgePattern(3)).toBe("XXXC");
  // No marker: Next from the left side, Previous from the right one, one sample out.
  expect(edgeStarts(view, null)).toEqual({ prev: 15001, next: 4999 });
  expect(edgeStarts(view, 7000)).toEqual({ prev: 7000, next: 7000 });
  // Well inside: no scroll. Near a side: a quarter in going forward, three quarters going back.
  expect(edgeScroll(view, 10000, true)).toBeNull();
  expect(edgeScroll(view, 14950, true)).toBe(1495 - 250);
  expect(edgeScroll(view, 5050, false)).toBe(505 - 750);
});

test("the arrows step the search marker from edge to edge on the hovered lane", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  await app.waitFor("id:waveform", { timeout: 150000 });
  const session = await App.session();
  const capture = await session.capture();
  await app.waitUntil(() => app.accessibility("label:Sample rate")?.disabled === false, { timeout: 10000 });
  const config = await session.sampleConfig();
  if (config().workMode !== "logic") {
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
  }
  await session.setDemoPattern("protocol");
  await session.start(false);
  await app.waitUntil(() => capture().samples > 0 && capture().state === "stopped", { timeout: 30000 });
  await session.zoomFit();

  await app.hover("id:waveform");
  await app.waitFor("id:edge-nav:next", { timeout: 5000 });
  const label = app.accessibility("id:edge-nav:next")?.label ?? "";
  const channel = Number(/channel (\d+)/.exec(label)?.[1]);
  expect(Number.isInteger(channel)).toBe(true);
  const all = await session.searchAll(edgePattern(channel), 100000);
  expect(all.hits.length).toBeGreaterThan(2);

  // Fitted, no marker: Next is the first edge, then the one after it.
  await app.waitUntil(() => app.accessibility("id:edge-nav:next")?.disabled === false, { timeout: 5000 });
  await app.press("id:edge-nav:next");
  await app.waitUntil(() => app.accessibility("id:waveform")?.value === `Search hit at sample ${all.hits[0]}`, { timeout: 5000 });
  await app.press("id:edge-nav:next");
  await app.waitUntil(() => app.accessibility("id:waveform")?.value === `Search hit at sample ${all.hits[1]}`, { timeout: 5000 });
  // Previous goes back; before the first edge there is none.
  await app.press("id:edge-nav:previous");
  await app.waitUntil(() => app.accessibility("id:waveform")?.value === `Search hit at sample ${all.hits[0]}`, { timeout: 5000 });
  await app.waitUntil(() => app.accessibility("id:edge-nav:previous")?.disabled === true, { timeout: 5000 });

  // A new capture ends the marker (it was on the old data), and stays ended once it stops.
  await session.start(false);
  await app.waitUntil(() => capture().state !== "stopped", { timeout: 10000 }).catch(() => {});
  await app.waitUntil(() => capture().state === "stopped", { timeout: 30000 });
  await app.wait(500);
  expect(app.accessibility("id:waveform")?.value ?? null).toBeNull();
}, 180000);
