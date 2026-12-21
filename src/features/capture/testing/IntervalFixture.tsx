// The repeat interval popover alone in a window, for its test: a device that
// asks for the interval (the demo's is fixed). Not part of the app.
import { mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { RepeatInterval } from "../RepeatInterval";
function Fixture() {
  const open = signal(false);
  const value = signal(1);
  const log = signal("none");
  return (
    <View class="flex-1 gap-2 bg-background p-4 text-foreground">
      <RepeatInterval
        open={open()}
        value={value()}
        onOpenChange={(o) => {
          if (!o) log.set("closed");
          open.set(o);
        }}
        onApply={(s) => {
          value.set(s);
          log.set(`applied ${s}`);
          open.set(false);
        }}
      />
      <Text>{`Interval: ${value()}`}</Text>
      <Text>{`Last: ${log()}`}</Text>
    </View>
  );
}
mount(() => <Window id="main">{Fixture}</Window>);
