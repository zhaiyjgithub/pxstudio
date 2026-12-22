// The shell's title bar: the app's name, the application menu (Windows and
// Linux), the sessions as document tabs, and the dock toggles.
import { Text, View } from "nsh";
import {
  AppMenuBar,
  type DocumentTab,
  DocumentTabs,
  DropdownMenu,
  DropdownMenuLabel,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
  Icon,
  TitleBar,
  Toolbar,
} from "../ui";
import { t } from "../i18n";
import { guardOf } from "../features/capture/guard";
import { filesOf } from "../features/files/files";
import type { Core } from "../store/core";
import { type Command, shortcutLabel } from "./commands";
// The device menu of the shown session: a chevron inside its tab that lists
// the devices and switches the session's device.
function DeviceMenu(props: { core: Core }) {
  const core = props.core;
  return (
    <DropdownMenu
      align="start"
      trigger={
        <DropdownMenuTrigger
          variant="ghost"
          size="sm"
          accessibilityLabel={t("titlebar.device")}
          // nsh-shadcn's trigger has no role of its own (see DESIGN.md).
          role="button"
          testID="device-tab"
          class="size-6 px-0"
        >
          <Icon name="chevron-down" size="sm" class="text-muted-foreground" />
        </DropdownMenuTrigger>
      }
    >
      <DropdownMenuLabel label={t("titlebar.devices")} />
      <Each of={core.devices()} key={(d) => d.id}>
        {(d) => (
          <DropdownMenuRadioItem
            label={d().name}
            checked={d().active}
            // Asks to save captured data first, as PXTOOL does on a device switch.
            onSelect={() => guardOf(core).requestDeviceSwitch(d().id)}
          />
        )}
      </Each>
    </DropdownMenu>
  );
}
// The sessions as document tabs: each names its device or file, shows when a
// capture runs in it, and closes (the last one stays). The '+' adds a session
// on the demo device; a file opens in a tab of its own (Files).
function SessionTabs(props: { core: Core }) {
  const core = props.core;
  const files = filesOf(core);
  const tabs = (): DocumentTab[] =>
    core.sessions().map((s) => ({
      id: String(s.id),
      title: s.title || t("titlebar.session"),
      icon: s.kind === "file" ? "folder-open" : "usb",
      running: s.running,
      runningLabel: t("titlebar.sessionRunning"),
      closable: core.sessions().length > 1,
      closeLabel: t("titlebar.closeSession", { name: s.title || t("titlebar.session") }),
    }));
  return (
    <DocumentTabs
      label={t("titlebar.sessions")}
      testID="session-tabs"
      tabs={tabs()}
      active={core.activeSessionId() === undefined ? null : String(core.activeSessionId())}
      onSelect={(id) => core.activateSession(Number(id))}
      onClose={(id) => files.requestCloseSession(Number(id))}
      onAdd={core.newSession}
      addLabel={t("titlebar.newSession")}
      addShortcut={shortcutLabel("mod+t")}
      trailing={() => <DeviceMenu core={core} />}
    />
  );
}
export function ShellTitleBar(props: { core: Core; commands: Record<string, Command> }) {
  const dock = (id: string) => {
    const c = props.commands[id];
    return {
      id,
      label: c.label,
      icon: c.icon!,
      shortcut: shortcutLabel(c.shortcut),
      pressed: c.checked!(),
      onPressedChange: () => c.run(),
    };
  };
  return (
    <TitleBar testID="title-bar">
      <Text class="px-1 text-sm font-semibold">PXStudio</Text>
      <AppMenuBar />
      <SessionTabs core={props.core} />
      <View class="flex-1" />
      <Toolbar
        label={t("titlebar.layout")}
        class="shrink-0"
        groups={[{ id: "dock", label: t("titlebar.panels"), actions: [dock("view.sidebar"), dock("view.lists")] }]}
      />
    </TitleBar>
  );
}
