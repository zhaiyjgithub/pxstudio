// What the Settings command shows: the dialog. Mount it once in the shell.
import type { Command, ShellActions } from "../../shell/commands";
import type { Core } from "../../store/core";
import { SettingsDialog } from "./SettingsDialog";
import { settingsOf } from "./settings";
export function SettingsHost(props: { core: Core; commands: Record<string, Command>; shell: ShellActions }) {
  return <SettingsDialog settings={settingsOf(props.core)} commands={props.commands} shell={props.shell} />;
}
