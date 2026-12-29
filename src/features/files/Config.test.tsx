// Session configuration (.dsc) on the demo device, with the real core: Store,
// Load and Default through the files controller's functions (the fixture's
// buttons stand in for the commands, which the app wires as config.load, config.store, config.default). The native
// dialogs are replaced by the test: the save dialog answers `answer` and records
// what it was asked, the open dialog answers from Storage `fake.open`. The core
// writes and reads the files (headless tests have no `fs` grant), under the temporary folder.
// The session is shared by every test of the run: each puts back what it changed.
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";
import { baseName } from "./names";
import { fixtureHome, tempPath } from "./testing/constants";

const run = Date.now().toString(36);
const tmp = (name: string) => tempPath(`pxstudio-config-${run}-${name}`);
const base = (path: string) => baseName(path);

interface Asked {
  title?: string | null;
  fileName?: string | null;
  buttonLabel?: string | null;
  directory?: string | null;
  filters?: { name: string; extensions: string[] }[] | null;
}

/** Opens the fixture; the native save dialog answers `answer`, the open dialog `load`. */
const fixture = async (options: { answer?: string | null; load?: string } = {}) => {
  const asked: Asked[] = [];
  const app = await open("./testing/Fixture.tsx", {
    platform: "macos",
    width: 1100,
    height: 760,
    storage: options.load ? { "fake.open": JSON.stringify({ path: options.load }) } : {},
    modules: {
      "nsh/desktop": {
        "FileDialog.saveFile": async (o: Asked) => {
          asked.push(o);
          return options.answer ?? null;
        },
      },
    },
  });
  return { app, asked };
};
type App = Awaited<ReturnType<typeof fixture>>["app"];

const ready = async (app: App) => {
  await app.waitFor("Unsaved: no", { timeout: 150000 });
  const session = await App.session();
  await app.waitUntil(() => app.accessibility("label:Store Session…")?.disabled === false, { timeout: 20000 });
  return session;
};

/** Channel 3's name, as an accessor that follows the core. */
const nameOf = async (session: Awaited<ReturnType<typeof ready>>) => {
  const traces = await session.traces();
  return () => traces().find((t) => t.index === 3)?.name;
};

test("Store writes the session's configuration and Load puts it back", async () => {
  const path = tmp("round.dsc");
  const { app, asked } = await fixture({ answer: path, load: path });
  const session = await ready(app);
  const name = await nameOf(session);
  const before = name() ?? "3";
  try {
    await session.setTrace(3, { name: "clk" });
    await app.waitUntil(() => name() === "clk", { timeout: 10000 });
    await app.press("label:Store Session…");
    await app.waitFor(`Stored ${base(path)}`, { timeout: 30000 });
    expect(asked.length).toBe(1);
    expect(asked[0].title).toBe("Store Session Configuration");
    expect(asked[0].buttonLabel).toBe("Save");
    expect(asked[0].directory).toBe(fixtureHome);
    expect(asked[0].fileName).toMatch(/0\.dsc$/);
    expect(asked[0].filters).toEqual([{ name: "PXStudio session configuration", extensions: ["dsc"] }]);

    await session.setTrace(3, { name: "other" });
    await app.waitUntil(() => name() === "other", { timeout: 10000 });
    await app.press("label:Load Session…");
    await app.waitFor(`Loaded ${base(path)}`, { timeout: 30000 });
    await app.waitUntil(() => name() === "clk", { timeout: 10000 });
  } finally {
    await session.setTrace(3, { name: before });
  }
}, 240000);

test("a path without .dsc gets it", async () => {
  const path = tmp("plain");
  const { app } = await fixture({ answer: path });
  await ready(app);
  await app.press("label:Store Session…");
  await app.waitFor(`Stored ${base(path)}.dsc`, { timeout: 30000 });
}, 180000);

test("a file that cannot be read or written is an error toast, a cancelled dialog is silent", async () => {
  const missing = await fixture({ load: "/no/such/missing.dsc" });
  await ready(missing.app);
  await missing.app.press("label:Load Session…");
  await missing.app.waitFor("Could not load missing.dsc", { timeout: 30000 });
  await missing.app.waitFor("no such file: /no/such/missing.dsc");

  const unwritable = await fixture({ answer: "/no/such/dir/out.dsc" });
  await ready(unwritable.app);
  await unwritable.app.press("label:Store Session…");
  await unwritable.app.waitFor("Could not store out.dsc", { timeout: 30000 });

  const cancelled = await fixture();
  await ready(cancelled.app);
  await cancelled.app.press("label:Store Session…");
  await cancelled.app.waitUntil(() => cancelled.asked.length === 1, { timeout: 10000 });
  await cancelled.app.press("label:Load Session…");
  await cancelled.app.waitUntil(() => cancelled.app.texts().some((t) => t.startsWith("Asked open: {")), { timeout: 10000 });
  expect(cancelled.app.count("Stored")).toBe(0);
  expect(cancelled.app.count("Could not")).toBe(0);
}, 360000);

test("Default asks first: Cancel keeps the session, Reset puts the defaults back", async () => {
  const { app } = await fixture();
  const session = await ready(app);
  const name = await nameOf(session);
  const before = name() ?? "3";
  try {
    await session.setTrace(3, { name: "keep" });
    await app.waitUntil(() => name() === "keep", { timeout: 10000 });
    await app.press("label:Default Session");
    await app.waitFor("Reset to defaults?");
    await app.press("role:button[Cancel]");
    await app.waitUntil(() => app.count("Reset to defaults?") === 0, { timeout: 10000 });
    expect(name()).toBe("keep");

    await app.press("label:Default Session");
    await app.waitFor("Reset to defaults?");
    await app.press("role:button[Reset]");
    await app.waitFor("The session is back to its defaults", { timeout: 30000 });
    await app.waitUntil(() => name() === "3", { timeout: 10000 });
  } finally {
    await session.setTrace(3, { name: before });
  }
}, 240000);
