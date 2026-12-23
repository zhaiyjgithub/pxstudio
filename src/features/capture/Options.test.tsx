// The Device panel's option controls, one per kind (a Select, a NumberInput,
// a Switch), on a stand-in option list (testing/OptionsFixture.tsx): the
// demo driver lists only a choice. Each control sets its option with a
// value of its kind; a locked option and every option while capturing are
// disabled.
import { expect, open, test } from "nsh/test";
const fixture = () => open("./testing/OptionsFixture.tsx", { platform: "macos", width: 400, height: 600 });
test("the panel shows one control per option kind", async () => {
  const app = await fixture();
  await app.waitFor("id:device:options");
  expect(app.accessibility("label:Max Height")?.role).toBe("combobox");
  expect(app.count("label:Threshold Level")).toBe(1);
  expect(app.accessibility("id:device-option:clock_edge")?.role).toBe("switch");
  // A locked option shows its value and cannot change.
  expect(app.accessibility("id:device-option:rle")?.disabled).toBe(true);
});
test("a number option is typed in the Device panel", async () => {
  const app = await fixture();
  await app.waitFor("label:Threshold Level");
  await app.clear("label:Threshold Level");
  await app.type("label:Threshold Level", "3.3");
  await app.waitFor('Last: vth {"numberValue":3.3}', { timeout: 5000 });
});
test("a bool option is switched in the Device panel", async () => {
  const app = await fixture();
  await app.waitFor("label:Using Clock Negedge");
  await app.press("label:Using Clock Negedge");
  await app.waitFor('Last: clock_edge {"boolValue":true}', { timeout: 5000 });
  expect(app.accessibility("id:device-option:clock_edge")?.checked).toBe("true");
  await app.press("label:Using Clock Negedge");
  await app.waitFor('Last: clock_edge {"boolValue":false}', { timeout: 5000 });
});
test("a choice option is chosen in the Device panel", async () => {
  const app = await fixture();
  await app.press("id:device-option:max_height");
  await app.press("role:option[2X]");
  await app.waitFor('Last: max_height {"choiceValue":"2X"}', { timeout: 5000 });
});
test("the option controls lock while capturing", async () => {
  const app = await fixture();
  await app.waitFor("id:device:options");
  await app.press("set running");
  await app.waitUntil(() => app.accessibility("label:Using Clock Negedge")?.disabled === true, { timeout: 5000 });
  expect(app.accessibility("label:Threshold Level")?.disabled).toBe(true);
  expect(app.accessibility("id:device-option:max_height")?.disabled).toBe(true);
  await app.press("set idle");
  await app.waitUntil(() => app.accessibility("label:Using Clock Negedge")?.disabled === false, { timeout: 5000 });
});
