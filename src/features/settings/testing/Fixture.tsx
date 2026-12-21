// Settings alone in a window, for its tests: the real core, the real commands
// and menu (so a shortcut opens the dialog), the host, and a line that shows
// the keys of Zoom to Fit and the appearance. Not part of the app.
import { cleanup, effect, mount, signal, Text, View } from "nsh";
import { Menu, Window } from "nsh/desktop";
import { type Core, createCore } from "../../../store/core";
import { createCommands, shortcutLabel, type ShellActions } from "../../../shell/commands";
import { buildMenu } from "../../../shell/menu";
import { loadLanguage } from "../../../i18n/language";
import { type Appearance, saveAppearance } from "../../../store/prefs";
import { SettingsHost } from "../SettingsHost";
function Fixture() {
  const core: Core = createCore();
  // As the shell does at launch: the saved language, else the system's.
  void loadLanguage();
  const appearance = signal<Appearance>("system");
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
    appearance,
    setAppearance: (a) => {
      appearance.set(a);
      saveAppearance(a);
    },
  };
  const commands = createCommands(core, shell);
  effect(() => {
    Menu.setApplicationMenu(buildMenu(commands, shell));
  });
  cleanup(() => Menu.setApplicationMenu(null));
  return (
    <View class="flex-1 gap-2 bg-background p-4 text-foreground">
      <Text>{`Appearance: ${appearance()}`}</Text>
      <Text>{`Fit keys: ${shortcutLabel(commands["view.fit"].shortcut) ?? "none"}`}</Text>
      <Text>{`Zoom In keys: ${shortcutLabel(commands["view.zoomIn"].shortcut) ?? "none"}`}</Text>
      <SettingsHost core={core} commands={commands} shell={shell} />
    </View>
  );
}
mount(() => <Window id="main">{Fixture}</Window>);
