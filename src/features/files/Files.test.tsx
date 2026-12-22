// Open, save and export on the demo device, with the real core: the dialogs,
// the menu's shortcuts, the progress card and the errors. Headless tests cannot
// drive the native save dialog (the test stands in for `pickSavePath`, which
// records what it was asked) and cannot read the disk (no `fs` grant), so a
// saved `.dsl` is checked by opening it again; an export's content is checked by
// the core's own test (ext/pxstudio-core/tests/chain.rs). The files go to
// /tmp, named with this run's id.
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";
import { formatSample } from "../decoder/spec";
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
/** Closes every session but the first and shows it: a test's files open in tabs of their own. */
const backToFirstTab = async () => {
  const list = await App.sessions();
  const [first, ...rest] = list().map((s) => s.id);
  if (first === undefined) return;
  await App.activateSession(first);
  for (const id of rest) await App.closeSession(id);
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
  // The capture is unsaved, and Open still shows its dialog: a file opens in a tab of its own.
  await app.keyboard.press("mod+o");
  await app.waitFor("label:File path");
  expect(app.count("Save captured data?")).toBe(0);
  await app.keyboard.press("escape");
  await closed(app, "label:File path");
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
  // Open it again: the file opens in a tab of its own, and the Open dialog lists it.
  const sessions = await App.sessions();
  const first = sessions()[0].id;
  await app.press("label:Open…");
  await app.waitFor("label:File path");
  await typeInto(app, "label:File path", path);
  await app.press("role:button[Open]");
  await app.waitFor("Opened " + path.split("/").pop(), { timeout: 30000 });
  const device = await App.device();
  await app.waitUntil(() => device()?.isFile === true, { timeout: 10000 });
  expect(device()?.path).toBe(path);
  await app.waitFor("Sessions: 2");
  await app.waitUntil(() => sessions().length === 2, { timeout: 10000 });
  expect(sessions()[1].active).toBe(true);
  expect(app.accessibility(`id:session-tab:${sessions()[1].id}`)?.name).toBe(path.split("/").pop());
  // The first tab kept its capture.
  await App.activateSession(first);
  const status = await (await App.session()).capture();
  await app.waitUntil(() => device()?.isFile === false && status().haveData, { timeout: 10000 });
  await App.activateSession(sessions()[1].id);
  await app.waitUntil(() => device()?.isFile === true, { timeout: 10000 });
  await app.waitFor("Recent: 1");
  await app.press("label:Open…");
  await app.waitFor("label:Use " + path);
  await app.press("label:Use " + path);
  await app.waitFor(`Open field: ${path}`);
  await app.keyboard.press("escape");
  await backToFirstTab();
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

/** Two tabs: the first holds an unsaved capture, the second (empty, shown) was added with the plus. */
const unsavedFirstTab = async (app: App) => {
  await capture(app);
  const list = await App.sessions();
  const first = list()[0].id;
  await app.press("label:New session");
  await app.waitFor("Sessions: 2");
  await app.waitFor("Unsaved: no");
  await app.waitUntil(() => list().length === 2 && list()[0].haveData, { timeout: 10000 });
  return { list, first };
};
test("closing a tab with an unsaved capture asks first", async () => {
  const { app } = await fixture();
  const { list, first } = await unsavedFirstTab(app);
  const second = list()[1].id;
  // Cancel: the tab stays, and is shown so the question is about what is on screen.
  await app.press(`id:session-close:${first}`);
  await app.waitFor("Save captured data?");
  await app.press("role:button[Cancel]");
  await closed(app, "Save captured data?");
  expect(list().length).toBe(2);
  await app.waitFor("Unsaved: yes");
  expect(list()[0].active).toBe(true);
  // Don't Save: it closes, and the tab that was empty takes over.
  await app.press(`id:session-close:${first}`);
  await app.waitFor("Save captured data?");
  await app.press("role:button[Don't Save]");
  await app.waitFor("Sessions: 1");
  await app.waitUntil(() => list().length === 1 && list()[0].id === second, { timeout: 10000 });
  await app.waitFor("Unsaved: no");
  await backToFirstTab();
}, 240000);
test("Save… in the question writes the file, then closes the tab", async () => {
  const path = tmp("closing.dsl");
  const { app } = await fixture();
  const { list, first } = await unsavedFirstTab(app);
  await app.press(`id:session-close:${first}`);
  await app.waitFor("Save captured data?");
  await app.press("role:button[Save…]");
  await app.waitFor("label:Destination path");
  expect(app.count("label:File path")).toBe(0);
  // The tab stays until the file is written.
  expect(list().length).toBe(2);
  await typeInto(app, "label:Destination path", path);
  await app.press("role:button[Save]");
  await app.waitFor("Saved " + path.split("/").pop(), { timeout: 30000 });
  await app.waitFor("Sessions: 1");
  await app.waitUntil(() => list().length === 1 && list()[0].id !== first, { timeout: 10000 });
  await backToFirstTab();
}, 240000);
test("cancelling the Save dialog keeps the tab", async () => {
  const { app } = await fixture();
  const { list, first } = await unsavedFirstTab(app);
  await app.press(`id:session-close:${first}`);
  await app.waitFor("Save captured data?");
  await app.press("role:button[Save…]");
  await app.waitFor("label:Destination path");
  await app.keyboard.press("escape");
  await closed(app, "label:Destination path");
  expect(list().length).toBe(2);
  await backToFirstTab();
}, 240000);
test("opening a file adds a tab and keeps the first tab's capture", async () => {
  const path = tmp("tab.dsl");
  const { app } = await fixture();
  const session = await capture(app);
  const status = await session.capture();
  const samples = status().samples;
  await session.save(path, () => {});
  const list = await App.sessions();
  await app.waitFor("Unsaved: yes");
  // Straight from the menu's path: no question, a second tab.
  await app.press("label:Open…");
  await app.waitFor("label:File path");
  await typeInto(app, "label:File path", path);
  await app.press("role:button[Open]");
  await app.waitFor("Opened " + path.split("/").pop(), { timeout: 30000 });
  await app.waitFor("Sessions: 2");
  expect(app.count("Save captured data?")).toBe(0);
  // The first tab still has its data and its flag; the file's tab is the saved one.
  await app.waitFor("Unsaved: no");
  await App.activateSession(list()[0].id);
  await app.waitFor("Unsaved: yes");
  await app.waitUntil(() => status().haveData && status().samples === samples, { timeout: 10000 });
  // A file that fails adds no tab.
  await app.press("label:Open…");
  await app.waitFor("label:File path");
  await typeInto(app, "label:File path", "/no/such/capture.dsl");
  await app.press("role:button[Open]");
  await app.waitFor("Could not open capture.dsl: no such file: /no/such/capture.dsl", { timeout: 10000 });
  expect(list().length).toBe(2);
  await app.keyboard.press("escape");
  await backToFirstTab();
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
// ---- export options ----
/** Waits until the draft's choices (the fixture shows them as JSON) hold `part`. */
const choices = (app: App, part: string) =>
  app.waitUntil(() => app.texts().some((t) => t.startsWith("Choices: ") && t.includes(part)), { timeout: 5000 });
const cursorKeys = async (session: Awaited<ReturnType<typeof ready>>, samples: number[]) => {
  const keys: number[] = [];
  for (const s of samples) keys.push(await session.addCursor(s));
  return keys;
};
const clearCursors = async (session: Awaited<ReturnType<typeof ready>>) => {
  await session.clearCursors();
};
test("the Export dialog offers the range, the channels and the rows for logic data", async () => {
  const { app } = await fixture();
  const session = await capture(app);
  const traces = await session.traces();
  await app.press("label:Export Data…");
  await app.waitFor("id:files:options");
  expect(app.count("label:Export from")).toBe(1);
  expect(app.count("label:Export to")).toBe(1);
  expect(app.count("id:files:channels")).toBe(1);
  expect(app.count("label:Export rows")).toBe(1);
  // One checkbox for each logic channel that is on, all checked.
  const on = traces().filter((t) => t.kind === "logic" && t.enabled).length;
  expect(app.count("role:checkbox")).toBe(on);
  await choices(app, `"channels":null`);
  await choices(app, `"original":false`);
  // CSV has no options of its own.
  expect(app.count("id:files:format-options")).toBe(0);
}, 240000);
test("channels are chosen in the dialog, and none is an error", async () => {
  const { app } = await fixture();
  await capture(app);
  await app.press("label:Export Data…");
  await app.waitFor("label:Export channel 0");
  await app.press("label:Export channel 0");
  await app.waitUntil(() => app.texts().some((t) => t.startsWith("Choices: ") && !t.includes(`"channels":null`)), { timeout: 5000 });
  expect(app.texts().find((t) => t.startsWith("Choices: "))).toContain(`"channels":[1,2,3`);
  // Back to all: the list is left out again.
  await app.press("label:Export channel 0");
  await choices(app, `"channels":null`);
  // None: an error, and Export is off.
  const traces = await (await App.session()).traces();
  for (const t of traces().filter((t) => t.kind === "logic" && t.enabled)) await app.press(`label:Export channel ${t.index}`);
  await app.waitFor("Choose at least one channel.");
  expect(app.accessibility("role:button[Export]")?.disabled).toBe(true);
}, 240000);
test("the rows and a format's own option are set in the dialog", async () => {
  const { app } = await fixture();
  await capture(app);
  const ascii = (await App.exportFormats()).find((f) => f.id === "ascii")!;
  const width = ascii.options.find((o) => o.id === "width")!;
  await app.press("label:Export Data…");
  await app.waitFor("label:Export rows");
  await app.press("label:Export rows");
  await app.press("role:option[Every sample]");
  await choices(app, `"original":true`);
  // A format with options shows them; the others' rows control goes.
  await app.press("label:Export format");
  await app.press(`role:option[${ascii.description} (${ascii.extensions.join(", ")})]`);
  await app.waitFor(`id:files:option:width`);
  expect(app.count("label:Export rows")).toBe(0);
  await typeInto(app, `label:${width.name}`, "20");
  await choices(app, `"width"`);
  const out = tmp("ascii.txt");
  await typeInto(app, "label:Destination path", out);
  await app.press("role:button[Export]");
  await app.waitFor("Exported " + out.split("/").pop(), { timeout: 30000 });
}, 240000);
/** Shows the dialog on `format` (its description and extensions are the Select's item). */
const pickFormat = async (app: App, format: { description: string; extensions: string[] }) => {
  await app.press("label:Export format");
  await app.press(`role:option[${format.description} (${format.extensions.join(", ")})]`);
};
test("each format shows its own options and the formats without any show none", async () => {
  const { app } = await fixture();
  await capture(app);
  const formats = (await App.exportFormats()).filter((f) => f.logic);
  const withOptions = formats.filter((f) => f.options.length > 0);
  const without = formats.filter((f) => f.options.length === 0);
  // The demo's formats have a number (width, scale) and a text (charset) option.
  expect(withOptions.length).toBeGreaterThanOrEqual(3);
  expect(without.length).toBeGreaterThan(0);
  await app.press("label:Export Data…");
  await app.waitFor("label:Export format");
  for (const format of withOptions) {
    await pickFormat(app, format);
    await app.waitFor("id:files:format-options");
    for (const option of format.options) {
      await app.waitFor(`id:files:option:${option.id}`);
      // The label is the option's name in the app's language (English here, the core's own words).
      expect(app.count(`label:${option.name}`)).toBe(1);
    }
    expect(app.count("id:files:format-options")).toBe(1);
  }
  await pickFormat(app, without[0]);
  await closed(app, "id:files:format-options");
}, 240000);
test("a text option is typed, kept and sent with the export", async () => {
  const { app } = await fixture();
  await capture(app);
  const ascii = (await App.exportFormats()).find((f) => f.id === "ascii")!;
  await app.press("label:Export Data…");
  await app.waitFor("label:Export format");
  await pickFormat(app, ascii);
  await app.waitFor("id:files:option:charset");
  await typeInto(app, "id:files:option:charset", "_-/\\");
  await choices(app, `"charset"`);
  // A value put back to the default is not sent.
  await typeInto(app, "id:files:option:charset", ascii.options.find((o) => o.id === "charset")!.textDefault!);
  await app.waitUntil(() => !app.texts().some((t) => t.startsWith("Choices: ") && t.includes(`"charset"`)), { timeout: 5000 });
  await typeInto(app, "id:files:option:charset", "_-/\\");
  await choices(app, `"charset"`);
  const out = tmp("charset.txt");
  await typeInto(app, "label:Destination path", out);
  await app.press("role:button[Export]");
  await app.waitFor("Exported " + out.split("/").pop(), { timeout: 30000 });
}, 240000);
test("a value the core refuses fails the export with the core's error and writes nothing", async () => {
  const { app } = await fixture();
  await capture(app);
  const ascii = (await App.exportFormats()).find((f) => f.id === "ascii")!;
  await app.press("label:Export Data…");
  await app.waitFor("label:Export format");
  await pickFormat(app, ascii);
  await app.waitFor("id:files:option:width");
  // A width is a whole number of samples.
  await typeInto(app, "id:files:option:width", "1.5");
  await choices(app, `"width"`);
  const out = tmp("badwidth.txt");
  await typeInto(app, "label:Destination path", out);
  await app.press("role:button[Export]");
  await app.waitFor("Could not export " + out.split("/").pop(), { timeout: 30000 });
  expect(app.texts().some((t) => t.startsWith("Exported "))).toBe(false);
}, 240000);
test("a choice option lists the core's choices and sends the one picked", async () => {
  const { app } = await fixture();
  const session = await ready(app);
  const analog = (await App.exportFormats()).find((f) => f.analog && f.options.some((o) => o.kind === "choice"));
  expect(analog).toBeDefined();
  const digits = analog!.options.find((o) => o.kind === "choice")!;
  const status = await session.capture();
  try {
    await session.setWorkMode("analog");
    await app.waitUntil(() => app.accessibility("label:Instant Capture")?.disabled === false, { timeout: 20000 });
    await app.press("label:Instant Capture");
    await app.waitFor("Unsaved: yes", { timeout: 20000 });
    // An analog capture runs until it is stopped.
    await session.stop();
    await app.waitUntil(() => status().haveData && status().state === "stopped", { timeout: 30000 });
    await app.waitUntil(() => app.accessibility("label:Export Data…")?.disabled === false, { timeout: 10000 });
    await app.press("label:Export Data…");
    await app.waitFor("label:Export format", { timeout: 20000 });
    await pickFormat(app, analog!);
    await app.waitFor(`id:files:option:${digits.id}`, { timeout: 20000 });
    // The core's default, then another choice.
    const other = digits.choices.find((c) => c !== digits.textDefault)!;
    await app.press(`id:files:option:${digits.id}`);
    await app.press(`role:option[${other === "spec" ? "As the channel's precision" : other}]`);
    await choices(app, `"textValue":"${other}"`);
  } finally {
    if (status().state !== "stopped") {
      await session.stop().catch(() => undefined);
      await app.waitUntil(() => status().state === "stopped", { timeout: 30000 });
    }
    await session.setWorkMode("logic");
  }
}, 240000);
test("the option labels and help follow the app's language", async () => {
  const { app } = await fixture({ storage: { "pxstudio.language.v1": "zh-CN" } });
  await app.waitFor("Unsaved: no", { timeout: 150000 });
  const status = await (await App.session()).capture();
  await app.waitUntil(() => app.accessibility("label:立即采集")?.disabled === false, { timeout: 20000 });
  await app.press("label:立即采集");
  await app.waitFor("Unsaved: yes", { timeout: 10000 });
  await app.waitUntil(() => status().haveData && status().state === "stopped", { timeout: 30000 });
  await app.waitUntil(() => app.accessibility("label:导出数据…")?.disabled === false, { timeout: 5000 });
  const ascii = (await App.exportFormats()).find((f) => f.id === "ascii")!;
  await app.press("label:导出数据…");
  await app.waitFor("label:导出格式");
  await app.press("label:导出格式");
  await app.press(`role:option[${ascii.description} (${ascii.extensions.join(", ")})]`);
  await app.waitFor("label:宽度");
  await app.waitFor("label:字符集");
  await app.waitFor("每行的采样点数");
  await app.waitFor("表示 0/1 位（以及下降沿/上升沿）的字符");
}, 240000);
test("cursors give the range, and two at one sample are an error", async () => {
  const { app } = await fixture();
  const session = await capture(app);
  try {
    const status = await session.capture();
    const [a, b] = await cursorKeys(session, [1000, 3000]);
    const view = await session.viewState();
    await app.waitUntil(() => view().cursors.length === 2, { timeout: 5000 });
    const rate = status().sampleRate;
    const first = `Cursor 1 (${formatSample(1000, rate)})`;
    const second = `Cursor 2 (${formatSample(3000, rate)})`;
    await app.press("label:Export Data…");
    await app.waitFor("label:Export from");
    await app.press("label:Export from");
    await app.press(`role:option[${first}]`);
    await app.press("label:Export to");
    await app.press(`role:option[${second}]`);
    await choices(app, `"from":"${a}","to":"${b}"`);
    const out = tmp("range.csv");
    await typeInto(app, "label:Destination path", out);
    await app.press("role:button[Export]");
    await app.waitFor("Exported " + out.split("/").pop(), { timeout: 30000 });
    // Both ends at the same cursor: an error and no export.
    await app.press("label:Export Data…");
    await app.waitFor("label:Export from");
    await app.press("label:Export from");
    await app.press(`role:option[${first}]`);
    await app.press("label:Export to");
    await app.press(`role:option[${first}]`);
    await app.waitUntil(() => app.texts().some((t) => t.startsWith("Data range error")), { timeout: 5000 });
    expect(app.accessibility("role:button[Export]")?.disabled).toBe(true);
  } finally {
    await clearCursors(session);
  }
}, 240000);
test("Cancel on the progress card stops an export and says so without an error", async () => {
  const { app } = await fixture();
  await capture(app);
  await app.press("label:Export Data…");
  await app.waitFor("label:Destination path");
  // Every sample, the longest write the demo's data gives.
  await app.press("label:Export rows");
  await app.press("role:option[Every sample]");
  const out = tmp("cancel.csv");
  await typeInto(app, "label:Destination path", out);
  await app.press("role:button[Export]");
  // The card shows Cancel while the write runs, a moment even for the demo's short data.
  await app.waitFor("id:files:cancel", { timeout: 30000 });
  await app.press("id:files:cancel");
  await app.waitFor("Export cancelled", { timeout: 30000 });
  await closed(app, "id:files:task");
  // No error card.
  expect(app.texts().some((t) => t.startsWith("Could not export"))).toBe(false);
}, 240000);
