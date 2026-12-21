// The About dialog alone in a window, for its tests: the real commands and
// menu (Help > About opens it), the host, and a line that lists the links the
// dialog opened (the real `openUrl` would leave the app). Not part of the app.
import { cleanup, effect, mount, signal, Text, View } from "nsh";
import { Menu, Window } from "nsh/desktop";
import { createCore } from "../../../store/core";
import { createCommands, type ShellActions } from "../../../shell/commands";
import { buildMenu } from "../../../shell/menu";
import { Button } from "../../../ui";
import { type AboutDeps, aboutOf } from "../about";
import { AboutHost } from "../AboutHost";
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
function Fixture() {
  const core = createCore();
  const opened = signal<string[]>([]);
  const deps: AboutDeps = {
    info: () => ({ name: "PXStudio", version: "7.8.9", build: "42", development: true }),
    system: () => "TestOS 1.2",
    openLink: (url) => opened.set([...opened(), url]),
  };
  aboutOf(core, deps);
  const commands = createCommands(core, shell);
  effect(() => {
    Menu.setApplicationMenu(buildMenu(commands, shell));
  });
  cleanup(() => Menu.setApplicationMenu(null));
  return (
    <View class="flex-1 gap-2 bg-background p-4 text-foreground">
      <Button label="About PXStudio" variant="outline" onPress={commands["app.about"].run} />
      <Text>{`Opened: ${opened().join(" ")}`}</Text>
      <AboutHost core={core} />
    </View>
  );
}
mount(() => <Window id="main">{Fixture}</Window>);
