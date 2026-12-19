// Select: a combobox named by its label with its value; choosing an item
// reports it; a disabled item cannot be chosen.
import { expect, open, test } from "nsh/test";
const fixture = () => open("./testing/Fixture.tsx", { platform: "macos", width: 600, height: 400, storage: { fixture: "select" } });
test("the select is a combobox named by its label, showing its value", async () => {
  const app = await fixture();
  await app.waitFor("label:Rate");
  expect(app.accessibility("label:Rate")?.role).toBe("combobox");
  await app.waitFor("Beta");
});
test("choosing an item reports its value", async () => {
  const app = await fixture();
  await app.press("label:Rate");
  await app.press("role:option[Alpha]");
  await app.waitFor("Value: a");
});
test("a disabled item is not chosen", async () => {
  const app = await fixture();
  await app.press("label:Rate");
  expect(app.accessibility("role:option[Gamma]")?.disabled).toBe(true);
  await app.press("role:option[Gamma]").catch(() => undefined);
  expect(app.texts()).toContain("Value: b");
});
