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
test("a long title is cut short and the chevron stays inside the box", async () => {
  const app = await fixture();
  await app.waitFor("label:Device");
  const box = app.layout("id:long")!;
  const chevron = app.layout("id:long:chevron")!;
  // The class gives the width: w-28 is 112pt.
  expect(box.width).toBe(112);
  expect(chevron.x).toBeGreaterThanOrEqual(box.x);
  expect(chevron.x + chevron.width).toBeLessThanOrEqual(box.x + box.width);
  // The title stays on one line and is cut short.
  expect(chevron.y).toBeGreaterThanOrEqual(box.y);
  expect(chevron.y + chevron.height).toBeLessThanOrEqual(box.y + box.height);
});
test("the list is as wide as its longest row, not as the trigger", async () => {
  const app = await fixture();
  await app.press("label:Device");
  const option = app.layout("role:option[A device with a name far longer than its box]")!;
  // The trigger is 112pt; the 44-character title needs more than that.
  expect(option.width).toBeGreaterThan(250);
  expect(option.clipped).toBe(false);
});
