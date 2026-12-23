// The run buttons' looks through a capture, on a capture state the fixture
// sets: primary Start, a busy Starting that still stops, destructive Stop, a
// busy disabled Stopping, secondary Instant (Single in DSO, none in analog)
// that turns into the Stop of its own capture while Start waits.
import { expect, open, test } from "nsh/test";
const fixture = () => open("./testing/ButtonsFixture.tsx", { platform: "macos", width: 900, height: 400 });
type Fixture = Awaited<ReturnType<typeof fixture>>;
const bg = (app: Fixture, id: string) => app.viewStyle(`id:capture:${id}`)?.backgroundColor;
const node = (app: Fixture, id: string) => app.accessibility(`id:capture:${id}`)!;
test("Start, Starting, Stop and Stopping each look like what they do", async () => {
  const app = await fixture();
  await app.waitFor("label:Start Capture");
  const primary = bg(app, "start");
  const secondary = bg(app, "instant");
  expect(primary).toBeDefined();
  expect(secondary).toBeDefined();
  expect(secondary).not.toBe(primary);
  expect(app.texts()).toContain("Start");
  expect(app.texts()).toContain("Instant");
  await app.press("set starting");
  await app.waitFor("label:Stop Capture");
  expect(node(app, "start").busy).toBe(true);
  expect(node(app, "start").disabled).toBe(false);
  expect(app.texts()).toContain("Starting…");
  const destructive = bg(app, "start");
  expect(destructive).not.toBe(primary);
  // A normal capture runs: Instant waits.
  expect(node(app, "instant").disabled).toBe(true);
  await app.press("set recording");
  await app.waitUntil(() => app.texts().includes("Stop"));
  expect(node(app, "start").busy).toBe(false);
  expect(bg(app, "start")).toBe(destructive);
  await app.press("label:Stop Capture");
  await app.waitFor("Last: toggle");
  await app.press("set stopping");
  await app.waitFor("Stopping…");
  // Disabled while it stops (nsh-shadcn's disabled Button reports no busy state; its text says it).
  expect(node(app, "start").disabled).toBe(true);
  expect(bg(app, "start")).toBe(destructive);
  await app.press("set idle");
  await app.waitFor("label:Start Capture");
  expect(bg(app, "start")).toBe(primary);
  expect(node(app, "start").busy).toBe(false);
});
test("Instant reads Single in DSO, is left out in analog and stops its own capture", async () => {
  const app = await fixture();
  await app.waitFor("label:Instant Capture");
  const secondary = bg(app, "instant");
  await app.press("set instant");
  await app.waitFor("label:Stop Instant Capture");
  expect(bg(app, "instant")).not.toBe(secondary);
  expect(node(app, "instant").disabled).toBe(false);
  // Start waits while the instant capture runs, and still names Start.
  expect(node(app, "start").disabled).toBe(true);
  expect(app.accessibility("label:Start Capture")).not.toBeNull();
  await app.press("label:Stop Instant Capture");
  await app.waitFor("Last: instant");
  await app.press("set idle");
  await app.press("set dso");
  await app.waitFor("label:Single Capture");
  expect(app.texts()).toContain("Single");
  await app.press("set analog");
  await app.waitUntil(() => app.count("id:capture:instant") === 0);
});
