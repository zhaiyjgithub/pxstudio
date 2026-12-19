// The readout on its own, for tests: the shell places it in the status bar
// (DESIGN.md, Measure and cursors). The Measure panel beside it drives the measure point, as a
// view change made by another realm (the test) does not reach this one.
import { mount, View } from "nsh";
import { Window } from "nsh/desktop";
import { createCore } from "../../store/core";
import { MeasurePanel } from "./MeasurePanel";
import { MeasureReadout } from "./MeasureReadout";
function Harness() {
  const core = createCore();
  return (
    <View class="flex-1 gap-3 bg-background p-3 text-foreground">
      <MeasureReadout core={core} />
      <MeasurePanel core={core} />
    </View>
  );
}
mount(() => <Window id="readout">{Harness}</Window>);
