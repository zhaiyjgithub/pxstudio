// Toolbar: roles and names, presses, toggles, the arrow keys of the
// WAI-ARIA toolbar pattern, and the overflow menu.
import { expect, open, test } from "nsh/test";

const fixture = (name: string, width = 900) =>
  open("./testing/Fixture.tsx", { platform: "macos", width, height: 400, storage: { fixture: name } });

test("the toolbar and its groups have roles and names", async () => {
  const app = await fixture("toolbar");
  await app.waitFor("role:toolbar[Capture toolbar]");
  expect(app.count("role:group[Capture]")).toBe(1);
  expect(app.count("role:group[View]")).toBe(1);
  expect(app.count("role:button[Start]")).toBe(1);
  expect(app.count("role:button[Zoom in]")).toBe(1);
  expect(app.enabled("role:button[Zoom out]")).toBe(false);
  expect(app.accessibility("label:Repeat")?.pressed).toBe("false");
});

test("actions press and toggles toggle", async () => {
  const app = await fixture("toolbar");
  await app.press("role:button[Start]");
  await app.waitFor("Last: Start");
  await app.press("label:Repeat");
  await app.waitFor("Repeat: on");
  expect(app.accessibility("label:Repeat")?.pressed).toBe("true");
});

test("the keyboard reaches the toolbar in one stop and the arrows move along it", async () => {
  const app = await fixture("toolbar");
  await app.waitFor("role:toolbar[Capture toolbar]");
  await app.keyboard.press("tab");
  await app.keyboard.press("space");
  await app.waitFor("Last: Start");
  await app.keyboard.press("right");
  await app.keyboard.press("space");
  await app.waitFor("Last: Single");
  await app.keyboard.press("right");
  await app.keyboard.press("space");
  await app.waitFor("Repeat: on");
  // Zoom out is disabled: the arrows pass it by.
  await app.keyboard.press("right");
  await app.keyboard.press("right");
  await app.keyboard.press("space");
  await app.waitFor("Last: Fit");
  await app.keyboard.press("end");
  await app.keyboard.press("space");
  await app.waitFor("Last: Export");
  await app.keyboard.press("home");
  await app.keyboard.press("right");
  await app.keyboard.press("space");
  await app.waitFor("Last: Single");
});

test("groups that do not fit collapse into More, lowest priority first", async () => {
  const app = await fixture("narrow-toolbar");
  await app.waitFor("role:toolbar[Narrow toolbar]");
  await app.waitFor("role:button[More]");
  // The highest priority group stays on the bar.
  expect(app.count("role:button[Alpha]")).toBe(1);
  expect(app.count("role:button[Zeta]")).toBe(0);
  await app.press("role:button[More]");
  await app.press("Zeta");
  await app.waitFor("Last: Zeta");
});
