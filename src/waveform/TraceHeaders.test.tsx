// The trace headers over the demo device (one core per test process: tests run
// in order and put back what they change), and the layout they share with the
// lanes: `layoutLanes`, `channelHeights`.
import { expect, open, test } from "nsh/test";
import { App, type DecoderState, type TraceInfo } from "pxstudio-core";
import { parseHex } from "../ui";
import { defaultLaneSizes, layoutLanes } from "./lanes";
import { channelHeights, parseChoices } from "./rows";

const trace = (index: number, extra: Partial<TraceInfo> = {}): TraceInfo => ({
  index,
  name: `D${index}`,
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
  expect(parseChoices('{"heights":{"0":2,"3":8,"5":"auto","6":3}}')).toEqual({ 0: 2, 3: 8 });
  expect(parseChoices("nonsense")).toEqual({});
  expect(parseChoices(null)).toEqual({});
  expect(parseHex("#E5484D")).toBe("#e5484d");
  expect(parseHex("0090ff")).toBe("#0090ff");
  expect(parseHex("#0090ff80")).toBe("#0090ff");
  expect(parseHex("#09f")).toBeNull();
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
});
