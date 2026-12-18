import { mount, resource, Text, View } from "nsh";
import { Menu, Window } from "nsh/desktop";
import { Button } from "nsh-shadcn";
import { App as Core } from "pxstudio-core";

import { layoutLanes } from "./src/waveform/lanes";
import { type WaveContextMenu, type WavePalette, Waveform } from "./src/waveform/Waveform";

// TEMPORARY fallback palette for the dev screen until P3's theme lands with
// the waveform tokens (wave-bg, wave-grid, wave-fg, cursor, trigger,
// selection, decode-1..8); then this becomes `token("wave-bg")` and so on.
const DEV_PALETTE: WavePalette = {
  waveBg: "#0b0d10ff",
  waveGrid: "#2a2f36ff",
  waveFg: "#c9d1d9ff",
  cursor: "#f2cc60ff",
  trigger: "#ff7b72ff",
  selection: "#388bfd40",
  decode: ["#58a6ffff", "#3fb950ff", "#d29922ff", "#bc8cffff", "#ff7b72ff", "#39c5cfff", "#f778baff", "#a5d6ffff"],
};

// A development screen over the core bridge (`ext/pxstudio-core`): the
// devices, the session's capture status and channels, and a capture button.
// The app shell (P3/P5) replaces it; it composes from `src/ui` then.
function App() {
  // Each resolves to an accessor Rust keeps current (the pump writes it).
  const devices = resource(() => Core.devices());
  const session = resource(() => Core.session());
  const capture = resource(async () => (await Core.session()).capture());
  const traces = resource(async () => (await Core.session()).traces());
  const decoders = resource(async () => (await Core.session()).decoders());
  const lanes = () => layoutLanes(traces()?.() ?? [], decoders()?.() ?? []);

  const waveMenu = (e: WaveContextMenu) => {
    const s = session();
    if (!s) return;
    void Menu.popup(
      [
        { label: "Add Cursor Here", onSelect: () => void s.addCursor(e.sample) },
        e.cursor !== null && { label: "Remove Cursor", onSelect: () => void s.removeCursor(e.cursor!) },
        { type: "separator" },
        { label: "Zoom to Fit", onSelect: () => void s.zoomFit() },
      ],
      e.pagePosition,
    );
  };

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
    <View class="flex-1 gap-4 bg-background p-6">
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
        <Button label="Fit" disabled={!session()} onPress={() => void session()?.zoomFit()} />
        <Button label="Zoom In" disabled={!session()} onPress={() => void session()?.zoomAnimated(1)} />
        <Button label="Zoom Out" disabled={!session()} onPress={() => void session()?.zoomAnimated(-1)} />
      </View>
      <If when={session()}>
        {(s) => (
          <Waveform
            class="min-h-64 flex-1 rounded-md"
            testID="waveform"
            session={s()}
            lanes={lanes()}
            palette={DEV_PALETTE}
            onContextMenu={waveMenu}
          />
        )}
      </If>
    </View>
  );
}

mount(() => <Window id="main">{App}</Window>);
