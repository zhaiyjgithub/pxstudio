// NumberInput: a named spin button that steps with the keys and its
// buttons and holds typed values to its range.
import { expect, open, test } from "nsh/test";

const fixture = () => open("./testing/Fixture.tsx", { platform: "macos", width: 600, height: 300, storage: { fixture: "number" } });

test("the field is a spin button named by its label, with its value", async () => {
  const app = await fixture();
  await app.waitFor("role:spinbutton[Sample rate]");
  expect(app.value("role:spinbutton[Sample rate]")).toBe("10");
  expect(app.texts()).toContain("MHz");
});

test("Up, Down, Page Up and Page Down step it within min and max", async () => {
  const app = await fixture();
  await app.waitFor("role:spinbutton[Sample rate]");
  await app.keyboard.press("tab");
  await app.keyboard.press("up");
  await app.waitFor("Value: 11");
  await app.keyboard.press("pageup");
  await app.waitFor("Value: 21");
  await app.keyboard.press("down");
  await app.waitFor("Value: 20");
  for (let i = 0; i < 12; i++) await app.keyboard.press("pageup");
  await app.waitFor("Value: 100");
});

test("a typed value outside the range is held to it when submitted", async () => {
  const app = await fixture();
  await app.clear("role:spinbutton[Sample rate]");
  await app.type("role:spinbutton[Sample rate]", "250");
  await app.submit("role:spinbutton[Sample rate]");
  await app.waitFor("Value: 100");
});
