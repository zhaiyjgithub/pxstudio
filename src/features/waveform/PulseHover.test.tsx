// The hover pulse measure: resting the mouse on a logic lane of a stopped
// capture shows a card with the pulse's width, period, frequency and duty
// (PXTOOL's hover measure), without setting the measure point.
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";
import { cardPosition, pulseMeasurements } from "./PulseHover";
const shell = () => open("../../../App.tsx", { platform: "macos", width: 1280, height: 1000 });
test("the readings and where the card goes", () => {
  const ms = pulseMeasurements({ valid: true, periodValid: false, start: 10, mid: 20, end: 0, width: 1e-5, period: 0, frequency: 0, duty: 0 });
  expect(ms.map((m) => [m.kind, m.valid])).toEqual([
    ["width", true],
    ["period", false],
    ["frequency", false],
    ["duty", false],
  ]);
  // Right of and below the pointer; flipped at the right and bottom sides.
  expect(cardPosition(100, 100, 1000, 600)).toEqual({ left: 112, top: 112 });
  expect(cardPosition(950, 550, 1000, 600)).toEqual({ left: 950 - 12 - 176, top: 550 - 12 - 92 });
});
test("hovering a logic lane shows the pulse under the pointer", async () => {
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
  // Random data: every channel toggles all through the capture, so the pointer rests on a pulse.
  await session.setDemoPattern("random");
  await session.start(false);
  await app.waitUntil(() => capture().samples > 0 && capture().state === "stopped", { timeout: 30000 });
  await session.zoomFit();
  await app.hover("id:waveform");
  await app.waitFor("id:pulse-card", { timeout: 5000 });
  expect(app.accessibility("id:pulse-card")?.label ?? "").toMatch(/^Pulse on channel \d+$/);
  // Its four readings; the hover sets no measure point.
  for (const kind of ["width", "period", "frequency", "duty"]) expect(app.count(`id:pulse-card:${kind}`)).toBe(1);
  expect((await session.measurements()).length).toBe(0);
  // PXTOOL's "Enable floating measurement" (the Measure panel's switch) off: no card; on again: back.
  await app.press("role:tab[Measure]");
  await app.waitFor("id:measure:hover", { timeout: 5000 });
  await app.press("id:measure:hover");
  await app.hover("id:waveform");
  await app.wait(500);
  expect(app.shows("id:pulse-card")).toBe(false);
  await app.press("id:measure:hover");
  await app.hover("id:waveform");
  await app.waitFor("id:pulse-card", { timeout: 5000 });
}, 180000);
