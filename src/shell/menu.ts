// The application menu, built from the commands. macOS shows it in the
// system menu bar (which adds the app, Edit and Window menus itself);
// Windows and Linux draw it in the title bar (`AppMenuBar`).
import { platform } from "nsh";
import type { MenuItem } from "nsh/desktop";
import type { Command, ShellActions } from "./commands";
import { panelSpecs, sidebarSpecs } from "./panels";
import type { Appearance } from "../store/prefs";
const item = (c: Command): MenuItem => ({
  label: c.label,
  shortcut: c.shortcut,
  disabled: !(c.enabled?.() ?? true),
  ...(c.checked ? { checked: c.checked() } : {}),
  onSelect: c.run,
});
const appearances: [Appearance, string][] = [
  ["system", "System"],
  ["light", "Light"],
  ["dark", "Dark"],
];
export function buildMenu(commands: Record<string, Command>, shell: ShellActions): MenuItem[] {
  const c = commands;
  return [
    ...(platform.os === "macos" ? [] : [{ label: "File", submenu: [{ role: "quit" } as MenuItem] }]),
    { label: "Capture", submenu: [item(c["capture.toggle"]), item(c["capture.instant"])] },
    {
      label: "View",
      submenu: [
        item(c["view.zoomIn"]),
        item(c["view.zoomOut"]),
        item(c["view.fit"]),
        { type: "separator" },
        ...sidebarSpecs.map((p) => item(c[`sidebar.${p.id}`])),
        { type: "separator" },
        ...panelSpecs
          .filter((p) => p.placement === "bottom")
          .map((p): MenuItem => ({
            label: p.title,
            checked: shell.panelVisible(p.id),
            onSelect: () => shell.togglePanel(p.id),
          })),
        { type: "separator" },
        item(c["view.sidebar"]),
        item(c["view.lists"]),
        item(c["view.resetLayout"]),
        { type: "separator" },
        {
          label: "Appearance",
          submenu: appearances.map(([id, label]): MenuItem => ({
            label,
            checked: shell.appearance() === id,
            onSelect: () => shell.setAppearance(id),
          })),
        },
      ],
    },
  ];
}
