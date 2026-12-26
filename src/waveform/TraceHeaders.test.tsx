// The trace headers over the demo device (one core per test process: tests run
// in order and put back what they change), and the layout they share with the
// lanes: `layoutLanes`, `channelHeights`.
import { expect, open, test } from "nsh/test";
import { App, type DecoderState, type TraceInfo } from "pxstudio-core";
import { parseHex } from "../ui";
import { defaultLaneSizes, layoutLanes } from "./lanes";
import { channelHeights, parseChoices, scaleFor } from "./rows";
import { headerWidths, parseVisible } from "./headers";
import { channelList, decoderChannels } from "./TraceHeaders";

const trace = (index: number, extra: Partial<TraceInfo> = {}): TraceInfo => ({
  index,
  name: `D${index}`,
  baseName: `D${index}`,
  custom: false,
  kind: "logic",
  enabled: true,
  color: "#ff0000ff",
  ...extra,
});
const decoder = (rows: number): DecoderState =>
  ({
    instanceId: "spi-1",
    shown: true,
    stack: [],
    rows: Array.from({ length: rows }, (_, i) => ({ index: i, title: `Row ${i}`, count: 1 })),
    lanes: Array.from({ length: rows }, (_, i) => ({ index: i, layer: 0, title: `Row ${i}`, shown: true, count: 1 })),
  }) as unknown as DecoderState;

test("lanes take per-channel heights and stack from the ruler", () => {
  const traces = [trace(0), trace(1, { enabled: false }), trace(2, { kind: "analog" }), trace(3)];
  const plain = layoutLanes(traces, [decoder(2)]);
  expect(plain.map((l) => [l.kind, l.y, l.height])).toEqual([
    ["logic", 24, 28],
    ["analog", 52, 96],
    ["logic", 148, 28],
    ["decode", 176, 22],
    ["decode", 198, 22],
  ]);
  const tall = layoutLanes(traces, [], defaultLaneSizes, { 0: 56, 3: 224 });
  expect(tall.map((l) => [l.y, l.height])).toEqual([
    [24, 56],
    [80, 96],
    [176, 224],
  ]);
});

test("Auto shares the free height, clamped to 1X..8X; a multiplier fixes the height", () => {
  const traces = [trace(0), trace(1), trace(2)];
  // 24 ruler + 3 channels in 24 + 3 * 60.
  expect(channelHeights(traces, [], {}, 24 + 180)).toEqual({ 0: 60, 1: 60, 2: 60 });
  // Too little room: 1X. Too much: 8X.
  expect(channelHeights(traces, [], {}, 50)).toEqual({ 0: 28, 1: 28, 2: 28 });
  expect(channelHeights(traces, [], {}, 5000)).toEqual({ 0: 224, 1: 224, 2: 224 });
  // A fixed channel comes off first; unknown viewport height: Auto is 1X.
  expect(channelHeights(traces, [], { 0: 4 }, 24 + 112 + 2 * 40)).toEqual({ 0: 112, 1: 40, 2: 40 });
  expect(channelHeights(traces, [], {}, 0)).toEqual({ 0: 28, 1: 28, 2: 28 });
  // Decode lanes take their rows off the free height.
  expect(channelHeights([trace(0)], [decoder(2)], {}, 24 + 44 + 60)).toEqual({ 0: 60 });
});

test("a math lane is a fixed analog-size lane after the traces", () => {
  const traces = [trace(0), trace(1)];
  const fn = { math: { enabled: true }, xy: { enabled: false } } as never;
  const lanes = layoutLanes(traces, [decoder(1)], defaultLaneSizes, {}, fn);
  expect(lanes.map((l) => [l.kind, l.y, l.height])).toEqual([
    ["logic", 24, 28],
    ["logic", 52, 28],
    ["math", 80, 96],
    ["decode", 176, 22],
  ]);
  // The math lane's height comes off the free height before Auto shares it.
  expect(channelHeights(traces, [], {}, 24 + 96 + 2 * 50, defaultLaneSizes, true)).toEqual({ 0: 50, 1: 50 });
});
test("stored heights and hex colors are parsed strictly", () => {
  expect(parseChoices('{"heights":{"0":2,"3":8,"5":"auto","6":3.5,"7":99,"8":0.1}}')).toEqual({ 0: 2, 3: 8, 6: 3.5 });
  expect(parseChoices("nonsense")).toEqual({});
  expect(parseChoices(null)).toEqual({});
  expect(parseHex("#E5484D")).toBe("#e5484d");
  expect(parseHex("0090ff")).toBe("#0090ff");
  expect(parseHex("#0090ff80")).toBe("#0090ff");
  expect(parseHex("#09f")).toBeNull();
  expect(parseVisible(null)).toBe(true);
  expect(parseVisible("false")).toBe(false);
  expect(parseVisible("true")).toBe(true);
});

const shell = () => open("../../App.tsx", { platform: "macos", width: 1280, height: 800 });

test("headers line up with the lanes; rename, color and height reach the session", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  const traces = await session.traces();
  await app.waitUntil(() => app.layout("id:trace-header:0") !== null, { timeout: 10000 });
  const enabled = traces().filter((t) => t.enabled);
  expect(enabled.length).toBeGreaterThan(1);
  const [a, b] = enabled;
  const first = app.layout(`id:trace-header:${a.index}`)!;
  const second = app.layout(`id:trace-header:${b.index}`)!;
  const bar = app.layout("label:Trace headers")!;
  // The first row starts below the ruler, rows follow each other without gaps.
  expect(first.y - bar.y).toBe(defaultLaneSizes.top);
  expect(Math.abs(second.y - (first.y + first.height))).toBeLessThan(1.5);
  // The waveform starts at the same top as the header column.
  expect(Math.abs(app.layout("id:waveform")!.y - bar.y)).toBeLessThan(1.5);

  const original = a.name;
  try {
    // Rename: the context menu opens the field (a double click and Enter do the same).
    await app.rightClick(`id:trace-header:${a.index}`);
    await app.chooseMenuItem("Rename");
    await app.type(`label:Name of ${original}`, "x");
    await app.submit(`label:Name of ${original}`);
    await app.waitUntil(() => traces().find((t) => t.index === a.index)?.name === `${original}x`, { timeout: 5000 });
    await app.waitFor(`label:Trace header ${original}x`);

    // Color: a swatch of the picker.
    await app.press(`label:Color of ${original}x`);
    await app.press("label:Color #e5484d");
    await app.waitUntil(() => traces().find((t) => t.index === a.index)?.color.startsWith("#e5484d") === true, { timeout: 5000 });

    // Height: the context menu's Height submenu; the next row moves.
    const before = app.layout(`id:trace-header:${b.index}`)!.y;
    await app.rightClick(`id:trace-header:${a.index}`);
    const items = app.menu() ?? [];
    expect(items.map((m) => m.label)).toContain("Height > 8X");
    await app.chooseMenuItem("Height > 8X");
    await app.waitUntil(() => app.layout(`id:trace-header:${b.index}`)!.y !== before, { timeout: 5000 });
    const tall = app.layout(`id:trace-header:${a.index}`)!;
    expect(tall.height).toBe(defaultLaneSizes.logic * 8);
    expect(JSON.parse(app.storage()["waveform.rowHeights"]).heights[a.index]).toBe(8);

    // Reset All puts Auto back and clears what is stored.
    await app.rightClick(`id:trace-header:${a.index}`);
    await app.chooseMenuItem("Reset All Heights");
    await app.waitUntil(() => app.layout(`id:trace-header:${a.index}`)!.height !== tall.height, { timeout: 5000 });
    expect(JSON.parse(app.storage()["waveform.rowHeights"]).heights).toEqual({});
  } finally {
    await session.setTrace(a.index, { name: original, color: a.color });
    await app.rightClick(`id:trace-header:${a.index}`);
    await app.chooseMenuItem("Reset All Heights");
  }
  // The first start of a freshly built core takes up to a minute.
}, 180000);
test("PXTOOL's decoder channel list: runs of indexes and commas, in the decoder's channel order", () => {
  expect(channelList([1, 0])).toBe("0,1");
  expect(channelList([0, 1])).toBe("1-0");
  expect(channelList([0, 1, 2, 3])).toBe("3-0");
  expect(channelList([5])).toBe("5");
  expect(channelList([])).toBe("");
  const d = { channels: { scl: 1, sda: 0 } };
  expect(decoderChannels(d, { channels: [{ id: "scl" }, { id: "sda" }, { id: "x" }] as never })).toEqual([1, 0]);
  expect(decoderChannels(d)).toEqual([1, 0]);
});
/** The simple trigger with no condition, as the tests found it. */
const clearTrigger = async (session: Awaited<ReturnType<typeof App.session>>) => {
  const state = (await session.trigger())();
  const n = state.capabilities.channels;
  await session.setLogicTrigger({ ...state.logic, enabled: false, mode: "simple", simple: "X".repeat(n) });
};
test("a header trigger toggle sets the channel's condition as PXTOOL does, and the Trigger panel shows the same", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  const trigger = await session.trigger();
  await app.waitUntil(() => trigger().capabilities.logic && app.count("id:trace-header:2:trigger") === 1, { timeout: 10000 });
  await clearTrigger(session);
  const toggle = (c: string) => `id:trace-header:2:trigger:${c}`;
  const pressed = (c: string) => app.accessibility(toggle(c))?.pressed;
  try {
    // Five toggles in PXTOOL's order, none set.
    expect(["R", "1", "F", "0", "C"].map((c) => app.count(toggle(c)))).toEqual([1, 1, 1, 1, 1]);
    expect(pressed("R")).toBe("false");
    // A press sets the condition (and turns the trigger on); another condition replaces it.
    await app.press(toggle("R"));
    await app.waitUntil(() => trigger().logic.simple[2] === "R", { timeout: 5000 });
    expect(trigger().logic.enabled).toBe(true);
    await app.waitUntil(() => pressed("R") === "true", { timeout: 5000 });
    await app.press(toggle("0"));
    await app.waitUntil(() => trigger().logic.simple[2] === "0", { timeout: 5000 });
    await app.waitUntil(() => pressed("0") === "true" && pressed("R") === "false", { timeout: 5000 });
    // The Trigger panel lists it, and a change there shows in the header.
    await app.press("role:tab[Trigger]");
    await app.waitFor("id:trigger:panel");
    await app.waitFor("1 set");
    await app.press("label:Trigger condition of channel 2");
    await app.press("role:option[Either edge]");
    await app.waitUntil(() => pressed("C") === "true" && pressed("0") === "false", { timeout: 5000 });
    // A press on the set condition clears it (PXTOOL's NONTRIG).
    await app.press(toggle("C"));
    await app.waitUntil(() => trigger().logic.simple[2] === "X", { timeout: 5000 });
    await app.waitFor("None: captures start at once");
    expect(pressed("C")).toBe("false");
  } finally {
    await clearTrigger(session);
  }
}, 180000);
test("the toolbar's eye collapses the headers to their badges and is remembered", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  await app.waitUntil(() => app.count("id:trace-header:0:trigger") === 1, { timeout: 10000 });
  const eye = "id:capture:triggers-visible";
  expect(app.accessibility(eye)?.pressed).toBe("true");
  expect(app.layout("id:trace-headers")!.width).toBe(headerWidths.triggers);
  try {
    await app.press(eye);
    await app.waitUntil(() => app.count("id:trace-header:0:trigger") === 0, { timeout: 5000 });
    expect(app.accessibility(eye)?.pressed).toBe("false");
    expect(app.layout("id:trace-headers")!.width).toBe(headerWidths.collapsed);
    // Only the badge stays: no color, no name.
    expect(app.count("id:trace-header:0:badge")).toBe(1);
    expect(app.count("label:Color of D0")).toBe(0);
    expect(app.storage()["waveform.triggersVisible"]).toBe("false");
    // The waveform's horizontal scroll bar lines up with the narrower column.
    const scroll = app.layout("id:wave-scroll");
    if (scroll) expect(Math.abs(scroll.x - app.layout("id:waveform")!.x)).toBeLessThan(1.5);
    await app.press(eye);
    await app.waitUntil(() => app.count("id:trace-header:0:trigger") === 1, { timeout: 5000 });
    expect(app.layout("id:trace-headers")!.width).toBe(headerWidths.triggers);
    expect(app.storage()["waveform.triggersVisible"]).toBe("true");
  } finally {
    if (app.accessibility(eye)?.pressed === "false") await app.press(eye);
  }
  // A start with the setting stored off starts collapsed.
  const again = await open("../../App.tsx", { platform: "macos", width: 1280, height: 800, storage: { "waveform.triggersVisible": "false" } });
  await again.waitFor("id:status-bar", { timeout: 150000 });
  await again.waitUntil(() => again.layout("id:trace-headers")?.width === headerWidths.collapsed, { timeout: 10000 });
  expect(again.accessibility(eye)?.pressed).toBe("false");
}, 240000);
test("a decoder's header shows its name, its channels as PXTOOL lists them and a D badge", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  const decoders = await session.decoders();
  // The decoder binds its channels to a capture's: capture the demo's protocol pattern first.
  const config = await session.sampleConfig();
  const pattern = config().pattern ?? "";
  await session.setDemoPattern("protocol");
  await session.start();
  await session.waitForCapture();
  // The demo's own 1:I²C (sda 0, scl 1), the first decoder: its header stays in view while the other demo
  // decoders' rows fill in below as they decode. Without it (another pattern), one is added.
  const demo = decoders().find((x) => x.decoderId === "i2c_c" && x.channels.sda === 0 && x.channels.scl === 1);
  const id = demo?.instanceId ?? (await session.addDecoder({ id: "i2c_c", channels: { sda: 0, scl: 1 } }));
  try {
    const header = `id:trace-header:decoder:${id}`;
    await app.waitFor(header, { timeout: 10000 });
    const d = decoders().find((x) => x.instanceId === id)!;
    expect(app.accessibility(header)?.label).toBe(`Trace header ${d.name}`);
    // I²C's channels are SCL then SDA: [1, 0] reads "0,1", as in PXTOOL's demo.
    await app.waitUntil(() => app.texts().includes("0,1"), { timeout: 10000 });
    expect(app.count(`${header}:badge`)).toBe(1);
    expect(app.texts()).toContain("D");
    // Collapsed, the D badge stays.
    await app.press("id:capture:triggers-visible");
    await app.waitUntil(() => !app.texts().includes("0,1"), { timeout: 5000 });
    expect(app.count(`${header}:badge`)).toBe(1);
    await app.press("id:capture:triggers-visible");
  } finally {
    if (!demo) await session.removeDecoder(id);
    if (pattern) await session.setDemoPattern(pattern);
  }
}, 180000);
