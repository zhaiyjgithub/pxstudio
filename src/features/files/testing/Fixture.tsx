// The files feature alone in a window, for its tests: the real core, the real
// commands and menu, the host, and the three file buttons the toolbar would
// have. Headless tests cannot read the disk (no `fs` grant), so "the file
// exists" answers from Storage `fake.exists`, a JSON list of paths. The native
// save dialog is replaced by the test itself (`open`'s `modules`). Not part
// of the app.
import { cleanup, effect, mount, resource, Storage, Text, View } from "nsh";
import { Menu, Window } from "nsh/desktop";
import { createCore } from "../../../store/core";
import { type Command, createCommands, type ShellActions } from "../../../shell/commands";
import { buildMenu } from "../../../shell/menu";
import { Button, Toaster } from "../../../ui";
import { type FilesDeps, filesOf, realDeps } from "../files";
import { FilesHost } from "../FilesHost";
import { fixtureHome } from "./constants";


const shell: ShellActions = {
  panelVisible: () => true,
  togglePanel: () => {},
  listsOpen: () => false,
  toggleLists: () => {},
  sidebarPanel: () => null,
  showSidebar: () => {},
  toggleSidebar: () => {},
  resetLayout: () => {},
  appearance: () => "system",
  setAppearance: () => {},
};

function Body(props: { existing: string[] }) {
  const core = createCore();
  const deps: FilesDeps = {
    ...realDeps,
    now: () => new Date(2024, 0, 2, 3, 4, 5),
    homeDir: () => fixtureHome,
    // The demo device stands in for hardware, so the question can be asked.
    promptFor: (device, unsaved) => unsaved && device?.isDemo === true,
    exists: async (path) => props.existing.includes(path),
  };
  const files = filesOf(core, deps);
  const commands = createCommands(core, shell);
  effect(() => {
    Menu.setApplicationMenu(buildMenu(commands, shell));
  });
  cleanup(() => Menu.setApplicationMenu(null));
  const button = (c: Command) => (
    <Button label={c.label} variant="outline" disabled={!(c.enabled?.() ?? true)} onPress={c.run} />
  );
  return (
    <View class="flex-1 gap-2 bg-background p-4 text-foreground">
      <View class="flex-row gap-2">
        {button(commands["file.open"])}
        {button(commands["file.save"])}
        {button(commands["file.export"])}
        {button(commands["capture.instant"])}
      </View>
      <Text>{`Draft: ${files.draft().path}`}</Text>
      <Text>{`Open field: ${files.openText()}`}</Text>
      <Text>{`Unsaved: ${files.unsaved() ? "yes" : "no"}`}</Text>
      <Text>{`Recent: ${files.recent().length}`}</Text>
      <FilesHost core={core} />
      <Toaster />
    </View>
  );
}

function Fixture() {
  const existing = resource(async () => JSON.parse((await Storage.getItem("fake.exists")) ?? "[]") as string[]);
  return (
    <View class="flex-1">
      <If when={existing()}>{(list) => <Body existing={list()} />}</If>
    </View>
  );
}

mount(() => <Window id="main">{Fixture}</Window>);
