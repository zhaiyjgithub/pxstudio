// The title bar alone in a window, for its tests: the real core and the real
// commands, with the exported session functions the F5, F6 and Mod+W commands
// call as buttons. Not part of the app.
import { mount, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { createCore } from "../../store/core";
import { createCommands, type ShellActions } from "../commands";
import { Button, Toaster } from "../../ui";
import { ShellTitleBar } from "../TitleBar";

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
  const core = createCore();
  const commands = createCommands(core, shell);
  return (
    <View class="flex-1 gap-2 bg-background text-foreground">
      <ShellTitleBar core={core} commands={commands} />
      <View class="flex-row gap-2 px-4">
        <Button label="Previous session" variant="outline" onPress={core.prevSession} />
        <Button label="Next session" variant="outline" onPress={core.nextSession} />
        <Button
          label="Close the active session"
          variant="outline"
          onPress={() => {
            const id = core.activeSessionId();
            if (id !== undefined) core.closeSession(id);
          }}
        />
      </View>
      <Text class="px-4">{`Active: ${core.activeSessionId() ?? "none"}`}</Text>
      <Text class="px-4">{`Sessions: ${core.sessions().length}`}</Text>
      <Text class="px-4">{`Order: ${core.sessions().map((s) => s.id).join(",")}`}</Text>
      <Text class="px-4">{`File: ${core.device()?.isFile ? "yes" : "no"}`}</Text>
      <Toaster />
    </View>
  );
}

mount(() => <Window id="main">{Body}</Window>);
