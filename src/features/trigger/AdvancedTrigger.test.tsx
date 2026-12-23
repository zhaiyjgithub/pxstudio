// The Advanced and Serial trigger forms, on a device that has them
// (testing/TriggerFixture.tsx): PXTOOL's demo offers the simple trigger
// only. Each edit reaches the session as the LogicTrigger it sets.
import { expect, open, test } from "nsh/test";
import type { LogicTrigger } from "pxstudio-core";
type Fixture = Awaited<ReturnType<typeof open>>;
const fixture = () => open("./testing/TriggerFixture.tsx", { platform: "macos", width: 420, height: 760 });
// What the fixture's session holds.
const logic = (app: Fixture): LogicTrigger =>
  JSON.parse(app.texts().find((t) => t.startsWith("Logic: "))!.slice("Logic: ".length)) as LogicTrigger;
test("the advanced trigger: stages are added, edited and removed", async () => {
  const app = await fixture();
  await app.waitFor("id:trigger:panel");
  const trigger = () => ({ logic: logic(app) });
  await app.press("role:tab[Advanced]");
  await app.waitUntil(() => trigger().logic.mode === "advanced", { timeout: 5000 });
  await app.waitFor("id:trigger:stage:0");
  expect(app.accessibility("label:Remove stage 1")?.disabled).toBe(true);
  await app.press("id:trigger:add-stage");
  await app.waitUntil(() => trigger().logic.stages.length === 2, { timeout: 5000 });
  await app.waitFor("id:trigger:stage:1");
  // A pattern: channel 0 first, shorter ones padded with X.
  await app.clear("label:Stage 1 pattern A");
  await app.type("label:Stage 1 pattern A", "1r");
  await app.waitUntil(() => trigger().logic.stages[0].value0.startsWith("1RXX"), { timeout: 5000 });
  // An invalid symbol is said and not applied.
  await app.type("label:Stage 1 pattern A", "z");
  await app.waitFor("Use 0, 1, X, R, F or C, one per channel.");
  expect(trigger().logic.stages[0].value0.startsWith("1RXX")).toBe(true);
  await app.press("label:Stage 1 pattern A must not match");
  await app.waitUntil(() => trigger().logic.stages[0].inv0 === true, { timeout: 5000 });
  await app.press("label:Stage 2 combination");
  await app.press("role:option[Or]");
  await app.waitUntil(() => trigger().logic.stages[1].logic === "or", { timeout: 5000 });
  await app.clear("label:Stage 2 count");
  await app.type("label:Stage 2 count", "7");
  await app.waitUntil(() => trigger().logic.stages[1].count === 7, { timeout: 5000 });
  await app.press("label:Stage 2 contiguous");
  await app.waitUntil(() => trigger().logic.stages[1].contiguous === true, { timeout: 5000 });
  await app.press("label:Remove stage 2");
  await app.waitUntil(() => trigger().logic.stages.length === 1, { timeout: 5000 });
  await app.press("role:tab[Simple]");
  await app.waitUntil(() => trigger().logic.mode === "simple", { timeout: 5000 });
});
test("the serial trigger: flags, data channel, value and bits", async () => {
  const app = await fixture();
  await app.waitFor("id:trigger:panel");
  const trigger = () => ({ logic: logic(app) });
  await app.press("role:tab[Serial]");
  await app.waitUntil(() => trigger().logic.mode === "serial", { timeout: 5000 });
  await app.clear("label:Start flag");
  await app.type("label:Start flag", "F");
  await app.waitUntil(() => trigger().logic.serial.start.startsWith("FX"), { timeout: 5000 });
  await app.clear("label:Clock flag");
  await app.type("label:Clock flag", "XR");
  await app.waitUntil(() => trigger().logic.serial.clock.startsWith("XRX"), { timeout: 5000 });
  await app.press("label:Data channel");
  await app.press("role:option >> nth=2");
  await app.waitUntil(() => trigger().logic.serial.dataChannel === 2, { timeout: 5000 });
  await app.clear("label:Data bits");
  await app.type("label:Data bits", "12");
  await app.waitUntil(() => trigger().logic.serial.bits === 12, { timeout: 5000 });
});
test("the advanced trigger: pattern B, Not B and the stage's second pattern reach the core", async () => {
  const app = await fixture();
  await app.waitFor("id:trigger:panel");
  const trigger = () => ({ logic: logic(app) });
  await app.press("role:tab[Advanced]");
  await app.waitUntil(() => trigger().logic.mode === "advanced", { timeout: 5000 });
  await app.clear("label:Stage 1 pattern B");
  await app.type("label:Stage 1 pattern B", "x0f");
  await app.waitUntil(() => trigger().logic.stages[0].value1.startsWith("X0F"), { timeout: 5000 });
  await app.press("label:Stage 1 pattern B must not match");
  await app.waitUntil(() => trigger().logic.stages[0].inv1 === true, { timeout: 5000 });
  await app.press("label:Stage 1 pattern B must not match");
  await app.waitUntil(() => trigger().logic.stages[0].inv1 === false, { timeout: 5000 });
  // The legend explains the symbols once.
  await app.waitFor("0 low · 1 high · X any · R rising · F falling · C either edge");
  await app.press("role:tab[Simple]");
  await app.waitUntil(() => trigger().logic.mode === "simple", { timeout: 5000 });
});
test("the serial trigger: stop flag and data value reach the core", async () => {
  const app = await fixture();
  await app.waitFor("id:trigger:panel");
  const trigger = () => ({ logic: logic(app) });
  await app.press("role:tab[Serial]");
  await app.waitUntil(() => trigger().logic.mode === "serial", { timeout: 5000 });
  await app.clear("label:Stop flag");
  await app.type("label:Stop flag", "XXR");
  await app.waitUntil(() => trigger().logic.serial.stop.startsWith("XXR"), { timeout: 5000 });
  await app.clear("label:Data value");
  await app.type("label:Data value", "10");
  await app.waitUntil(() => trigger().logic.serial.data.startsWith("10"), { timeout: 5000 });
});
test("the serial trigger's data value can be typed as hex", async () => {
  const app = await fixture();
  await app.waitFor("id:trigger:panel");
  const trigger = () => ({ logic: logic(app) });
  await app.press("role:tab[Serial]");
  await app.waitUntil(() => trigger().logic.mode === "serial", { timeout: 5000 });
  await app.type("label:Data hex", "A5");
  await app.waitUntil(() => trigger().logic.serial.data.endsWith("10100101"), { timeout: 5000 });
  // A hex that does not fit says why and changes nothing.
  await app.clear("label:Data hex");
  await app.type("label:Data hex", "zz");
  await app.waitFor("Use hex digits 0-9 and A-F.");
  expect(trigger().logic.serial.data.endsWith("10100101")).toBe(true);
  // A pattern typed in the Data value field is still taken.
  await app.clear("label:Data value");
  await app.type("label:Data value", "1X");
  await app.waitUntil(() => trigger().logic.serial.data.startsWith("1X"), { timeout: 5000 });
});
