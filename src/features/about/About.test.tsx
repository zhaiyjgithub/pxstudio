// About: the dialog shows the app's version, build and license, its links open
// through `openUrl`, and Done and Escape close it.
import { expect, open, test } from "nsh/test";
import { links } from "./AboutDialog";
const fixture = () => open("./testing/Fixture.tsx", { platform: "macos", width: 900, height: 700 });
type App = Awaited<ReturnType<typeof fixture>>;
const shown = async (app: App) => {
  await app.waitFor("Opened: ", { timeout: 150000 });
  await app.press("label:About PXStudio");
  await app.waitFor("About PXStudio");
};
const closed = (app: App) => app.waitUntil(() => app.count("label:Done") === 0, { timeout: 10000 });
test("the dialog shows the version, build, system and license", async () => {
  const app = await fixture();
  await shown(app);
  await app.waitFor("7.8.9");
  await app.waitFor("(build 42)");
  await app.waitFor("Development");
  await app.waitFor("TestOS 1.2");
  await app.waitFor("Special thanks");
  expect(app.texts().some((t) => t.includes("GNU General"))).toBe(true);
  expect(app.texts().some((t) => t.includes("TERMS AND CONDITIONS"))).toBe(true);
}, 180000);
test("a link opens its address", async () => {
  const app = await fixture();
  await shown(app);
  await app.press(`label:Open ${links.github}`);
  await app.waitFor(`Opened: ${links.github}`);
  await app.press("label:Open GNU General Public License, version 3");
  await app.waitFor(`Opened: ${links.github} ${links.gpl}`);
}, 180000);
test("Done and Escape close it", async () => {
  const app = await fixture();
  await shown(app);
  await app.press("label:Done");
  await closed(app);
  await app.press("label:About PXStudio");
  await app.waitFor("label:Done");
  await app.keyboard.press("escape");
  await closed(app);
}, 180000);
