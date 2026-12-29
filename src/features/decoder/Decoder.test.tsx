// The Decoders panel and the Protocol list, on the demo device's "protocol"
// pattern (I²C, UART, SPI and CAN-FD traffic, and the pattern's four decoders
// at start). The core is one per process: tests run in order and put back
// what they change.
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";
import { baseName } from "../files/names";
import { tempPath } from "../files/testing/constants";
import { defaultRows, protocolFileName } from "./ProtocolExport";
import { formatSample, plain } from "./spec";
// A removal made here is not an event the app's own copy of the decoder list hears (the app is one realm, and its
// own calls settle its state), so tests remove decoders through the app's buttons, and a leftover from a failed
// test is removed before the app opens.
const shell = async () => {
  try {
    const session = await App.session();
    for (const d of (await session.decoders())()) await session.removeDecoder(d.instanceId);
  } catch {
    // No core yet: nothing to clean.
  }
  return open("../../../App.tsx", { platform: "macos", width: 1280, height: 800 });
};
// The app as it starts, for the first test: asking for the session (shell's cleanup) starts the core and would
// remove the demo's own decoders before the app opens.
const fresh = () => open("../../../App.tsx", { platform: "macos", width: 1280, height: 800 });
type Session = Awaited<ReturnType<typeof App.session>>;
const ready = async (app: Awaited<ReturnType<typeof shell>>) => {
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  await app.waitUntil(() => app.accessibility("label:Sample rate")?.disabled === false, { timeout: 10000 });
  const decoders = await session.decoders();
  const view = await session.viewState();
  return { session, decoders, view };
};
// A capture of the protocol pattern, and every decoder gone, as a test starts.
const capture = async (session: Session) => {
  const config = await session.sampleConfig();
  const before = config().pattern ?? "";
  await session.setDemoPattern("protocol");
  await session.start();
  await session.waitForCapture();
  return before;
};
const openDecoders = async (app: Awaited<ReturnType<typeof shell>>) => {
  await app.press("role:tab[Decoders]");
  await app.waitUntil(() => app.accessibility("role:tab[Decoders]")?.selected === true);
  await app.waitFor("id:decoder:add");
};
const choose = async (app: Awaited<ReturnType<typeof shell>>, name: string) => {
  await app.press("id:decoder:add");
  await app.waitFor("role:listbox[Decoder list]");
  await app.type("Search decoders", name);
  await app.press(`role:option[${name}]`);
  await app.waitFor("id:decoder:new");
};
test("the demo starts with its four decoders, and a capture decodes every one", async () => {
  const app = await fresh();
  const { session, decoders } = await ready(app);
  await openDecoders(app);
  const names = ["1:I²C", "1:UART", "1:SPI", "CAN-FD"];
  await app.waitUntil(() => decoders().length === 4, { timeout: 10000 });
  expect(decoders().map((d) => plain(d.name))).toEqual(names);
  for (const d of decoders()) await app.waitFor(`id:decoder:${d.instanceId}`);
  expect(decoders().map((d) => app.accessibility(`id:decoder:${d.instanceId}`)?.label)).toEqual(names);
  expect(app.texts()).toContain("4 added");
  const i2c = decoders()[0].instanceId;
  expect(app.shows(`id:decoder:${i2c}:stack >> text:24xx EEPROM`)).toBe(true);
  const pattern = await capture(session);
  await session.waitForDecoders();
  const count = (id: string) => {
    const match = /^(\d+) annotations?$/.exec(app.accessibility(`id:decoder:${id}:state`)?.name ?? "");
    return match ? Number(match[1]) : 0;
  };
  await app.waitUntil(() => decoders().every((d) => count(d.instanceId) > 0), { timeout: 20000 });
  await session.setDemoPattern(pattern);
}, 240000);
// ---- the demo's decoders on their cards: channels, waveform rows, layer settings, Locate ----
// These run right after the first test, which leaves the demo's four decoders and a decoded capture; the app opens
// without the cleanup of shell(). Should an earlier test have changed them, a pattern switch brings them back.
const DEMO = ["1:I²C", "1:UART", "1:SPI", "CAN-FD"];
const demo = async () => {
  const app = await fresh();
  const r = await ready(app);
  if (r.decoders().map((d) => plain(d.name)).join() !== DEMO.join()) {
    await r.session.setDemoPattern("random");
    await r.session.setDemoPattern("protocol");
    await app.waitUntil(() => r.decoders().length === 4, { timeout: 10000 });
  }
  // A pattern call keeps the decoders and their annotations but drops the samples; a capture brings them back, so a
  // change decodes again (and the test's copy of the decoder list hears it).
  if (!(await r.session.waitForCapture()).haveData) {
    await r.session.start();
    await r.session.waitForCapture();
  }
  await r.session.waitForDecoders();
  return { app, ...r };
};
test("the demo's cards show the channels each decoder runs with", async () => {
  const { app, decoders } = await demo();
  await openDecoders(app);
  const line = (n: number) => app.accessibility(`id:decoder:${decoders()[n].instanceId}:channels`)?.name ?? "";
  await app.waitUntil(() => line(0) !== "", { timeout: 10000 });
  expect(line(0)).toBe("SCL → 1 · I²C SCL, SDA → 0 · I²C SDA");
  expect(line(1)).toBe("RX → 5 · UART RX");
  expect(line(3)).toBe("CAN FD → 9 · CAN-FD CAN FD");
  expect(app.texts()).toContain("SCL → 1 · I²C SCL, SDA → 0 · I²C SDA");
}, 240000);
test("the I²C Rows popover has a section per layer with the demo's row flags", async () => {
  const { app, decoders } = await demo();
  await openDecoders(app);
  const i2c = decoders()[0];
  await app.press("label:Rows of 1:I²C");
  await app.waitFor(`id:decoder:${i2c.instanceId}:rows`);
  expect(app.shows(`id:decoder:${i2c.instanceId}:rows >> text:24xx EEPROM`)).toBe(true);
  const lane = (layer: number, name: string) => i2c.lanes.find((l) => l.layer === layer && l.title.endsWith(`: ${name}`))!;
  const checked = (index: number) => app.accessibility(`id:decoder:${i2c.instanceId}:lane:${index}`)?.checked;
  expect(checked(lane(1, "Fields").index)).toBe("false");
  expect(checked(lane(1, "Operations").index)).toBe("true");
  expect(app.count("label:Show row Fields")).toBe(1);
  expect(app.accessibility(`id:decoder:${i2c.instanceId}:layer:0`)?.checked).toBe("true");
  expect(app.accessibility(`id:decoder:${i2c.instanceId}:layer:1`)?.checked).toBe("true");
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.count(`id:decoder:${i2c.instanceId}:rows`) === 0);
}, 240000);
test("a row's checkbox and a layer's switch show and hide them on the waveform", async () => {
  const { app, decoders } = await demo();
  await openDecoders(app);
  const id = decoders()[0].instanceId;
  const shown = decoders()[0].lanes.find((l) => l.layer === 0 && l.shown)!;
  const laneShown = () => decoders()[0].lanes.find((l) => l.index === shown.index)?.shown;
  await app.press("label:Rows of 1:I²C");
  await app.waitFor(`id:decoder:${id}:rows`);
  try {
    await app.press(`id:decoder:${id}:lane:${shown.index}`);
    await app.waitUntil(() => laneShown() === false, { timeout: 10000 });
    await app.waitUntil(() => app.accessibility(`id:decoder:${id}:lane:${shown.index}`)?.checked === "false");
    await app.press(`id:decoder:${id}:lane:${shown.index}`);
    await app.waitUntil(() => laneShown() === true, { timeout: 10000 });
    // The 24xx EEPROM layer: hidden, its rows' checkboxes are off.
    const eeprom = decoders()[0].lanes.find((l) => l.layer === 1)!;
    await app.press(`id:decoder:${id}:layer:1`);
    await app.waitUntil(() => decoders()[0].stack[0].shown === false, { timeout: 10000 });
    await app.waitUntil(() => app.accessibility(`id:decoder:${id}:lane:${eeprom.index}`)?.disabled === true);
    expect(decoders()[0].shown).toBe(true);
    await app.press(`id:decoder:${id}:layer:1`);
    await app.waitUntil(() => decoders()[0].stack[0].shown === true, { timeout: 10000 });
    await app.waitUntil(() => app.accessibility(`id:decoder:${id}:lane:${eeprom.index}`)?.disabled !== true);
  } finally {
    if (laneShown() === false) await (await App.session()).setDecoderLaneShown(id, shown.index, true);
    if (decoders()[0].stack[0].shown === false) await (await App.session()).setDecoderLayerShown(id, 1, true);
    await app.keyboard.press("escape");
  }
}, 240000);
test("a stacked layer's settings are edited on the card and applied", async () => {
  const { app, session, decoders } = await demo();
  await openDecoders(app);
  const id = decoders()[0].instanceId;
  expect(decoders()[0].stack[0].options.addr_counter).toBe(0);
  try {
    await app.press("label:Settings of 24xx EEPROM");
    await app.waitFor(`id:decoder:${id}:layer:1:edit:editor`);
    // One editor per card: the decoder's own is closed.
    expect(app.count(`id:decoder:${id}:edit:editor`)).toBe(0);
    const field = `id:decoder:${id}:layer:1:edit:option:addr_counter`;
    expect(app.value(field)).toBe("0");
    await app.clear(field);
    await app.type(field, "16");
    await app.submit(field);
    await app.press(`id:decoder:${id}:layer:1:apply`);
    await app.waitUntil(() => app.count(`id:decoder:${id}:layer:1:edit:editor`) === 0);
    await app.waitUntil(() => decoders()[0].stack[0].options.addr_counter === 16, { timeout: 10000 });
    await session.waitForDecoders();
    expect(decoders()[0].stack[0].options.addr_counter).toBe(16);
    expect(decoders()[0].error ?? null).toBeNull();
  } finally {
    await session.updateStackedDecoder(id, 0, { addr_counter: 0 });
    await session.waitForDecoders();
  }
  expect(decoders()[0].stack[0].options.addr_counter).toBe(0);
}, 240000);
test("Locate selects the annotation at the view's left edge in the list and leaves the view where it is", async () => {
  const { app, session, decoders, view } = await demo();
  const id = decoders()[0].instanceId;
  const rate = (await session.waitForCapture()).sampleRate;
  await app.press("label:Lists");
  await app.press("role:tab[Protocol]");
  await app.waitFor("role:grid[Annotations]", { timeout: 10000 });
  await app.press("id:protocol:row");
  await app.press("role:option[All rows]");
  const total = (await session.annotations({ instanceId: id, order: "time", limit: 1 })).total;
  expect(total).toBeGreaterThan(100);
  const target = (await session.annotations({ instanceId: id, order: "time", offset: Math.floor(total * 0.8), limit: 1 })).items[0];
  const start = formatSample(target.start, rate);
  await app.waitFor(`${total} annotations`, { timeout: 10000 });
  expect(app.texts()).not.toContain(start);
  const pad = Math.max((target.end - target.start) * 0.25, 4);
  await session.showRegion(Math.max(0, target.start - pad), target.end + pad);
  await app.waitUntil(() => view().offsetSamples > 0 && view().offsetSamples <= target.start, { timeout: 5000 });
  const offset = view().offsetSamples;
  await app.waitUntil(() => app.enabled("id:protocol:locate"), { timeout: 5000 });
  await app.press("id:protocol:locate");
  await app.waitUntil(() => app.texts().includes(start), { timeout: 10000 });
  expect(view().offsetSamples).toBe(offset);
  await session.zoomFit(false);
  await app.press("role:tab[Decoders]");
}, 240000);
test("the add popover lists decoders without C/Py tags", async () => {
  const app = await shell();
  await ready(app);
  await openDecoders(app);
  await app.press("id:decoder:add");
  await app.waitFor("role:listbox[Decoder list]");
  expect(app.count("role:option")).toBeGreaterThan(5);
  expect(app.count("role:option[24xx EEPROM]")).toBe(1);
  expect(app.texts().some((t) => /\((C|Py)\)/.test(t))).toBe(false);
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.count("role:listbox[Decoder list]") === 0);
}, 180000);
test("typing in the popover filters the list, and a choice opens an inline card", async () => {
  const app = await shell();
  await ready(app);
  await openDecoders(app);
  await app.press("id:decoder:add");
  await app.waitFor("role:listbox[Decoder list]");
  const all = app.count("role:option");
  await app.type("Search decoders", "uart");
  await app.waitUntil(() => app.count("role:option") < all);
  expect(app.count("role:option[UART]")).toBe(1);
  // The long name matches too.
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.count("role:listbox[Decoder list]") === 0);
  await app.press("id:decoder:add");
  await app.waitFor("role:listbox[Decoder list]");
  await app.type("Search decoders", "Asynchronous");
  await app.waitUntil(() => app.count("role:option[UART]") === 1 && app.count("role:option") < all);
  await app.press("role:option[UART]");
  await app.waitFor("id:decoder:new");
  // The popover closed and nothing modal is open.
  await app.waitUntil(() => app.count("role:listbox[Decoder list]") === 0);
  expect(app.dialogs().length).toBe(0);
  expect(app.texts()).toContain("Universal Asynchronous Receiver/Transmitter");
  await app.press("id:decoder:new:cancel");
  await app.waitUntil(() => app.count("id:decoder:new") === 0);
}, 180000);
test("a required channel left empty shows inline and keeps Add off", async () => {
  const app = await shell();
  await ready(app);
  await openDecoders(app);
  await choose(app, "I²C");
  // The channels named SDA and SCL are suggested.
  expect(app.enabled("id:decoder:new:add")).toBe(true);
  expect(app.count("id:decoder:new:missing")).toBe(0);
  await app.press("id:decoder:new:channel:scl");
  await app.press("role:option[Not assigned]");
  await app.waitFor("id:decoder:new:missing");
  expect(app.texts().some((t) => t.startsWith("Assign") && t.includes("to decode"))).toBe(true);
  expect(app.enabled("id:decoder:new:add")).toBe(false);
  expect(app.dialogs().length).toBe(0);
  await app.press("id:decoder:new:channel:scl");
  await app.press("role:option[1 · SCL]");
  await app.waitUntil(() => app.count("id:decoder:new:missing") === 0);
  expect(app.enabled("id:decoder:new:add")).toBe(true);
  await app.press("id:decoder:new:cancel");
}, 180000);
test("adding a decoder decodes the capture and shows its state; removing it clears the card", async () => {
  const app = await shell();
  const { session, decoders } = await ready(app);
  const pattern = await capture(session);
  await openDecoders(app);
  await choose(app, "I²C");
  await app.press("id:decoder:new:add");
  await app.waitUntil(() => decoders().length === 1, { timeout: 10000 });
  await session.waitForDecoders();
  const id = decoders()[0].instanceId;
  await app.waitFor(`id:decoder:${id}`);
  await app.waitUntil(() => app.texts().some((t) => /^\d+ annotations?$/.test(t)), { timeout: 20000 });
  expect(decoders()[0].name).toBe("I²C");
  expect(app.texts()).toContain("I²C");
  expect(decoders()[0].error ?? null).toBeNull();
  expect(app.count("id:decoder:new")).toBe(0);
  expect(app.texts()).toContain("1 added");
  await app.press("label:Remove I²C");
  await app.waitUntil(() => app.count(`id:decoder:${id}`) === 0);
  await app.waitFor("No decoders");
  await session.setDemoPattern(pattern);
}, 240000);
test("a decoder that cannot run shows its error on the card", async () => {
  const app = await shell();
  const { session, decoders } = await ready(app);
  const pattern = await capture(session);
  await openDecoders(app);
  // UART with no channel: the core reports it as an error of the decoder.
  const id = await session.addDecoder({ id: "uart_c", channels: {} });
  await session.waitForDecoders();
  await app.waitFor(`id:decoder:${id}:error`, { timeout: 10000 });
  expect(app.texts()).toContain("Error");
  expect(decoders()[0].error).toBeTruthy();
  await app.press("label:Remove UART");
  await app.waitUntil(() => app.count(`id:decoder:${id}`) === 0);
  await session.setDemoPattern(pattern);
}, 240000);
test("the protocol list pages a decoder's annotations and a selected row shows its region", async () => {
  const app = await shell();
  const { session, decoders, view } = await ready(app);
  const pattern = await capture(session);
  const id = await session.addDecoder({ id: "uart_c", channels: { rx: 5 }, options: { baudrate: 115200 } });
  await session.waitForDecoders();
  await app.press("label:Lists");
  await app.waitFor("role:tab[Protocol]");
  await app.waitFor("role:grid[Annotations]", { timeout: 10000 });
  const state = decoders().find((d) => d.instanceId === id)!;
  const first = state.rows.find((r) => r.count > 0)!;
  await app.waitFor(`${first.count} annotations`, { timeout: 10000 });
  expect(app.count("role:columnheader[Annotation]")).toBe(1);
  const page = await session.annotations({ instanceId: id, row: first.index, limit: 1 });
  expect(page.total).toBe(first.count);
  await session.zoomFit(false);
  const fit = view().samplesPerPixel;
  await app.waitFor(page.items[0].texts[0]);
  await app.press(`${page.items[0].texts[0]} >> nth=0`);
  await app.waitUntil(() => view().samplesPerPixel < fit, { timeout: 5000 });
  // The other rows are one choice away.
  const everything = state.rows.reduce((n, r) => n + r.count, 0);
  await app.press("id:protocol:row");
  await app.press("role:option[All rows]");
  await app.waitFor(`${everything} annotations`);
  await app.press("role:tab[Decoders]");
  await app.press("label:Remove UART");
  await app.waitFor("No decoders");
  await app.press("label:Lists");
  await session.setDemoPattern(pattern);
}, 240000);
test("the list follows the chosen decoder and falls back to its empty state", async () => {
  const app = await shell();
  const { session } = await ready(app);
  const pattern = await capture(session);
  await app.press("label:Lists");
  await app.waitFor("role:tab[Protocol]");
  await app.waitFor("No decoders");
  await session.addDecoder({ id: "uart_c", channels: { rx: 5 } });
  await session.addDecoder({ id: "i2c_c", channels: { sda: 0, scl: 1 } });
  await session.waitForDecoders();
  await app.waitFor("id:protocol:decoder");
  await app.press("id:protocol:decoder");
  await app.press("role:option[I²C]");
  await app.waitUntil(() => app.texts().some((t) => t.startsWith("I²C: ")), { timeout: 10000 });
  await app.press("role:tab[Decoders]");
  await app.press("label:Remove UART");
  await app.press("label:Remove I²C");
  await app.waitFor("0 added");
  expect(app.texts()).toContain("No decoders");
  await app.press("label:Lists");
  await session.setDemoPattern(pattern);
}, 240000);
test("settings are edited inline and applying keeps the decoder where it is", async () => {
  const app = await shell();
  const { session, decoders } = await ready(app);
  const pattern = await capture(session);
  await openDecoders(app);
  await choose(app, "UART");
  await app.press("id:decoder:new:channel:rx");
  await app.press("role:option[5 · UART]");
  await app.press("id:decoder:new:add");
  await app.waitUntil(() => decoders().length === 1, { timeout: 10000 });
  const before = decoders()[0].instanceId;
  // A second decoder after it: Apply on the first must not move it behind.
  const second = await session.addDecoder({ id: "i2c_c", channels: { sda: 0, scl: 1 } });
  await session.waitForDecoders();
  expect(decoders().map((d) => d.instanceId)).toEqual([before, second]);
  await app.press("label:Settings of UART");
  await app.waitFor(`id:decoder:${before}:edit:editor`);
  // The settings it runs with are what the editor shows.
  expect(app.accessibility("label:RX channel")?.value).toBe("5 · UART RX");
  await app.press(`id:decoder:${before}:edit:option:parity`);
  await app.press("role:option[even]");
  await app.press(`id:decoder:${before}:apply`);
  await app.waitUntil(() => decoders()[0].options.parity === "even", { timeout: 10000 });
  await session.waitForDecoders();
  expect(decoders().map((d) => d.instanceId)).toEqual([before, second]);
  expect(decoders()[0].error ?? null).toBeNull();
  expect(decoders()[0].name).toBe("UART");
  expect(decoders()[0].channels).toEqual({ rx: 5 });
  await app.waitUntil(() => app.count(`id:decoder:${before}:edit:editor`) === 0);
  // Opened again, the editor shows the applied value.
  await app.press("label:Settings of UART");
  await app.waitFor(`id:decoder:${before}:edit:editor`);
  expect(app.accessibility("label:Parity")?.value).toBe("even");
  await app.press("label:Cancel");
  await app.waitUntil(() => app.count(`id:decoder:${before}:edit:editor`) === 0);
  await app.press("label:Remove UART");
  await app.press("label:Remove I²C");
  await app.waitFor("0 added");
  await session.setDemoPattern(pattern);
}, 240000);
test("a decoder restored from a session file opens its editor with its saved values", async () => {
  const app = await shell();
  const { session, decoders } = await ready(app);
  const pattern = await capture(session);
  await openDecoders(app);
  const saved = JSON.stringify([{ id: "uart", channel: [{ rx: 5 }], options: { baudrate: "9600", parity: "odd" } }]);
  const results = await session.loadDecoders(saved);
  expect(results[0].missingChannels).toBe(false);
  await app.waitUntil(() => decoders().length === 1, { timeout: 10000 });
  const id = decoders()[0].instanceId;
  await session.waitForDecoders();
  expect(decoders()[0].channels).toEqual({ rx: 5 });
  expect(decoders()[0].options.baudrate).toBe(9600);
  expect(decoders()[0].options.parity).toBe("odd");
  await app.waitFor(`id:decoder:${id}`, { timeout: 10000 });
  await app.press("label:Settings of UART");
  await app.waitFor(`id:decoder:${id}:edit:editor`);
  expect(app.accessibility("label:RX channel")?.value).toBe("5 · UART RX");
  expect(app.accessibility("label:Parity")?.value).toBe("odd");
  expect(app.value("label:Baud rate")).toBe("9600");
  await app.press("label:Cancel");
  await app.press("label:Remove UART");
  await app.waitFor("0 added");
  await session.setDemoPattern(pattern);
}, 240000);
test("a restored decoder with a required channel missing opens its editor on the card, with no modal", async () => {
  const app = await shell();
  const { session, decoders } = await ready(app);
  const pattern = await capture(session);
  await openDecoders(app);
  const results = await session.loadDecoders(JSON.stringify([{ id: "i2c", channel: [{ sda: 0 }], options: {} }]));
  expect(results[0].missingChannels).toBe(true);
  await app.waitUntil(() => decoders().length === 1, { timeout: 10000 });
  const before = decoders()[0].instanceId;
  await app.waitFor(`id:decoder:${before}:state`);
  expect(app.texts()).toContain("Needs channel");
  // The editor is open at once, and nothing blocks the window.
  await app.waitFor(`id:decoder:${before}:edit:editor`);
  expect(app.dialogs().length).toBe(0);
  // The channels named like the decoder's are suggested; unassigned, Apply stays off.
  expect(app.enabled(`id:decoder:${before}:apply`)).toBe(true);
  await app.press(`id:decoder:${before}:edit:channel:scl`);
  await app.press("role:option[Not assigned]");
  await app.waitUntil(() => !app.enabled(`id:decoder:${before}:apply`));
  await app.press(`id:decoder:${before}:edit:channel:scl`);
  await app.press("role:option[1 · SCL]");
  await app.waitUntil(() => app.enabled(`id:decoder:${before}:apply`));
  await app.press(`id:decoder:${before}:apply`);
  await app.waitUntil(() => decoders()[0]?.missingChannels === false, { timeout: 10000 });
  await session.waitForDecoders();
  expect(decoders().map((d) => d.instanceId)).toEqual([before]);
  expect(decoders()[0].channels).toEqual({ sda: 0, scl: 1 });
  await app.waitUntil(() => app.texts().some((t) => /^\d+ annotations?$/.test(t)), { timeout: 20000 });
  await app.press("label:Remove I²C");
  await app.waitFor("0 added");
  await session.setDemoPattern(pattern);
}, 240000);
// ---- stacking, decode range and keyword search ----
test("a decoder that reads I²C is stacked from the Add popover, and its layer is removed from the card", async () => {
  const app = await shell();
  const { session, decoders } = await ready(app);
  const pattern = await capture(session);
  await openDecoders(app);
  // Nothing to stack on yet: the card says what to add first, and Add stays off.
  await choose(app, "24xx EEPROM");
  await app.waitFor("id:decoder:new:stack-none");
  expect(app.enabled("id:decoder:new:add")).toBe(false);
  await app.press("id:decoder:new:cancel");
  const id = await session.addDecoder({ id: "i2c_c", channels: { sda: 0, scl: 1 } });
  await session.waitForDecoders();
  await app.waitFor(`id:decoder:${id}`);
  await choose(app, "24xx EEPROM");
  expect(app.count("id:decoder:new:stack-none")).toBe(0);
  expect(app.count("id:decoder:new:channel:sda")).toBe(0);
  expect(app.enabled("id:decoder:new:add")).toBe(false);
  await app.press("id:decoder:new:stack-on");
  await app.press("role:option[I²C]");
  await app.waitUntil(() => app.enabled("id:decoder:new:add"));
  await app.press("id:decoder:new:add");
  await app.waitUntil(() => decoders()[0]?.stack.length === 1, { timeout: 20000 });
  await session.waitForDecoders();
  // One decoder with a layer, not two decoders.
  expect(decoders()).toHaveLength(1);
  expect(decoders()[0].instanceId).toBe(id);
  expect(decoders()[0].stack[0].decoderId).toBe("eeprom24xx_c");
  expect(decoders()[0].error ?? null).toBeNull();
  await app.waitFor(`id:decoder:${id}:stack:0`);
  expect(app.texts()).toContain("24xx EEPROM");
  await app.press("label:Remove 24xx EEPROM from I²C");
  await app.waitUntil(() => decoders()[0]?.stack.length === 0, { timeout: 20000 });
  await app.waitUntil(() => app.count(`id:decoder:${id}:stack:0`) === 0);
  expect(decoders()).toHaveLength(1);
  await app.press("label:Remove I²C");
  await app.waitFor("No decoders");
  await session.setDemoPattern(pattern);
}, 240000);
test("Decode between cursors needs two cursors, decodes that range, and Whole capture clears it", async () => {
  const app = await shell();
  const { session, decoders } = await ready(app);
  const pattern = await capture(session);
  const id = await session.addDecoder({ id: "i2c_c", channels: { sda: 0, scl: 1 } });
  await session.waitForDecoders();
  await openDecoders(app);
  await app.waitFor(`id:decoder:${id}:range-cursors`);
  const sum = () => decoders()[0].rows.reduce((n, r) => n + r.count, 0);
  const whole = sum();
  expect(whole).toBeGreaterThan(0);
  // No cursor: the button is off and says why.
  expect(app.enabled(`id:decoder:${id}:range-cursors`)).toBe(false);
  expect(app.accessibility("label:Decode between cursors: place two cursors first")?.disabled).toBe(true);
  const { samples } = await session.waitForCapture();
  const from = Math.floor(samples * 0.3);
  const to = Math.floor(samples * 0.7);
  // Added in the wrong order: the range is the earlier to the later.
  const later = await session.addCursor(to);
  expect(app.enabled(`id:decoder:${id}:range-cursors`)).toBe(false);
  const earlier = await session.addCursor(from);
  try {
    await app.waitUntil(() => app.enabled(`id:decoder:${id}:range-cursors`), { timeout: 10000 });
    await app.press(`id:decoder:${id}:range-cursors`);
    await app.waitUntil(() => decoders()[0]?.range != null, { timeout: 20000 });
    await session.waitForDecoders();
    expect(decoders()[0].range).toEqual({ start: from, end: to });
    expect(sum()).toBeLessThan(whole);
    await app.waitFor(`id:decoder:${id}:range-shown`);
    await app.press(`id:decoder:${id}:range-whole`);
    await app.waitUntil(() => decoders()[0]?.range == null, { timeout: 20000 });
    await session.waitForDecoders();
    expect(sum()).toBe(whole);
    await app.waitUntil(() => app.count(`id:decoder:${id}:range-shown`) === 0);
  } finally {
    await session.removeCursor(later);
    await session.removeCursor(earlier);
  }
  await app.press("label:Remove I²C");
  await app.waitFor("No decoders");
  await session.setDemoPattern(pattern);
}, 240000);
test("a keyword is counted in the protocol list and Next and Previous move the waveform to the matches", async () => {
  const app = await shell();
  const { session, decoders, view } = await ready(app);
  const pattern = await capture(session);
  const id = await session.addDecoder({ id: "uart_c", channels: { rx: 5 }, options: { baudrate: 115200 } });
  await session.waitForDecoders();
  await app.press("label:Lists");
  await app.waitFor("role:tab[Protocol]");
  await app.waitFor("role:grid[Annotations]", { timeout: 10000 });
  await app.press("id:protocol:row");
  await app.press("role:option[All rows]");
  // The all-rows list reads in time.
  const all = await session.annotations({ instanceId: id, order: "time", limit: 10000 });
  expect(all.items.length).toBe(decoders()[0].rows.reduce((n, r) => n + r.count, 0));
  expect(all.items.every((a, i) => i === 0 || all.items[i - 1].start <= a.start)).toBe(true);
  const word = (all.items[0].texts.find((t) => t.length >= 2) ?? "").slice(0, 2);
  const expected = all.items.filter((a) => a.texts.some((t) => t.toLowerCase().includes(word.toLowerCase())));
  expect(expected.length).toBeGreaterThan(0);
  const matches = (n: number, of: number) => app.texts().includes(`${n} / ${of}`);
  await session.zoomFit(false);
  const fit = view().samplesPerPixel;
  await app.type("label:Search annotations", word);
  await app.waitUntil(() => matches(0, expected.length), { timeout: 10000 });
  await app.press("id:protocol:search-next");
  await app.waitUntil(() => matches(1, expected.length));
  // The waveform shows the first match.
  await app.waitUntil(() => view().samplesPerPixel < fit, { timeout: 5000 });
  const first = view().offsetSamples;
  expect(first).toBeLessThanOrEqual(expected[0].start);
  await app.press("id:protocol:search-previous");
  await app.waitUntil(() => matches(expected.length, expected.length));
  await app.waitUntil(() => view().offsetSamples !== first || expected.length === 1, { timeout: 5000 });
  const last = expected[expected.length - 1];
  expect(view().offsetSamples).toBeLessThanOrEqual(last.start);
  expect(view().offsetSamples + view().samplesPerPixel * view().width).toBeGreaterThanOrEqual(last.end);
  await app.clear("label:Search annotations");
  await app.type("label:Search annotations", "no such annotation text");
  await app.waitUntil(() => app.texts().includes("No match"), { timeout: 10000 });
  await app.clear("label:Search annotations");
  await app.press("role:tab[Decoders]");
  await app.press("label:Remove UART");
  await app.waitFor("No decoders");
  await app.press("label:Lists");
  await session.setDemoPattern(pattern);
}, 240000);
// ---- protocol list export ----
test("the protocol list's rows default to the shown row, the file name is PXTOOL's", () => {
  const state = {
    instanceId: "a",
    rows: [
      { index: 0, title: "samples", count: 0 },
      { index: 1, title: "data", count: 5 },
      { index: 8, title: "signs", count: 3 },
    ],
  } as Parameters<typeof defaultRows>[0];
  expect(defaultRows(state, 8)).toEqual([8]);
  expect(defaultRows(state, null)).toEqual([1, 8]);
  // A row without annotations is not a default.
  expect(defaultRows(state, 0)).toEqual([1, 8]);
  expect(protocolFileName(new Date(2024, 0, 2, 3, 4, 5), "csv")).toBe("decoder-240102-030405.csv");
});
test("Export in the Protocol panel writes the chosen rows through the save dialog and the progress card", async () => {
  try {
    const s = await App.session();
    for (const d of (await s.decoders())()) await s.removeDecoder(d.instanceId);
  } catch {
    // No core yet.
  }
  const asked: { title?: string | null; fileName?: string | null; filters?: unknown }[] = [];
  const out = tempPath(`pxstudio-protocol-${Date.now().toString(36)}`);
  const app = await open("../../../App.tsx", {
    platform: "macos",
    width: 1280,
    height: 800,
    modules: {
      "nsh/desktop": {
        "FileDialog.saveFile": async (o: { title?: string | null; fileName?: string | null; filters?: unknown }) => {
          asked.push(o);
          return out;
        },
      },
    },
  });
  const { session, decoders } = await ready(app);
  const pattern = await capture(session);
  // No decoder yet: nothing to export.
  await app.press("label:Lists");
  await app.waitFor("role:tab[Protocol]");
  const id = await session.addDecoder({ id: "uart_c", channels: { rx: 5 }, options: { baudrate: 115200 } });
  try {
    await session.waitForDecoders();
    await app.waitFor("label:Export protocol list", { timeout: 10000 });
    const state = decoders().find((d) => d.instanceId === id)!;
    const withData = state.rows.filter((r) => r.count > 0);
    await app.press("label:Export protocol list");
    await app.waitFor("id:protocol:export-rows");
    // The panel shows the first row with annotations: it alone is checked.
    for (const r of withData) expect(app.count(`label:Export row ${plain(r.title)}`)).toBe(1);
    expect(app.accessibility(`label:Export row ${plain(withData[0].title)}`)?.checked).toBe("true");
    if (withData.length > 1) expect(app.accessibility(`label:Export row ${plain(withData[1].title)}`)?.checked).toBe("false");
    await app.press("label:Protocol export format");
    await app.press("role:option[Text (.txt)]");
    await app.press("id:protocol:export-run");
    await app.waitFor("Exported " + baseName(out) + ".txt", { timeout: 30000 });
    expect(asked).toHaveLength(1);
    expect(asked[0].title).toBe("Export Protocol List");
    expect(asked[0].fileName).toMatch(/^decoder-\d{6}-\d{6}\.txt$/);
    expect(asked[0].filters).toEqual([{ name: "Text files", extensions: ["txt"] }]);
    // No row checked: Export… is off.
    await app.press("label:Export protocol list");
    await app.waitFor("id:protocol:export-rows");
    await app.press(`label:Export row ${plain(withData[0].title)}`);
    await app.waitUntil(() => app.accessibility("id:protocol:export-run")?.disabled === true, { timeout: 5000 });
    await app.keyboard.press("escape");
  } finally {
    await app.press("role:tab[Decoders]");
    await app.press("label:Remove UART");
    await app.waitFor("No decoders");
    await app.press("label:Lists");
    await session.setDemoPattern(pattern);
  }
}, 240000);
test("File > Export Protocol List… shows the Protocol panel and opens its export popover", async () => {
  try {
    const s = await App.session();
    for (const d of (await s.decoders())()) await s.removeDecoder(d.instanceId);
  } catch {
    // No core yet.
  }
  // Windows draws the application menu in the title bar, so the test can press it.
  const app = await open("../../../App.tsx", { platform: "windows", width: 1280, height: 800 });
  const { session } = await ready(app);
  const pattern = await capture(session);
  // No decoder: the item is there and off.
  await app.press("text:File");
  await app.waitFor("role:menuitem[Export Protocol List…]");
  expect(app.accessibility("role:menuitem[Export Protocol List…]")?.disabled).toBe(true);
  await app.keyboard.press("escape");
  await session.addDecoder({ id: "uart_c", channels: { rx: 5 }, options: { baudrate: 115200 } });
  try {
    await session.waitForDecoders();
    await app.press("text:File");
    await app.waitUntil(() => app.accessibility("role:menuitem[Export Protocol List…]")?.disabled === false, { timeout: 10000 });
    await app.press("role:menuitem[Export Protocol List…]");
    await app.waitFor("role:tab[Protocol]", { timeout: 5000 });
    await app.waitFor("id:protocol:export-rows", { timeout: 5000 });
    expect(app.count("id:protocol:export-run")).toBe(1);
    await app.keyboard.press("escape");
  } finally {
    await app.press("role:tab[Decoders]");
    await app.press("label:Remove UART");
    await app.waitFor("No decoders");
    await session.setDemoPattern(pattern);
  }
}, 240000);
test("a decoder names the channels it reads, and removing it gives back the driver's names", async () => {
  const app = await shell();
  const { session, decoders } = await ready(app);
  const pattern = await capture(session);
  const traces = await session.traces();
  await openDecoders(app);
  await choose(app, "UART");
  await app.press("id:decoder:new:channel:rx");
  await app.press("role:option[6 · 6]");
  await app.press("id:decoder:new:add");
  await app.waitUntil(() => decoders().length === 1, { timeout: 10000 });
  await session.waitForDecoders();
  // `<protocol> <channel>`; the base name stays the driver's, so a new decoder still matches by it.
  await app.waitUntil(() => traces()[6].name === "UART RX", { timeout: 10000 });
  expect(traces()[6]).toMatchObject({ baseName: "6", custom: false });
  await app.waitFor(`id:decoder:${decoders()[0].instanceId}:channels`);
  expect(app.accessibility(`id:decoder:${decoders()[0].instanceId}:channels`)?.name).toBe("RX → 6 · UART RX");
  await app.press("label:Remove UART");
  await app.waitFor("0 added");
  await app.waitUntil(() => traces()[6].name === "6", { timeout: 10000 });
  await session.setDemoPattern(pattern);
}, 240000);
