// The title bar's session tabs, with the real core on its demo device: a tab
// per session, '+' adds one, a press shows it, the close button and a middle
// click close it, the last one stays, and the exported functions F5, F6 and
// Mod+W call move between and close them. The core is one per process, so the
// tests share its sessions and each one puts them back.
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";
import { baseName } from "../features/files/names";
import { tempPath } from "../features/files/testing/constants";

const fixture = () => open("./testing/Fixture.tsx", { platform: "macos", width: 1100, height: 400 });
type Shell = Awaited<ReturnType<typeof fixture>>;

/** The sessions as this test's realm hears of them (a live accessor). */
let live: Awaited<ReturnType<typeof App.sessions>>;
const sessions = () => live();
const ids = () => live().map((s) => s.id);
/** Waits until the test's realm has heard of `count` sessions. */
const count = (app: Shell, n: number) => app.waitUntil(() => live().length === n, { timeout: 10000 });
/** Waits for the first start of the core, then for the first tab. */
const ready = async (app: Shell) => {
  live = await App.sessions();
  await app.waitFor("id:session-tabs", { timeout: 150000 });
  await app.waitFor("Sessions: 1", { timeout: 150000 });
  await count(app, 1);
};
/** Closes every session but the first and shows it. */
const reset = async () => {
  const [first, ...rest] = ids();
  if (first === undefined) return;
  if (!sessions()[0].active) await App.activateSession(first);
  for (const id of rest) await App.closeSession(id);
};
const tab = (id: number) => `id:session-tab:${id}`;

test("one tab names the open device, and its menu lists the devices", async () => {
  const app = await fixture();
  await ready(app);
  expect(app.accessibility("role:tablist[Sessions]")).not.toBeNull();
  const [only] = sessions();
  expect(app.accessibility(tab(only.id))?.name).toBe("Demo Device");
  expect(app.accessibility(tab(only.id))?.selected).toBe(true);
  // The last tab has no close button; the plus does.
  expect(app.count(`id:session-close:${only.id}`)).toBe(0);
  expect(app.accessibility("label:New session")).not.toBeNull();
  await app.press("id:device-tab");
  await app.waitFor("Devices");
  expect(app.accessibility("role:menuitemradio[Demo Device]")?.checked).toBe("true");
  await app.keyboard.press("escape");
}, 240000);

test("the plus adds a session on the demo and shows it", async () => {
  const app = await fixture();
  await ready(app);
  const [first] = ids();
  await app.press("label:New session");
  await app.waitFor("Sessions: 2");
  await count(app, 2);
  const list = sessions();
  const second = list[1];
  expect(second.active).toBe(true);
  await app.waitFor(`Active: ${second.id}`);
  expect(app.accessibility(tab(second.id))?.selected).toBe(true);
  expect(app.accessibility(tab(first))?.selected).toBe(false);
  // Every tab can close now, and the device menu moved to the shown one.
  expect(app.count(`id:session-close:${first}`)).toBe(1);
  expect(app.count(`id:session-close:${second.id}`)).toBe(1);
  expect(app.count("id:device-tab")).toBe(1);
  await reset();
}, 240000);

test("a press on a tab shows its session", async () => {
  const app = await fixture();
  await ready(app);
  const [first] = ids();
  await app.press("label:New session");
  await app.waitFor("Sessions: 2");
  await count(app, 2);
  await app.press(tab(first));
  await app.waitFor(`Active: ${first}`);
  expect(app.accessibility(tab(first))?.selected).toBe(true);
  expect(sessions()[0].active).toBe(true);
  await reset();
}, 240000);

test("the close button closes a tab, the neighbour takes over, the last one stays", async () => {
  const app = await fixture();
  await ready(app);
  const [first] = ids();
  await app.press("label:New session");
  await app.waitFor("Sessions: 2");
  await count(app, 2);
  const second = ids()[1];
  await app.press(`id:session-close:${second}`);
  await app.waitFor("Sessions: 1");
  await count(app, 1);
  await app.waitFor(`Active: ${first}`);
  expect(app.count(tab(second))).toBe(0);
  expect(app.count(`id:session-close:${first}`)).toBe(0);
  // A tab in the background closes without changing the shown one.
  await app.press("label:New session");
  await app.waitFor("Sessions: 2");
  await count(app, 2);
  await app.press(`id:session-close:${first}`);
  await app.waitFor("Sessions: 1");
  await count(app, 1);
  const [left] = sessions();
  expect(left.active).toBe(true);
  await app.waitFor(`Active: ${left.id}`);
  await reset();
}, 240000);

test("a middle click closes a tab", async () => {
  const app = await fixture();
  await ready(app);
  const [first] = ids();
  await app.press("label:New session");
  await app.waitFor("Sessions: 2");
  await count(app, 2);
  const second = ids()[1];
  await app.press(`id:session-tab-body:${first}`, { button: "middle" });
  await app.waitFor("Sessions: 1");
  await count(app, 1);
  expect(app.count(tab(first))).toBe(0);
  expect(ids()[0]).toBe(second);
  // The last tab ignores it.
  await app.press(`id:session-tab-body:${second}`, { button: "middle" });
  expect(ids().length).toBe(1);
  await reset();
}, 240000);

test("previous and next wrap around (F5, F6), and the close function ends the shown one (Mod+W)", async () => {
  const app = await fixture();
  await ready(app);
  await app.press("label:New session");
  await app.waitFor("Sessions: 2");
  await count(app, 2);
  await app.press("label:New session");
  await app.waitFor("Sessions: 3");
  await count(app, 3);
  const [a, b, c] = ids();
  await app.waitFor(`Active: ${c}`);
  await app.press("label:Next session");
  await app.waitFor(`Active: ${a}`);
  await app.press("label:Previous session");
  await app.waitFor(`Active: ${c}`);
  await app.press("label:Previous session");
  await app.waitFor(`Active: ${b}`);
  await app.press("label:Close the active session");
  await app.waitFor("Sessions: 2");
  await count(app, 2);
  // The neighbour on the right takes over.
  await app.waitFor(`Active: ${c}`);
  await app.press("label:Close the active session");
  await app.waitFor("Sessions: 1");
  await count(app, 1);
  await app.waitFor(`Active: ${a}`);
  // The last session stays, and Next and Previous have nowhere to go.
  await app.press("label:Close the active session");
  await app.press("label:Next session");
  await app.press("label:Previous session");
  expect(ids().length).toBe(1);
  await app.waitFor(`Active: ${a}`);
}, 240000);

test("a file opens in a tab of its own and keeps the first tab's data", async () => {
  const app = await fixture();
  await ready(app);
  const [first] = ids();
  const session = await App.session();
  const status = await session.capture();
  await session.start(true);
  await app.waitUntil(() => status().haveData && status().state === "stopped", { timeout: 30000 });
  const path = tempPath(`pxstudio-tabs-${Date.now().toString(36)}.dsl`);
  await session.save(path, () => {});
  await App.openFileInNewTab(path);
  await app.waitFor("Sessions: 2");
  await count(app, 2);
  await app.waitFor("File: yes");
  const [, file] = sessions();
  expect(file.kind).toBe("file");
  expect(app.accessibility(tab(file.id))?.name).toBe(baseName(path));
  expect(app.accessibility(tab(file.id))?.selected).toBe(true);
  // The first tab still holds its capture.
  await app.press(tab(first));
  await app.waitFor("File: no");
  await app.waitUntil(() => status().haveData, { timeout: 10000 });
  // A file that cannot be read adds no tab.
  await expect(App.openFileInNewTab("/no/such/file.dsl")).rejects.toMatchObject({ code: "loadFailed" });
  expect(ids().length).toBe(2);
  await reset();
}, 240000);
