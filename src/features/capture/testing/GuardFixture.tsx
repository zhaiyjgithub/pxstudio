// The quit and device-switch question alone in a window, for its tests: the
// real core and commands, the files host (the Save dialog), the guard, and
// two buttons the title bar and the Device panel would have. The demo device
// stands in for hardware, so the question can be asked. Not part of the app.
import { mount, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { createCore } from "../../../store/core";
import { createCommands, type ShellActions } from "../../../shell/commands";
import { Button, Toaster } from "../../../ui";
import { type FilesDeps, filesOf, realDeps as filesDeps } from "../../files/files";
import { FilesHost } from "../../files/FilesHost";
import { guardOf, realDeps as guardDeps } from "../guard";
import { QuitGuard } from "../QuitGuard";

const shell: ShellActions = {
  panelVisible: () => true,
  togglePanel: () => {},
  showPanel: () => {},
  listsOpen: () => false,
  toggleLists: () => {},
  sidebarPanel: () => null,
  showSidebar: () => {},
  toggleSidebar: () => {},
  resetLayout: () => {},
  appearance: () => "system",
  setAppearance: () => {},
};
const promptFor: FilesDeps["promptFor"] = (device, unsaved) => unsaved && device?.isDemo === true;

function Body() {
  const core = createCore();
  const files = filesOf(core, { ...filesDeps, promptFor });
  const commands = createCommands(core, shell);
  const guard = guardOf(core, { ...guardDeps, promptFor });
  const other = () => core.devices().find((d) => !d.active);
  return (
    <View class="flex-1 gap-2 bg-background p-4 text-foreground">
      <View class="flex-row gap-2">
        <Button
          label={commands["capture.instant"].label}
          variant="outline"
          disabled={!(commands["capture.instant"].enabled?.() ?? true)}
          onPress={commands["capture.instant"].run}
        />
        <Button label="Switch device" variant="outline" disabled={!other()} onPress={() => guard.requestDeviceSwitch(other()!.id)} />
      </View>
      <Text>{`Unsaved: ${files.unsaved() ? "yes" : "no"}`}</Text>
      <Text>{`Device: ${core.device()?.name ?? "none"}`}</Text>
      <QuitGuard core={core} deps={{ ...guardDeps, promptFor }} />
      <FilesHost core={core} />
      <Toaster />
    </View>
  );
}

mount(() => (
  <Window id="main">
    {Body}
  </Window>
));
