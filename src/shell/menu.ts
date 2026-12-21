// The application menu, built from the commands. macOS shows it in the
// system menu bar (which adds the app, Edit and Window menus itself);
// Windows and Linux draw it in the title bar (`AppMenuBar`).
import { platform } from "nsh";
import type { MenuItem } from "nsh/desktop";
import { type Command, describe, menuKeyOf, recentSlots, type ShellActions } from "./commands";
import { panelSpecs, sidebarSpecs } from "./panels";
import type { Appearance } from "../store/prefs";
const item = (c: Command): MenuItem => ({
  label: describe(c),
  shortcut: menuKeyOf(c),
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
    {
      label: "File",
      submenu: [
        item(c["file.open"]),
        {
          label: "Open Recent",
          disabled: !c["file.recent.0"].enabled?.(),
          submenu: [
            ...Array.from({ length: recentSlots }, (_, i) => c[`file.recent.${i}`])
              .filter((r) => r.enabled?.())
              .map(item),
            { type: "separator" },
            item(c["file.clearRecent"]),
          ],
        },
        { type: "separator" },
        item(c["file.save"]),
        item(c["file.export"]),
        item(c["file.exportProtocol"]),
        { type: "separator" },
        item(c["app.settings"]),
        ...(platform.os === "macos" ? [] : [{ type: "separator" } as MenuItem, { role: "quit" } as MenuItem]),
      ],
    },
    {
      label: "Capture",
      submenu: [
        item(c["capture.toggle"]),
        item(c["capture.instant"]),
        { type: "separator" },
        item(c["capture.start"]),
        item(c["capture.stop"]),
        { type: "separator" },
        item(c["capture.clearTrigger"]),
      ],
    },
    {
      label: "View",
      submenu: [
        item(c["view.zoomIn"]),
        item(c["view.zoomOut"]),
        item(c["view.fit"]),
        { type: "separator" },
        item(c["view.jumpZero"]),
        item(c["view.jumpTrigger"]),
        item(c["view.pageLeft"]),
        item(c["view.pageRight"]),
        { type: "separator" },
        item(c["cursor.add"]),
        item(c["cursor.delete"]),
        item(c["cursor.prev"]),
        item(c["cursor.next"]),
        { type: "separator" },
        ...sidebarSpecs.map((p) => item(c[`sidebar.${p.id}`])),
        item(c["measure.show"]),
        item(c["search.focus"]),
        item(c["search.next"]),
        item(c["search.previous"]),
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
    { label: "Help", submenu: [item(c["app.about"])] },
  ];
}
