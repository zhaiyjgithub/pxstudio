// ActivityBar: a vertical tab list of icons with names; a press on the shown
// one hides it; one stop of Tab, Up and Down move between the icons.
import { expect, open, test } from "nsh/test";
const fixture = () => open("./testing/Fixture.tsx", { platform: "macos", width: 600, height: 400, storage: { fixture: "activity" } });
test("the bar is a tab list of named icons, the shown one selected", async () => {
  const app = await fixture();
  await app.waitFor("role:tablist[Panels]");
  expect(app.accessibility("role:tab[Device]")?.selected).toBe(true);
  expect(app.accessibility("role:tab[Trigger]")?.selected).toBe(false);
  expect(app.count("role:tab")).toBe(3);
});
test("a press shows a panel; a press on the shown one hides it", async () => {
  const app = await fixture();
  await app.press("role:tab[Measure]");
  await app.waitFor("Shown: measure");
  expect(app.accessibility("role:tab[Measure]")?.selected).toBe(true);
  await app.press("role:tab[Measure]");
  await app.waitFor("Shown: none");
  expect(app.accessibility("role:tab[Measure]")?.selected).toBe(false);
});
test("Tab enters the bar at the shown icon; Down and Up move between them", async () => {
  const app = await fixture();
  await app.waitFor("role:tablist[Panels]");
  await app.keyboard.press("tab");
  await app.keyboard.press("down");
  await app.waitFor("Shown: trigger");
  await app.keyboard.press("down");
  await app.waitFor("Shown: measure");
  await app.keyboard.press("up");
  await app.waitFor("Shown: trigger");
  // Space on the shown icon hides the sidebar.
  await app.keyboard.press("space");
  await app.waitFor("Shown: none");
});
