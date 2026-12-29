// File > Import with the real core: Import Other Formats, one item per format,
// the options step, the DSView CSV detection, failures shown inline and the
// new session tab. Headless tests may not write files (no `fs` grant), so the
// core writes the fixtures: an instant capture of the demo device exported as
// a DSView CSV and as ASCII text (a file no import format reads), under the temporary folder,
// named with this run's id. The native open dialog is replaced by the test
// (Storage `fake.open`). The core is one per process: the tests share it, and
// each closes the tabs it opened.
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";
import { en } from "../../i18n/en";
import { zhCN } from "../../i18n/zh-CN";
import { fixtureHome, tempPath } from "../files/testing/constants";
import { importFormatIds } from "./formats";

const run = Date.now().toString(36);
const tmp = (name: string) => tempPath(`pxstudio-import-${run}-${name}`);
const csvPath = tmp("capture.csv");
const textPath = tmp("capture.txt");
const csvTitle = `pxstudio-import-${run}-capture`;

let written: Promise<void> | undefined;
/** The fixtures, written once by the core from an instant capture. */
const fixtures = () =>
  (written ??= (async () => {
    const session = await App.session();
    await session.start(true);
    await session.waitForCapture(60000);
    await session.export({ path: csvPath, format: "csv", original: false });
    await session.export({ path: textPath, format: "ascii" });
  })());

const fixture = async (answer: string | null, language?: string) => {
  const storage: Record<string, string> = { "fake.open": JSON.stringify(answer ? { path: answer } : {}) };
  if (language) storage["pxstudio.language.v1"] = language;
  const app = await open("./testing/Fixture.tsx", { platform: "windows", width: 1100, height: 760, storage });
  await app.waitFor("Sessions: 1", { timeout: 150000 });
  await fixtures();
  // The menu is set once the commands are enabled.
  await new Promise((r) => setTimeout(r, 500));
  return app;
};
type Page = Awaited<ReturnType<typeof fixture>>;
const sessions = (app: Page) => Number((app.texts().find((s) => s.startsWith("Sessions: ")) ?? "Sessions: 0").slice(10));
const active = (app: Page) => (app.texts().find((s) => s.startsWith("Active: ")) ?? "").slice(8);
const asked = (app: Page) => JSON.parse((app.texts().find((s) => s.startsWith("Asked: ")) ?? "Asked: null").slice(7));
/** Opens File > Import and presses `item`. */
const importItem = async (app: Page, item: string, file = "File", submenu = "Import") => {
  await app.press(`text:${file}`);
  await app.waitFor(`text:${submenu}`);
  await app.press(`text:${submenu}`);
  await app.waitFor(`text:${item}`);
  await app.press(`text:${item}`);
};
/** Scrolls the options to the sample rate, the last of CSV's. */
const toSampleRate = async (app: Page) => {
  await app.waitFor("id:import:options", { timeout: 30000 });
  await app.scroll("id:import:options", 3000);
  await app.waitFor("label:Samplerate (Hz)");
};
/** Closes every tab but the first. */
const closeImported = async () => {
  const list = (await App.sessions())();
  await App.activateSession(list[0].id);
  for (const s of list.slice(1)) await App.closeSession(s.id);
};

test("File > Import lists Import Other Formats and the 13 formats", async () => {
  const app = await fixture(null);
  await app.press("text:File");
  await app.waitFor("text:Import");
  await app.press("text:Import");
  await app.waitFor("text:Import Other Formats…");
  for (const id of importFormatIds) expect(app.texts()).toContain(`${en[`import.format.${id}`]}…`);
  await app.keyboard.press("escape");
}, 180000);

test("Import Other Formats picks the format from the extension and asks for its options", async () => {
  const app = await fixture(csvPath);
  await importItem(app, "Import Other Formats…");
  await app.waitFor("Import CSV", { timeout: 30000 });
  await toSampleRate(app);
  // The file dialog offered every format's types and started in the Open folder.
  expect(asked(app).title).toBe("Import Other Formats");
  expect(asked(app).directory).toBe(fixtureHome);
  expect(asked(app).filters[0].name).toBe("All supported files");
  // Chosen by its extension, the CSV is not a switch of format.
  expect(app.count(`text:${en["import.detectedCsv"]}`)).toBe(0);
  // Cancel creates nothing.
  await app.press("role:button[Cancel]");
  await app.waitUntil(() => app.count("Import CSV") === 0, { timeout: 5000 });
  expect(sessions(app)).toBe(1);
  // Import opens a new active tab named after the file.
  await importItem(app, "Import Other Formats…");
  await toSampleRate(app);
  await app.press("role:button[Import]");
  await app.waitFor("Sessions: 2", { timeout: 60000 });
  expect(active(app)).toBe(csvTitle);
  await app.waitFor(`Imported ${csvTitle}.csv`);
  expect(app.count("label:Samplerate (Hz)")).toBe(0);
  await closeImported();
}, 240000);

test("a DSView CSV chosen as another format is read as CSV with its presets", async () => {
  const app = await fixture(csvPath);
  await importItem(app, "VCD…");
  await app.waitFor("Import CSV", { timeout: 30000 });
  await app.waitFor(en["import.detectedCsv"]);
  // The picker offered VCD files only.
  expect(asked(app).filters).toEqual([{ name: "VCD", extensions: ["vcd"] }]);
  // The preset: the file's columns are DSView's cross data.
  await toSampleRate(app);
  await app.waitFor("label:DSView cross-data layout");
  expect(String(app.accessibility("label:DSView cross-data layout")?.checked)).toBe("true");
  await app.press("role:button[Import]");
  await app.waitFor("Sessions: 2", { timeout: 60000 });
  expect(active(app)).toBe(csvTitle);
  await closeImported();
}, 240000);

test("a format without options imports at once and a failure shows its reason inline", async () => {
  const app = await fixture(textPath);
  await importItem(app, "Tektronix isf…");
  const reasons = Object.entries(en)
    .filter(([k]) => k.startsWith("import.reason."))
    .map(([, v]) => v as string);
  await app.waitUntil(() => app.texts().some((s) => reasons.includes(s)), { timeout: 60000 });
  // No options step came first: the dialog shows only the reason, and no tab was made.
  expect(app.count("id:import:options")).toBe(0);
  expect(sessions(app)).toBe(1);
  expect(active(app)).toBe("Demo Device");
  await app.press("role:button[Cancel]");
  await app.waitUntil(() => app.texts().every((s) => !reasons.includes(s)), { timeout: 5000 });
  expect(sessions(app)).toBe(1);
}, 240000);

test("a missing file fails with the open reason and creates no tab", async () => {
  const app = await fixture(tmp("missing.wav"));
  await importItem(app, "WAV…");
  await app.waitFor(en["import.reason.openFailed"], { timeout: 60000 });
  expect(sessions(app)).toBe(1);
  await app.press("role:button[Cancel]");
}, 240000);

test("a number option that is not a whole number is refused", async () => {
  const app = await fixture(csvPath);
  await importItem(app, "CSV…");
  await toSampleRate(app);
  await app.clear("label:Samplerate (Hz)");
  await app.type("label:Samplerate (Hz)", "12x");
  await app.waitFor(en["import.invalidNumber"]);
  expect(app.accessibility("role:button[Import]")?.disabled).toBe(true);
  await app.press("role:button[Cancel]");
  expect(sessions(app)).toBe(1);
}, 240000);

test("a file no format claims is refused before the core reads it", async () => {
  const app = await fixture(tmp("notes.unknown"));
  await importItem(app, "Import Other Formats…");
  await app.waitFor(en["import.unsupported"], { timeout: 30000 });
  expect(sessions(app)).toBe(1);
}, 240000);

test("the Chinese menu names the formats", async () => {
  const app = await fixture(null, "zh-CN");
  await app.press("text:文件");
  await app.waitFor("text:导入");
  await app.press("text:导入");
  await app.waitFor("text:导入其他格式…");
  expect(app.texts()).toContain(`${zhCN["import.format.binary"]}…`);
  await app.keyboard.press("escape");
}, 180000);

test("English and Chinese have the same import texts", () => {
  const keys = (o: object) => Object.keys(o).filter((k) => k.startsWith("import.") || k === "menu.import" || k === "command.file.import");
  expect(keys(zhCN).sort()).toEqual(keys(en).sort());
  expect(keys(en).filter((k) => k.startsWith("import.format.")).length).toBe(13);
  expect(keys(en).filter((k) => k.startsWith("import.reason.")).length).toBe(11);
});
