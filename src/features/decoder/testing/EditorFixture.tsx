// DecoderEditor alone in a window, on a synthetic decoder with one option of
// every kind, and the spec it would add shown as text. Not part of the app.
import { mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import type { DecoderInfo, TraceInfo } from "pxstudio-core";
import { DecoderEditor } from "../DecoderEditor";
import { initialDraft, toSpec, type Draft } from "../spec";
const info = {
  id: "synthetic",
  name: "Synthetic",
  channels: [{ id: "data", name: "Data", optional: false }],
  options: [
    { id: "rate", desc: "Rate", kind: "int", default: 9600, values: [] },
    { id: "gain", desc: "Gain", kind: "double", default: 1.5, values: [] },
    { id: "strict", desc: "Strict", kind: "bool", default: false, values: [] },
    { id: "tag", desc: "Tag", kind: "string", default: "abc", values: [] },
  ],
} as unknown as DecoderInfo;
const traces = [{ index: 0, name: "D0", baseName: "D0", custom: false, enabled: true }] as unknown as TraceInfo[];
function Fixture() {
  const draft = signal<Draft>(initialDraft(info, traces));
  return (
    <View class="flex-1 gap-2 bg-background p-4 text-foreground">
      <DecoderEditor info={info} traces={traces} draft={draft()} onChange={(d) => draft.set(d)} scope="fx" />
      <Text class="text-foreground">{`Spec: ${JSON.stringify(toSpec(info, draft()).options)}`}</Text>
    </View>
  );
}
mount(() => <Window id="main">{Fixture}</Window>);
