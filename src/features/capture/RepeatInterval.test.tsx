// The repeat interval popover without a device: OK applies the value (clamped
// to 0.1 to 10 s), Cancel and Escape leave it.
import { expect, open, test } from "nsh/test";
import { clampInterval } from "./RepeatInterval";
const fixture = () => open("./testing/IntervalFixture.tsx", { platform: "macos", width: 600, height: 400 });
test("the interval is clamped to 0.1 to 10 s in 0.1 s steps", () => {
  expect(clampInterval(0, 1)).toBe(0.1);
  expect(clampInterval(11, 1)).toBe(10);
  expect(clampInterval(2.34, 1)).toBe(2.3);
  expect(clampInterval(null, 1.5)).toBe(1.5);
  expect(clampInterval(Number.NaN, 1.5)).toBe(1.5);
});
test("OK applies the typed interval", async () => {
  const app = await fixture();
  await app.press("id:capture:interval");
  await app.waitFor("label:Repeat interval (s)");
  await app.clear("label:Repeat interval (s)");
  await app.type("label:Repeat interval (s)", "2.5");
  await app.press("id:capture:interval-ok");
  await app.waitFor("Interval: 2.5");
  await app.waitFor("Last: applied 2.5");
  await app.waitUntil(() => app.count("label:Repeat interval (s)") === 0, { timeout: 3000 });
});
test("Cancel leaves the interval", async () => {
  const app = await fixture();
  await app.press("id:capture:interval");
  await app.waitFor("label:Repeat interval (s)");
  await app.press("id:capture:interval-cancel");
  await app.waitFor("Last: closed");
  expect(app.texts()).toContain("Interval: 1");
});
