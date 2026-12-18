import { mount, resource, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { Gallery } from "./src/ui/Gallery";
import { Button } from "nsh-shadcn";
import { App as Core } from "pxstudio-core";

// A development screen over the core bridge (`ext/pxstudio-core`): the
// devices, the session's capture status and channels, and a capture button.
// The app shell (P3/P5) replaces it; it composes from `src/ui` then.
function App() {
  // Each resolves to an accessor Rust keeps current (the pump writes it).
  const devices = resource(() => Core.devices());
  const session = resource(() => Core.session());
  const capture = resource(async () => (await Core.session()).capture());
  const traces = resource(async () => (await Core.session()).traces());

  const status = () => capture()?.();
  const running = () => {
    const state = status()?.state;
    return state === "starting" || state === "recording" || state === "stopping";
  };
  const enabled = () => (traces()?.() ?? []).filter((t) => t.enabled).length;

  const toggle = () => {
    const s = session();
    if (!s) return;
    void (running() ? s.stop() : s.start());
  };

  return (
    <View class="flex-1 gap-4 bg-background p-6 text-foreground">
      <Text class="text-xl text-foreground">Devices</Text>
      <View class="gap-1">
        <Each of={devices()?.() ?? []} key={(d) => d.id}>
          {(d) => (
            <Text class={d().active ? "text-foreground" : "text-muted-foreground"}>
              {d().active ? `${d().name} (open)` : d().name}
            </Text>
          )}
        </Each>
      </View>
      <Text class="text-foreground">{`Capture: ${status()?.state ?? "starting core"}`}</Text>
      <Text class="text-foreground">
        {`Progress: ${Math.round((status()?.progress ?? 0) * 100)}%`}
      </Text>
      <Text class="text-foreground">{`Samples: ${status()?.samples ?? 0}`}</Text>
      <Text class="text-foreground">{`Channels: ${enabled()} enabled`}</Text>
      <View class="flex-row gap-2">
        <Button
          label={running() ? "Stop" : "Capture"}
          disabled={!session()}
          onPress={toggle}
        />
        {/* The design system's Gallery (P3), in a window of its own. */}
        <Button
          label="Gallery"
          variant="outline"
          onPress={() => Window.open(Gallery, { id: "gallery", title: "Gallery", defaultSize: { width: 1200, height: 820 } })}
        />
      </View>
    </View>
  );
}

mount(() => <Window id="main">{App}</Window>);
