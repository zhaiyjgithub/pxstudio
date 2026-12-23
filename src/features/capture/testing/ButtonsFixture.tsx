// The capture toolbar's run buttons alone in a window, for their test: a
// capture state the test sets, since the demo's captures end too fast to see
// them starting or stopping. Not part of the app.
import { mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import type { CaptureState, WorkMode } from "pxstudio-core";
import { Button } from "../../../ui";
import type { Core } from "../../../store/core";
import type { Command } from "../../../shell/commands";
import { CaptureButtons } from "../CaptureButtons";
function Fixture() {
  const state = signal<CaptureState>("stopped");
  const instant = signal(false);
  const mode = signal<WorkMode>("logic");
  const last = signal("none");
  const running = () => state() === "starting" || state() === "recording" || state() === "stopping";
  const core = {
    capture: () => ({ state: state(), instant: instant() }),
    running,
    sampleConfig: () => ({ workMode: mode() }),
  } as unknown as Core;
  // The commands' labels as `commands.ts` gives them.
  const toggle: Command = {
    id: "capture.toggle",
    get label() {
      return running() ? "Stop Capture" : "Start Capture";
    },
    shortcut: "s",
    run: () => last.set("toggle"),
  };
  const instantCommand: Command = {
    id: "capture.instant",
    get label() {
      if (running() && instant()) return "Stop Instant Capture";
      return mode() === "dso" ? "Single Capture" : "Instant Capture";
    },
    shortcut: "i",
    enabled: () => !running() || instant(),
    run: () => last.set("instant"),
  };
  const set = (s: CaptureState, i = false) => {
    state.set(s);
    instant.set(i);
  };
  return (
    <View class="flex-1 gap-2 bg-background p-4 text-foreground">
      <CaptureButtons core={core} toggle={toggle} instant={instantCommand} />
      <View class="flex-row flex-wrap gap-1">
        <Button label="set idle" variant="outline" onPress={() => set("stopped")} />
        <Button label="set starting" variant="outline" onPress={() => set("starting")} />
        <Button label="set recording" variant="outline" onPress={() => set("recording")} />
        <Button label="set stopping" variant="outline" onPress={() => set("stopping")} />
        <Button label="set instant" variant="outline" onPress={() => set("recording", true)} />
        <Button label="set dso" variant="outline" onPress={() => mode.set("dso")} />
        <Button label="set analog" variant="outline" onPress={() => mode.set("analog")} />
      </View>
      <Text>{`Last: ${last()}`}</Text>
    </View>
  );
}
mount(() => <Window id="main">{Fixture}</Window>);
