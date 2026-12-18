// DataTable: a named grid over a million paged rows, driven by the keys.
import { expect, open, test } from "nsh/test";

const fixture = () => open("./testing/Fixture.tsx", { platform: "macos", width: 600, height: 500, storage: { fixture: "table" } });

test("the table is a grid named by its label, with column headers", async () => {
  const app = await fixture();
  await app.waitFor("role:grid[Protocol rows]");
  expect(app.count("role:columnheader[Index]")).toBe(1);
  expect(app.count("role:columnheader[Data]")).toBe(1);
  expect(app.texts()).toContain("0x0");
});

test("the keys select rows and End reaches the millionth row, paged in", async () => {
  const app = await fixture();
  await app.waitFor("role:grid[Protocol rows]");
  await app.press("0x1");
  await app.waitFor("Selected: 1");
  await app.keyboard.press("down");
  await app.waitFor("Selected: 2");
  await app.keyboard.press("enter");
  await app.waitFor("Activated: 2");
  await app.keyboard.press("end");
  await app.waitFor("Selected: 999999");
  await app.waitUntil(() => app.texts().some((t) => /^Held from: 99\d{4}$/.test(t)));
  await app.waitFor("999999");
});
