// The shell's title bar: the app's name, the application menu (Windows and
// Linux), the session's device, and the dock toggles.
import { Text, View } from "nsh";
import {
  AppMenuBar,
  DropdownMenu,
  DropdownMenuLabel,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
  Icon,
  TitleBar,
  Toolbar,
} from "../ui";
import { t } from "../i18n";
import type { Core } from "../store/core";
import { type Command, shortcutLabel } from "./commands";
// The one session, shown as a document tab that names the open device and
// switches it (the core has one session for now).
function DeviceTab(props: { core: Core }) {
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
          class="h-7 gap-1.5 px-2.5"
        >
          <Icon name="usb" size="sm" />
          <Text class="text-sm">{core.device()?.name ?? t("status.noDevice")}</Text>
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
            onSelect={() => core.openDevice(d().id)}
          />
        )}
      </Each>
    </DropdownMenu>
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
      <DeviceTab core={props.core} />
      <View class="flex-1" />
      <Toolbar
        label={t("titlebar.layout")}
        class="shrink-0"
        groups={[{ id: "dock", label: t("titlebar.panels"), actions: [dock("view.sidebar"), dock("view.lists")] }]}
      />
    </TitleBar>
  );
}
