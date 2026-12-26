// The Log panel on the real core: it lists the records the log file gets. This is
// its own file because the core is one per test process, and the startup
// records must still be among the newest 2000 the panel keeps.
import { expect, open, test } from "nsh/test";
import { App as CoreApp } from "pxstudio-core";
const started = (app: Awaited<ReturnType<typeof real>>) =>
  app.waitUntil(() => app.texts().some((x) => x.startsWith("PXStudio started")), { timeout: 150000 });
const startedShown = (app: Awaited<ReturnType<typeof real>>) => app.texts().some((x) => x.startsWith("PXStudio started"));
const real = () => open("./testing/RealFixture.tsx", { platform: "macos", width: 1100, height: 600 });
test("the panel shows the records the log file gets: startup records, and a ui/ops record with its fields", async () => {
  const app = await real();
  await app.waitFor("label:Log messages", { timeout: 150000 });
  // The records of this start are there from the first read, with the source column.
  await started(app);
  await app.waitFor("app/start");
  await CoreApp.session();
  await app.press("label:Log level");
  // The filter offers the file's five levels.
  for (const title of ["All records", "Debug and above", "Info and above", "Warnings and errors", "Errors only"]) {
    await app.waitFor(`role:option[${title}]`);
  }
  await app.press("role:option[All records]");
  await app.press("label:Set 2X");
  // The search looks at the source and module too; the newest rows are at the bottom, so narrow first.
  await app.type("label:Search log", "ui/ops");
  await app.waitFor("set_device_option ok=true option=max_height value=2X", { timeout: 15000 });
  expect(startedShown(app)).toBe(false);
  await app.clear("label:Search log");
  await app.type("label:Search log", "nothing like it");
  await app.waitFor("No messages match");
  await app.clear("label:Search log");
  await app.press("label:Set 1X");
  await app.type("label:Search log", "value=1X");
  await app.waitFor("set_device_option ok=true option=max_height value=1X", { timeout: 15000 });
}, 180000);
test("the level filter narrows the real records, and Clear hides the records so far", async () => {
  const app = await real();
  await started(app);
  await CoreApp.session();
  await app.press("label:Log level");
  await app.press("role:option[Warnings and errors]");
  await app.waitUntil(() => !startedShown(app), { timeout: 5000 });
  await app.press("label:Log level");
  await app.press("role:option[All records]");
  await app.waitUntil(() => startedShown(app), { timeout: 5000 });
  await app.press("label:Clear log");
  await app.waitFor("No messages");
  expect(startedShown(app)).toBe(false);
  // Records logged after a clear show.
  await app.press("label:Set 2X");
  await app.type("label:Search log", "value=2X");
  await app.waitFor("set_device_option ok=true option=max_height value=2X", { timeout: 15000 });
  expect(startedShown(app)).toBe(false);
}, 180000);
