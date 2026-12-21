// DecoderEditor for a decoder that reads another decoder's output, twice in a window: once with two decoders to
// stack on, once with none; the spec it would add and whether it can be added shown as text. Not part of the app.
import { mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import type { DecoderInfo } from "pxstudio-core";
import { DecoderEditor } from "../DecoderEditor";
import { complete, type Draft, toSpec } from "../spec";
const info = {
  id: "layer",
  name: "Layer",
  longName: "A layer",
  channels: [],
  options: [],
  inputs: ["i2c"],
  outputs: [],
} as unknown as DecoderInfo;
function Fixture() {
  const draft = signal<Draft>({ channels: {}, options: {} });
  return (
    <View class="flex-1 gap-3 bg-background p-4 text-foreground">
      <DecoderEditor
        info={info}
        traces={[]}
        draft={draft()}
        onChange={(d) => draft.set(d)}
        scope="a"
        stackParents={[
          { value: "p1", title: "I²C" },
          { value: "p2", title: "I²C (second)" },
        ]}
      />
      <DecoderEditor info={info} traces={[]} draft={{ channels: {}, options: {} }} onChange={() => {}} scope="b" stackParents={[]} />
      <Text class="text-foreground">{`Spec: ${JSON.stringify({ stackOn: toSpec(info, draft()).stackOn ?? null, complete: complete(info, draft()) })}`}</Text>
    </View>
  );
}
mount(() => <Window id="main">{Fixture}</Window>);
