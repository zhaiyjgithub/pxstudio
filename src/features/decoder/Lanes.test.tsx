// The decode lanes the waveform lays out from a decoder's waveform rows
// (`DecoderState.lanes`), as PXTOOL's decode trace draws them
// (DecodeTrace::paint_mid). Pure: no app, no core.
import { expect, test } from "nsh/test";
import type { DecoderLane, DecoderState, StackedDecoder } from "pxstudio-core";
import { layoutLanes } from "../../waveform/lanes";

const lane = (index: number, layer: number, title: string, shown: boolean, count: number): DecoderLane => ({
  index,
  layer,
  title,
  shown,
  count,
});
const layer = (name: string, shown: boolean): StackedDecoder => ({ decoderId: "eeprom24xx_c", name, options: {}, shown });
const decoder = (lanes: DecoderLane[], extra: Partial<DecoderState> = {}): DecoderState => ({
  instanceId: "i2c-1",
  decoderId: "i2c_c",
  name: "1:I²C",
  running: false,
  progress: 1,
  error: null,
  outOfMemory: false,
  missingChannels: false,
  channels: {},
  options: {},
  rows: [],
  stack: [],
  shown: true,
  lanes,
  range: null,
  format: "hex",
  numeric: false,
  ...extra,
});
const decodeLanes = (d: DecoderState) => layoutLanes([], [d]).map((l) => [l.kind, l.decoder, l.row, l.label]);

test("a shown lane with annotations is a decode lane; hidden and empty lanes are not", () => {
  const d = decoder([
    lane(0, 0, "I²C: Bits", false, 40),
    lane(1, 0, "I²C: Address/data", true, 12),
    lane(2, 0, "I²C: Packets", true, 0),
    lane(3, 0, "I²C: ATK signs", true, 3),
  ]);
  expect(decodeLanes(d)).toEqual([
    ["decode", "i2c-1", 1, "I²C: Address/data"],
    ["decode", "i2c-1", 3, "I²C: ATK signs"],
  ]);
});

test("a hidden stacked layer is one empty lane titled with its name", () => {
  const d = decoder(
    [lane(0, 0, "I²C: Address/data", true, 12), lane(1, 1, "24xx EEPROM: Fields", true, 4), lane(2, 1, "24xx EEPROM: Operations", true, 2)],
    { stack: [layer("24xx EEPROM", false)] },
  );
  expect(decodeLanes(d)).toEqual([
    ["decode", "i2c-1", 0, "I²C: Address/data"],
    ["decode", "i2c-1", -2, "24xx EEPROM"],
  ]);
  // Shown again, its lanes with annotations come back.
  const shown = { ...d, stack: [layer("24xx EEPROM", true)] };
  expect(decodeLanes(shown).map((l) => l[2])).toEqual([0, 1, 2]);
  // The decoder's own layer hidden: one lane named after the decoder.
  const root = { ...d, shown: false, stack: [layer("24xx EEPROM", true)] };
  expect(decodeLanes(root)).toEqual([
    ["decode", "i2c-1", -1, "1:I²C"],
    ["decode", "i2c-1", 1, "24xx EEPROM: Fields"],
    ["decode", "i2c-1", 2, "24xx EEPROM: Operations"],
  ]);
});

test("a decoder with no lane to draw keeps its first shown lane, else its name", () => {
  const d = decoder([lane(0, 0, "I²C: Bits", false, 0), lane(1, 0, "I²C: Address/data", true, 0)]);
  expect(decodeLanes(d)).toEqual([["decode", "i2c-1", 1, "I²C: Address/data"]]);
  // Every lane hidden: one empty lane named after the decoder, not a row the user turned off.
  const hidden = decoder([lane(0, 0, "I²C: Bits", false, 0), lane(1, 0, "I²C: Address/data", false, 5)]);
  expect(decodeLanes(hidden)).toEqual([["decode", "i2c-1", -1, "1:I²C"]]);
  expect(decodeLanes(decoder([]))).toEqual([]);
});
