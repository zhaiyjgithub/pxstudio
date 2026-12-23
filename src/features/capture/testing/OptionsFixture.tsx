// The Device panel alone in a window, on a stand-in option list with one
// option of each kind: PXTOOL's demo driver lists only Max Height (a
// choice), so the number and bool controls need options a hardware device
// would list (DSLogic's Threshold Level and Using Clock Negedge). The panel
// sets them through a session the fixture provides. Not part of the app.
import { mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import type { DeviceOption, DeviceOptionValue } from "pxstudio-core";
import { Button } from "../../../ui";
import type { Core } from "../../../store/core";
import { DevicePanel } from "../DevicePanel";
const base = {
  boolValue: null,
  numberValue: null,
  choiceValue: null,
  choices: [],
  min: null,
  max: null,
  step: null,
  decimals: 0,
  unit: "",
  locked: false,
};
const initial: DeviceOption[] = [
  {
    ...base,
    id: "max_height",
    key: 0,
    label: "Max Height",
    kind: "choice",
    choiceValue: "1X",
    choices: [
      { id: "1X", label: "1X" },
      { id: "2X", label: "2X" },
    ],
  },
  { ...base, id: "vth", key: 1, label: "Threshold Level", kind: "number", numberValue: 1, min: 0, max: 5, step: 0.1, decimals: 1, unit: "V" },
  { ...base, id: "clock_edge", key: 2, label: "Using Clock Negedge", kind: "bool", boolValue: false },
  { ...base, id: "rle", key: 3, label: "RLE", kind: "bool", boolValue: true, locked: true },
] as unknown as DeviceOption[];
function Fixture() {
  const options = signal(initial);
  const running = signal(false);
  const last = signal("none");
  const session = {
    setDeviceOption: async (id: string, value: DeviceOptionValue) => {
      last.set(`${id} ${JSON.stringify(value)}`);
      options.set(options().map((o) => (o.id === id ? { ...o, ...value } : o)));
    },
  };
  const core = {
    deviceOptions: () => options(),
    running,
    sampleConfig: () => undefined,
    traces: () => [],
    session: () => session,
  } as unknown as Core;
  return (
    <View class="flex-1 bg-background text-foreground">
      <View class="h-72">
        <DevicePanel core={core} />
      </View>
      <View class="flex-row gap-1 p-3">
        <Button label="set running" variant="outline" onPress={() => running.set(true)} />
        <Button label="set idle" variant="outline" onPress={() => running.set(false)} />
      </View>
      <Text>{`Last: ${last()}`}</Text>
    </View>
  );
}
mount(() => <Window id="main">{Fixture}</Window>);
