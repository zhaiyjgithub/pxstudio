import { mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { Button } from "nsh-shadcn";
import { Counter, Format } from "pxstudio-core";

// Integration smoke screen: a TSX component from nsh-shadcn driving state kept in
// Rust (`ext/pxstudio-core`). Replaced by the app shell once the core bridge lands.
const counter = new Counter();

function App() {
  const count = signal(counter.count);
  return (
    <View class="flex-1 items-center justify-center gap-4 bg-background">
      <Text class="text-xl text-foreground">
        {count() ? `Pressed ${Format.times(count())}` : "Not pressed yet"}
      </Text>
      <Button label="Press me" onPress={() => count.set(counter.increment())} />
    </View>
  );
}

mount(() => <Window id="main">{App}</Window>);
