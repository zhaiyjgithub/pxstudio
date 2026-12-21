// The Log panel alone in a window, for its tests: the real core with its
// messages replaced by a list the test adds to (the core emits messages only
// from device events, which a test cannot cause on demand). Not part of the app.
import { mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import type { Message } from "pxstudio-core";
import { loadLanguage } from "../../../i18n/language";
import { type Core, createCore } from "../../../store/core";
import { Button } from "../../../ui";
import { logOf } from "../log";
import { LogPanel } from "../LogPanel";
function Fixture() {
  void loadLanguage();
  const sent = signal<Message[]>([]);
  const core: Core = { ...createCore(), messages: sent };
  // The shell makes the log before the panel is shown.
  const log = logOf(core);
  const add = (level: Message["level"], text: string) =>
    sent.set([...sent(), { id: sent().length + 1, level, text }]);
  return (
    <View class="flex-1 gap-2 bg-background p-4 text-foreground">
      <View class="flex-row gap-2">
        <Button label="Send info" variant="outline" onPress={() => add("info", "Capture started")} />
        <Button label="Send warning" variant="outline" onPress={() => add("warning", "Sample rate lowered")} />
        <Button label="Send error" variant="outline" onPress={() => add("error", "Device lost")} />
      </View>
      <Text>{`Level: ${log.level()}`}</Text>
      <Text>{`Kept: ${log.entries().length}`}</Text>
      <View class="h-80">
        <LogPanel core={core} />
      </View>
    </View>
  );
}
mount(() => <Window id="main">{Fixture}</Window>);
