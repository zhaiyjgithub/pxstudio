// DocumentTabs in a title bar's row: a long name truncates inside its tab,
// and with more tabs than fit the row scrolls sideways while the plus stays
// at its right end, before what follows the tabs, and the new tab is shown.
import { expect, open, test } from "nsh/test";
const fixture = (width = 700) =>
  open("./testing/Fixture.tsx", { platform: "macos", width, height: 300, storage: { fixture: "tabs" } });
test("a long name truncates: the tab keeps its maximum width and its buttons inside it", async () => {
  const app = await fixture();
  await app.waitFor("id:session-tab:1");
  const tab = app.layout("id:session-tab:1")!;
  expect(tab.width).toBeLessThanOrEqual(208);
  for (const id of ["id:trailing", "id:session-add"]) {
    const box = app.layout(id)!;
    expect(box.x).toBeGreaterThanOrEqual(tab.x);
  }
  const trailing = app.layout("id:trailing")!;
  expect(trailing.x + trailing.width).toBeLessThanOrEqual(tab.x + tab.width + 0.5);
  const add = app.layout("id:session-add")!;
  expect(add.x).toBeGreaterThanOrEqual(tab.x + tab.width);
});
test("with many tabs the plus stays at the right end and the new tab scrolls into view", async () => {
  const app = await fixture();
  await app.waitFor("id:session-tab:1");
  for (let n = 2; n <= 14; n++) {
    await app.press("label:New session");
    await app.waitFor(`Tabs: ${n}`);
  }
  const row = app.layout("id:row")!;
  const add = app.layout("id:session-add")!;
  const dock = app.layout("id:dock")!;
  // The plus is on screen, before the dock button, inside the row.
  expect(add.x + add.width).toBeLessThanOrEqual(dock.x + 0.5);
  expect(add.x).toBeGreaterThan(row.x);
  expect(app.layout("id:tabs-scroll")!.x + app.layout("id:tabs-scroll")!.width).toBeLessThanOrEqual(add.x + 0.5);
  // The plus still adds, and the newest tab is in view, left of the plus.
  await app.press("label:New session");
  await app.waitFor("Tabs: 15");
  await app.waitUntil(() => {
    const last = app.layout("id:session-tab:15");
    const plus = app.layout("id:session-add");
    return !!last && !!plus && last.x + last.width <= plus.x + 0.5 && last.x >= row.x;
  }, { timeout: 5000 });
});
