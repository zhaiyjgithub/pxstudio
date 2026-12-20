// Open, save and export on the demo device, with the real core: the dialogs,
// the menu's shortcuts, the progress card and the errors. Headless tests cannot
// drive the native save dialog (the test stands in for `pickSavePath`, which
// records what it was asked) and cannot read the disk (no `fs` grant), so a
// saved `.dsl` is checked by opening it again; an export's content is checked by
// the core's own test (ext/pxstudio-core/tests/chain.rs). The files go to
// /tmp, named with this run's id.
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";
import { fixtureHome } from "./testing/constants";

const run = Date.now().toString(36);
const tmp = (name: string) => `/tmp/pxstudio-files-${run}-${name}`;
const stamped = (ext: string) => `${fixtureHome}/Demo-Device-la-240102-030405.${ext}`;

interface Asked {
  title?: string | null;
  fileName?: string | null;
  buttonLabel?: string | null;
  directory?: string | null;
  filters?: { name: string; extensions: string[] }[] | null;
}

/** Opens the fixture; the native save dialog answers `answer` and its questions are in `asked`. */
const fixture = async (options: { answer?: string | null; storage?: Record<string, string> } = {}) => {
  const asked: Asked[] = [];
  const app = await open("./testing/Fixture.tsx", {
    platform: "macos",
    width: 1100,
    height: 760,
    storage: options.storage ?? {},
    modules: {
      "nsh/desktop": {
        pickSavePath: async (o: Asked) => {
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
  await app.waitUntil(() => app.accessibility("label:Open…")?.disabled === false, { timeout: 20000 });
  return session;
};

/** An instant capture from the command, so there is data to save and an unsaved capture to ask about. */
const capture = async (app: App) => {
  const session = await ready(app);
  const status = await session.capture();
  await app.waitUntil(() => app.accessibility("label:Instant Capture")?.disabled === false, { timeout: 10000 });
  await app.press("label:Instant Capture");
  await app.waitFor("Unsaved: yes", { timeout: 10000 });
  await app.waitUntil(() => status().haveData && status().state === "stopped", { timeout: 30000 });
  await app.waitUntil(() => app.accessibility("label:Save Data…")?.disabled === false, { timeout: 5000 });
  return session;
};

const typeInto = async (app: App, selector: string, text: string) => {
  await app.clear(selector);
  await app.type(selector, text);
};
const closed = (app: App, selector: string) => app.waitUntil(() => app.count(selector) === 0, { timeout: 10000 });

const askedOpen = (app: App) => app.texts().find((t) => t.startsWith("Asked open: ")) ?? "";
const backToDemo = async () => {
  const demo = (await (await App.devices())()).find((d) => d.name === "Demo Device");
  if (demo) await App.openDevice(demo.id);
};

test("Open is on and Save and Export are off without data", async () => {
  const { app } = await fixture();
  await ready(app);
  expect(app.accessibility("label:Open…")?.disabled).toBe(false);
  expect(app.accessibility("label:Save Data…")?.disabled).toBe(true);
  expect(app.accessibility("label:Export Data…")?.disabled).toBe(true);
  expect(app.count("label:File path")).toBe(0);
}, 180000);

test("Open shows a path field and rejects what is not a data file", async () => {
  const { app } = await fixture();
  await ready(app);
  await app.press("label:Open…");
  await app.waitFor("label:File path");
  // The field starts in the last folder; the button waits for a path.
  await app.waitFor(`Open field: ${fixtureHome}/`);
  await app.clear("label:File path");
  await app.waitFor("Open field: ");
  expect(app.accessibility("role:button[Open]")?.disabled).toBe(true);
  await app.type("label:File path", "/tmp/notes.txt");
  await app.press("role:button[Open]");
  await app.waitFor("Only .dsl data files open here.");
  // A path nothing is at fails inline, in the dialog, which stays.
  await typeInto(app, "label:File path", "/no/such/capture.dsl");
  await app.press("role:button[Open]");
  await app.waitFor("Could not open capture.dsl: no such file: /no/such/capture.dsl", { timeout: 10000 });
  expect(app.count("label:File path")).toBe(1);
}, 180000);

test("Escape and Cancel close the Open dialog", async () => {
  const { app } = await fixture();
  await ready(app);
  await app.press("label:Open…");
  await app.waitFor("label:File path");
  await app.keyboard.press("escape");
  await closed(app, "label:File path");
  await app.press("label:Open…");
  await app.waitFor("label:File path");
  await app.press("role:button[Cancel]");
  await closed(app, "label:File path");
}, 180000);

test("the menu's shortcuts open the dialogs (Mod+O, Mod+S, Mod+E)", async () => {
  const { app } = await fixture();
  await capture(app);
  // The menu is set once the commands are enabled.
  await new Promise((r) => setTimeout(r, 500));
  // The capture is unsaved, so Open asks first.
  await app.keyboard.press("mod+o");
  await app.waitFor("Save captured data?");
  await app.keyboard.press("escape");
  await closed(app, "Save captured data?");
  await app.keyboard.press("mod+s");
  await app.waitFor("label:Destination path");
  expect(app.count("label:Export format")).toBe(0);
  await app.keyboard.press("escape");
  await closed(app, "label:Destination path");
  await app.keyboard.press("mod+e");
  await app.waitFor("label:Export format");
}, 240000);

test("Save writes a .dsl the core reopens, and the Open dialog lists it as recent", async () => {
  const path = tmp("saved.dsl");
  const { app } = await fixture();
  await capture(app);
  await app.press("label:Save Data…");
  await app.waitFor("label:Destination path");
  // The suggested name: device, mode and time, in the home folder.
  await app.waitFor(`Draft: ${stamped("dsl")}`);
  await typeInto(app, "label:Destination path", path);
  await app.press("role:button[Save]");
  await app.waitFor("Saved " + path.split("/").pop(), { timeout: 30000 });
  await closed(app, "label:Destination path");
  await app.waitFor("Unsaved: no");
  // Open it again: the file becomes the device, and the Open dialog lists it.
  await app.press("label:Open…");
  await app.waitFor("label:File path");
  await typeInto(app, "label:File path", path);
  await app.press("role:button[Open]");
  await app.waitFor("Opened " + path.split("/").pop(), { timeout: 30000 });
  const device = await App.device();
  await app.waitUntil(() => device()?.isFile === true, { timeout: 10000 });
  expect(device()?.path).toBe(path);
  await app.waitFor("Recent: 1");
  await app.press("label:Open…");
  await app.waitFor("label:Use " + path);
  await app.press("label:Use " + path);
  await app.waitFor(`Open field: ${path}`);
  await app.keyboard.press("escape");
  await backToDemo();
}, 240000);

test("a path without .dsl gets it", async () => {
  const base = tmp("plain");
  const { app } = await fixture();
  await capture(app);
  await app.press("label:Save Data…");
  await app.waitFor("label:Destination path");
  await typeInto(app, "label:Destination path", base);
  await app.press("role:button[Save]");
  await app.waitFor("Saved " + base.split("/").pop() + ".dsl", { timeout: 30000 });
}, 180000);

test("Export suggests CSV, and the format select changes the extension", async () => {
  const { app } = await fixture();
  await capture(app);
  const formats = await App.exportFormats();
  const other = formats.find((f) => f.id !== "csv" && f.logic && f.extensions.length > 0)!;
  const csv = formats.find((f) => f.id === "csv")!;
  const title = (f: typeof csv) => `${f.description} (${f.extensions.join(", ")})`;
  await app.press("label:Export Data…");
  await app.waitFor("label:Export format");
  await app.waitFor(`Draft: ${stamped("csv")}`);
  // Another format: the extension follows.
  await app.press("label:Export format");
  await app.press(`role:option[${title(other)}]`);
  const ext = other.extensions[0].replace(/^\*?\./, "");
  await app.waitFor(`Draft: ${stamped(ext)}`);
  // Back to CSV, written to a path of the test's.
  await app.press("label:Export format");
  await app.press(`role:option[${title(csv)}]`);
  await app.waitFor(`Draft: ${stamped("csv")}`);
  const path = tmp("export.csv");
  await typeInto(app, "label:Destination path", path);
  await app.press("role:button[Export]");
  await app.waitFor("Exported " + path.split("/").pop(), { timeout: 30000 });
  await closed(app, "label:Destination path");
}, 240000);

test("an existing file asks for a second press, labelled Replace", async () => {
  const path = tmp("twice.csv");
  const { app } = await fixture({ storage: { "fake.exists": JSON.stringify([path]) } });
  await capture(app);
  await app.press("label:Export Data…");
  await app.waitFor("label:Destination path");
  await typeInto(app, "label:Destination path", path);
  await app.press("role:button[Export]");
  await app.waitFor(`${path.split("/").pop()} exists. Press Replace to overwrite it.`);
  expect(app.count("label:Destination path")).toBe(1);
  expect(app.accessibility("role:button[Replace]")).not.toBeNull();
  await app.press("role:button[Replace]");
  await app.waitFor("Exported " + path.split("/").pop(), { timeout: 30000 });
  await closed(app, "label:Destination path");
}, 240000);

test("Browse takes the native save dialog's path and asks for the format's files", async () => {
  const picked = tmp("browsed.csv");
  const { app, asked } = await fixture({ answer: picked });
  await capture(app);
  const csv = (await App.exportFormats()).find((f) => f.id === "csv")!;
  await app.press("label:Export Data…");
  await app.waitFor("label:Destination path");
  await app.press("role:button[Browse…]");
  await app.waitFor(`Draft: ${picked}`);
  expect(asked).toHaveLength(1);
  expect(asked[0].title).toBe("Export Data");
  expect(asked[0].buttonLabel).toBe("Export");
  expect(asked[0].fileName).toBe("Demo-Device-la-240102-030405.csv");
  expect(asked[0].directory).toBe(fixtureHome);
  expect(asked[0].filters).toEqual([{ name: csv.description, extensions: csv.extensions }]);
  // The native dialog confirmed any replace, so the next press writes.
  await app.press("role:button[Export]");
  await app.waitFor("Exported " + picked.split("/").pop(), { timeout: 30000 });
}, 240000);

test("Browse in the Save dialog asks for .dsl files; cancelling keeps the path", async () => {
  const { app, asked } = await fixture();
  await capture(app);
  await app.press("label:Save Data…");
  await app.waitFor(`Draft: ${stamped("dsl")}`);
  await app.press("role:button[Browse…]");
  await app.waitUntil(() => asked.length === 1, { timeout: 5000 });
  expect(asked[0].title).toBe("Save Data");
  expect(asked[0].filters).toEqual([{ name: "PXStudio data", extensions: ["dsl"] }]);
  await app.waitFor(`Draft: ${stamped("dsl")}`);
}, 180000);

test("a write that fails says so in the card until it is dismissed", async () => {
  const { app } = await fixture();
  await capture(app);
  await app.press("label:Export Data…");
  await app.waitFor("label:Destination path");
  await typeInto(app, "label:Destination path", "/no/such/folder/out.csv");
  await app.press("role:button[Export]");
  await app.waitFor("Could not export out.csv", { timeout: 30000 });
  expect(app.count("id:files:task")).toBe(1);
  await app.press("label:Dismiss");
  await closed(app, "id:files:task");
}, 180000);

test("an empty destination turns the button off", async () => {
  const { app } = await fixture();
  await capture(app);
  await app.press("label:Save Data…");
  await app.waitFor("label:Destination path");
  await app.clear("label:Destination path");
  await app.waitUntil(() => app.accessibility("role:button[Save]")?.disabled === true, { timeout: 5000 });
}, 180000);

test("an unsaved capture is asked about before a file replaces it", async () => {
  const { app } = await fixture();
  await capture(app);
  // Cancel: nothing opens, the capture is still unsaved.
  await app.press("label:Open…");
  await app.waitFor("Save captured data?");
  await app.press("role:button[Cancel]");
  await closed(app, "Save captured data?");
  expect(app.count("label:File path")).toBe(0);
  await app.waitFor("Unsaved: yes");
  // Don't Save: the Open dialog follows and the capture counts as saved.
  await app.press("label:Open…");
  await app.waitFor("Save captured data?");
  await app.press("role:button[Don't Save]");
  await app.waitFor("label:File path");
  await app.waitFor("Unsaved: no");
  await app.keyboard.press("escape");
  await closed(app, "label:File path");
}, 240000);

test("Save… in the question leads to the Save dialog", async () => {
  const { app } = await fixture();
  await capture(app);
  await app.press("label:Open…");
  await app.waitFor("Save captured data?");
  await app.press("role:button[Save…]");
  await app.waitFor("label:Destination path");
  expect(app.count("label:File path")).toBe(0);
}, 240000);
test("Browse in the Open dialog takes the native open dialog's path and asks for .dsl files", async () => {
  const picked = "/no/such/picked.dsl";
  const { app } = await fixture({ storage: { "fake.open": JSON.stringify({ path: picked }) } });
  await ready(app);
  await app.press("label:Open…");
  await app.waitFor("label:File path");
  await app.press("role:button[Browse…]");
  await app.waitFor(`Open field: ${picked}`);
  const asked = JSON.parse(askedOpen(app).replace("Asked open: ", ""));
  expect(asked.title).toBe("Open File");
  expect(asked.buttonLabel).toBe("Open");
  expect(asked.directory).toBe(fixtureHome);
  expect(asked.filters).toEqual([{ name: "PXStudio data", extensions: ["dsl"] }]);
  // The picked path is what Open uses.
  await app.press("role:button[Open]");
  await app.waitFor("Could not open picked.dsl: no such file: /no/such/picked.dsl", { timeout: 10000 });
}, 180000);
test("cancelling the native open dialog keeps the typed path; an error shows in the field", async () => {
  const typed = "/tmp/typed.dsl";
  const cancelled = await fixture();
  await ready(cancelled.app);
  await cancelled.app.press("label:Open…");
  await cancelled.app.waitFor("label:File path");
  await typeInto(cancelled.app, "label:File path", typed);
  await cancelled.app.waitFor(`Open field: ${typed}`);
  await cancelled.app.press("role:button[Browse…]");
  await cancelled.app.waitUntil(() => !askedOpen(cancelled.app).includes("none"), { timeout: 5000 });
  await cancelled.app.waitFor(`Open field: ${typed}`);
  const failing = await fixture({ storage: { "fake.open": JSON.stringify({ error: "no file chooser" }) } });
  await ready(failing.app);
  await failing.app.press("label:Open…");
  await failing.app.waitFor("label:File path");
  await failing.app.press("role:button[Browse…]");
  await failing.app.waitFor("no file chooser");
  expect(failing.app.count("label:File path")).toBe(1);
}, 240000);
