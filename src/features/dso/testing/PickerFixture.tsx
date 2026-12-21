// The measurement picker alone in a window, for its tests: the real core with
// its oscilloscope measurements replaced by fixed ones (the demo device has
// none outside oscilloscope mode). Not part of the app.
import { mount, signal, View } from "nsh";
import { Window } from "nsh/desktop";
import type { DsoMeasurement } from "pxstudio-core";
import { loadLanguage } from "../../../i18n/language";
import { type Core, createCore } from "../../../store/core";
import { MeasurePicker } from "../MeasurePicker";
function Fixture() {
  void loadLanguage();
  const measurements = signal<DsoMeasurement[]>([
    { channel: 0, kind: "frequency", value: 1000 },
    { channel: 0, kind: "peakToPeak", value: 2 },
    { channel: 0, kind: "rms", value: 0.5 },
  ]);
  const core: Core = { ...createCore(), dsoMeasurements: measurements };
  return (
    <View class="flex-1 gap-2 bg-background p-4 text-foreground">
      <MeasurePicker core={core} />
    </View>
  );
}
mount(() => <Window id="main">{Fixture}</Window>);
