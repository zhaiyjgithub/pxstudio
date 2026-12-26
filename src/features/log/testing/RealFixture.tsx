// The Log panel alone in a window on the real core: its log lines are the
// records the log file gets. The buttons cause records: a device option change
// logs `ui`/`ops` `set_device_option` with its fields. Not part of the app.
import { mount, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { App } from "pxstudio-core";
import { loadLanguage } from "../../../i18n/language";
import { createCore } from "../../../store/core";
import { Button } from "../../../ui";
import { logOf } from "../log";
import { LogPanel } from "../LogPanel";
function Fixture() {
  void loadLanguage();
  const core = createCore();
  const log = logOf(core);
  const setOption = async (choice: string) => {
    const session = await App.session();
    await session.setDeviceOption("max_height", { choiceValue: choice });
  };
  return (
    <View class="flex-1 gap-2 bg-background p-4 text-foreground">
      <View class="flex-row gap-2">
        <Button label="Set 1X" variant="outline" onPress={() => void setOption("1X")} />
        <Button label="Set 2X" variant="outline" onPress={() => void setOption("2X")} />
      </View>
      <Text>{`Kept: ${log.entries().length}`}</Text>
      <View class="h-80">
        <LogPanel core={core} />
      </View>
    </View>
  );
}
mount(() => <Window id="main">{Fixture}</Window>);
