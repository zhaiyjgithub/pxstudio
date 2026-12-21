// The search hit in the waveform: Find Next gives the waveform its marker
// (its accessibility value names the sample); a new capture takes it away.
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";

const shell = () => open("../../../App.tsx", { platform: "macos", width: 1280, height: 1000 });

test("the search hit is the waveform's marker, and a new capture clears it", async () => {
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
  // No search yet: no marker.
  expect(app.accessibility("id:waveform")?.value ?? null).toBeNull();
  await app.press("role:tab[Search]");
  await app.waitFor("id:search:panel");
  await app.press("label:Search condition of channel 1");
  await app.press("role:option[Either edge]");
  const all = await session.searchAll("XC", 100000);
  expect(all.hits.length).toBeGreaterThan(0);
  await app.press("id:search:next");
  await app.waitUntil(() => app.accessibility("id:waveform")?.value === `Search hit at sample ${all.hits[0]}`, { timeout: 5000 });
  // A running capture ends the search, so the marker goes.
  await session.start(false);
  await app.waitUntil(() => app.accessibility("id:waveform")?.value == null, { timeout: 10000 });
  await app.waitUntil(() => capture().state === "stopped", { timeout: 30000 });
}, 180000);
