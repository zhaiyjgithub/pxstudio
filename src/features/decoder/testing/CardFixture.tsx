// Two decoder cards alone in a window, on decoder states the fixture sets
// (a decode that ran out of memory cannot be forced on the demo): one out of
// memory, one with the decoder's own message. The language is the one saved
// in the settings, as at launch. Not part of the app.
import { mount, View } from "nsh";
import { Window } from "nsh/desktop";
import type { DecoderState } from "pxstudio-core";
import type { Core } from "../../../store/core";
import { loadLanguage } from "../../../i18n/language";
import { DecoderCard } from "../DecodersPanel";
const state = (instanceId: string, change: Partial<DecoderState>): DecoderState => ({
  instanceId,
  decoderId: "i2c_c",
  name: "I²C",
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
  lanes: [],
  range: null,
  format: "hex",
  numeric: false,
  ...change,
});
const core = {
  traces: () => [],
  viewState: () => undefined,
  capture: () => undefined,
  session: () => undefined,
} as unknown as Core;
function Fixture() {
  return (
    <View class="flex-1 gap-3 bg-background p-4 text-foreground">
      <DecoderCard core={core} state={state("oom", { outOfMemory: true })} info={undefined} infoOf={() => undefined} />
      <DecoderCard core={core} state={state("failed", { error: "decoder message" })} info={undefined} infoOf={() => undefined} />
    </View>
  );
}
void loadLanguage();
mount(() => <Window id="main">{Fixture}</Window>);
