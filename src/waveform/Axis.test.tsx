// The value axis of analog and oscilloscope lanes: what range a channel's
// setting gives its lane (`channelAxis`) and which lanes carry it.
import { expect, test } from "nsh/test";
import type { ChannelConfig, TraceInfo } from "pxstudio-core";
import { channelAxis, layoutLanes } from "./lanes";

const trace = (index: number, extra: Partial<TraceInfo> = {}): TraceInfo => ({
  index,
  name: `CH${index}`,
  baseName: `CH${index}`,
  custom: false,
  kind: "dso",
  enabled: true,
  color: "#ff0000ff",
  ...extra,
});
const config = (index: number, extra: Partial<ChannelConfig> = {}): ChannelConfig =>
  ({ index, kind: "dso", enabled: true, vdivMv: 500, offset: 128, offsetMin: 0, offsetMax: 256, ...extra }) as ChannelConfig;

test("the range is ten divisions around the zero line", () => {
  // Zero in the middle: ±2.5 V at 500 mV/div.
  expect(channelAxis(config(0))).toEqual({ min: -2.5, max: 2.5 });
  // Zero a quarter up: a quarter of the range below it.
  expect(channelAxis(config(0, { offset: 64 }))).toEqual({ min: -1.25, max: 3.75 });
  // No offset range: the middle.
  expect(channelAxis(config(0, { offsetMin: 0, offsetMax: 0 }))).toEqual({ min: -2.5, max: 2.5 });
  // No volts per division: no axis.
  expect(channelAxis(config(0, { vdivMv: 0 }))).toBeUndefined();
});

test("only enabled analog and oscilloscope lanes with a setting get an axis", () => {
  const traces = [trace(0), trace(1, { kind: "analog" }), trace(2, { kind: "logic" }), trace(3)];
  const lanes = layoutLanes(traces, [], undefined, {}, undefined, [config(0), config(1, { kind: "analog", vdivMv: 1000 }), config(2), config(3, { enabled: false })]);
  expect(lanes.map((l) => l.axis)).toEqual([{ min: -2.5, max: 2.5 }, { min: -5, max: 5 }, undefined, undefined]);
  // Without settings, no axis anywhere.
  expect(layoutLanes(traces, []).every((l) => l.axis === undefined)).toBe(true);
});
