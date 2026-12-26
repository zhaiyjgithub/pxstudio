// The Trigger panel alone in a window, on a device with the advanced and
// serial triggers: PXTOOL's demo offers the simple trigger only, so the
// Advanced and Serial forms are tested here. The fixture's session keeps
// what the panel sets and shows it as JSON; the core's own checks of these
// triggers run on hardware (docs/hardware-verification.md). Not part of
// the app.
import { mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import type { LogicTrigger, TraceInfo, TriggerState } from "pxstudio-core";
import type { Core } from "../../../store/core";
import { TriggerPanel } from "../TriggerPanel";
const CHANNELS = 16;
const blank = "X".repeat(CHANNELS);
const initial: TriggerState = {
  capabilities: {
    present: true,
    editable: true,
    logic: true,
    dso: false,
    advanced: true,
    stream: false,
    channels: CHANNELS,
    maxStages: 16,
    minPosition: 1,
    maxPosition: 90,
    dsoFields: [],
  },
  logic: {
    enabled: false,
    position: 1,
    mode: "simple",
    simple: blank,
    stages: [{ value0: blank, value1: blank, inv0: false, inv1: false, logic: "and", contiguous: false, count: 1 }],
    serial: { start: blank, stop: blank, clock: blank, dataChannel: 0, data: blank, bits: 8 },
  },
  dso: {
    position: 50,
    source: "auto",
    slope: "rising",
    channel: 0,
    margin: 0,
    holdoffNs: 0,
    level: 0,
    levelMin: 0,
    levelMax: 0,
  },
} as unknown as TriggerState;
const traces: TraceInfo[] = Array.from({ length: CHANNELS }, (_, index) => ({
  index,
  name: String(index),
  baseName: String(index),
  custom: false,
  kind: "logic",
  enabled: true,
  color: "",
})) as unknown as TraceInfo[];
function Fixture() {
  const state = signal(initial);
  const session = {
    setLogicTrigger: async (logic: LogicTrigger) => state.set({ ...state(), logic }),
  };
  const core = {
    trigger: () => state(),
    capture: () => undefined,
    running: () => false,
    traces: () => traces,
    channelConfigs: () => [],
    session: () => session,
  } as unknown as Core;
  return (
    <View class="flex-1 bg-background text-foreground">
      <View class="h-[640px]">
        <TriggerPanel core={core} />
      </View>
      <Text testID="logic">{`Logic: ${JSON.stringify(state().logic)}`}</Text>
    </View>
  );
}
mount(() => <Window id="main">{Fixture}</Window>);
