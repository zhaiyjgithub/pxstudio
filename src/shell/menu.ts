// The application menu, built from the commands. macOS shows it in the
// system menu bar (which adds the app, Edit and Window menus itself);
// Windows and Linux draw it in the title bar (`AppMenuBar`).
import { platform } from "nsh";
import type { MenuItem } from "nsh/desktop";
import { importFormatIds } from "../features/import/formats";
import { type Command, describe, menuKeyOf, recentSlots, type ShellActions } from "./commands";
import { panelSpecs, sidebarSpecs } from "./panels";
import type { Appearance } from "../store/prefs";
import { keyOf, t } from "../i18n";
const item = (c: Command): MenuItem => ({
  label: describe(c),
  shortcut: menuKeyOf(c),
  disabled: !(c.enabled?.() ?? true),
  ...(c.checked ? { checked: c.checked() } : {}),
  onSelect: c.run,
});
const appearances: Appearance[] = ["system", "light", "dark"];
export function buildMenu(commands: Record<string, Command>, shell: ShellActions): MenuItem[] {
  const c = commands;
  return [
    {
      label: t("menu.file"),
      submenu: [
        item(c["session.new"]),
        item(c["file.open"]),
        {
          label: t("menu.openRecent"),
          disabled: !c["file.recent.0"].enabled?.(),
          submenu: [
            ...Array.from({ length: recentSlots }, (_, i) => c[`file.recent.${i}`])
              .filter((r) => r.enabled?.())
              .map(item),
            { type: "separator" },
            item(c["file.clearRecent"]),
          ],
        },
        {
          label: t("menu.import"),
          disabled: !(c["file.import"].enabled?.() ?? true),
          submenu: [item(c["file.import"]), { type: "separator" }, ...importFormatIds.map((id) => item(c[`file.import.${id}`]))],
        },
        { type: "separator" },
        item(c["file.save"]),
        item(c["file.export"]),
        item(c["file.exportProtocol"]),
        { type: "separator" },
        {
          label: t("menu.sessionConfig"),
          submenu: [item(c["config.load"]), item(c["config.store"]), { type: "separator" }, item(c["config.default"])],
        },
        { type: "separator" },
        item(c["session.close"]),
        { type: "separator" },
        item(c["app.settings"]),
        ...(platform.os === "macos" ? [] : [{ type: "separator" } as MenuItem, { role: "quit" } as MenuItem]),
      ],
    },
    {
      label: t("menu.capture"),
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
      label: t("menu.view"),
      submenu: [
        item(c["view.zoomIn"]),
        item(c["view.zoomOut"]),
        item(c["view.fit"]),
        item(c["view.zoomRegion"]),
        { type: "separator" },
        item(c["session.prev"]),
        item(c["session.next"]),
        { type: "separator" },
        item(c["view.jumpZero"]),
        item(c["view.jumpTrigger"]),
        item(c["view.timeFromTrigger"]),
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
          label: t("appearance.title"),
          submenu: appearances.map((id): MenuItem => ({
            label: t(keyOf(`appearance.${id}`)),
            checked: shell.appearance() === id,
            onSelect: () => shell.setAppearance(id),
          })),
        },
      ],
    },
    {
      label: t("menu.help"),
      submenu: [
        item(c["app.manual"]),
        item(c["app.bugReport"]),
        item(c["app.update"]),
        item(c["app.logOptions"]),
        { type: "separator" },
        item(c["app.about"]),
      ],
    },
  ];
}
