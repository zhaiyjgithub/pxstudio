// The import feature alone in a window, for its tests: the real core, the real
// commands and menu, the files host (which mounts the Import dialog) and the
// session tabs. The native open dialog answers from Storage `fake.open` (a
// path, or `{"error": ...}`) and records what it was asked. Not part of the app.
import { cleanup, effect, mount, signal, Storage, Text, View } from "nsh";
import { Menu, Window } from "nsh/desktop";
import { loadLanguage } from "../../../i18n/language";
import { createCore } from "../../../store/core";
import { createCommands, type ShellActions } from "../../../shell/commands";
import { buildMenu } from "../../../shell/menu";
import { ShellTitleBar } from "../../../shell/TitleBar";
import { Toaster } from "../../../ui";
import { filesOf, realDeps } from "../../files/files";
import { FilesHost } from "../../files/FilesHost";
import { fixtureHome } from "../../files/testing/constants";
import { importOf } from "../import";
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
function Body() {
  void loadLanguage();
  const core = createCore();
  const asked = signal("none");
  const files = filesOf(core, { ...realDeps, homeDir: () => fixtureHome });
  const importer = importOf(core, files, {
    pickOpenPath: async (options) => {
      asked.set(JSON.stringify(options));
      const answer = JSON.parse((await Storage.getItem("fake.open")) ?? "{}") as { path?: string; error?: string };
      if (answer.error) throw new Error(answer.error);
      return answer.path ?? null;
    },
  });
  const commands = createCommands(core, shell);
  effect(() => {
    Menu.setApplicationMenu(buildMenu(commands, shell));
  });
  cleanup(() => Menu.setApplicationMenu(null));
  return (
    <View class="flex-1 gap-2 bg-background text-foreground">
      <ShellTitleBar core={core} commands={commands} />
      <Text>{`Sessions: ${core.sessions().length}`}</Text>
      <Text>{`Active: ${core.sessions().find((s) => s.active)?.title ?? "none"}`}</Text>
      <Text>{`Asked: ${asked()}`}</Text>
      <Text>{`Busy: ${importer.busy() ? "yes" : "no"}`}</Text>
      <FilesHost core={core} />
      <Toaster />
    </View>
  );
}
function Fixture() {
  return (
    <View class="flex-1">
      <Body />
    </View>
  );
}
mount(() => <Window id="main">{Fixture}</Window>);
