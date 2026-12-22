// The measurements without the Measure panel open: the distance between the
// first two cursors in time and the pulse at the measure point, as one line
// of numbers. It shows nothing while there is nothing to read. Meant for
// the status bar (DESIGN.md, Measure and cursors); numbers are never animated.
import { Text, View } from "nsh";
import { t } from "../../i18n";
import type { Core } from "../../store/core";
import { yPair } from "./cursors";
import { cursorDeltas, deltaSamplesText, deltaText, formatVolts, pulseRows } from "./format";
import { createMeasureState } from "./state";
export function MeasureReadout(props: { core: Core }) {
  const state = createMeasureState(props.core);
  const delta = () => cursorDeltas(state.cursors(), state.rate())[0];
  const pulse = () => (state.point() ? pulseRows(state.measurements()) : []);
  // The voltage distance of the Y cursor pair, beside the time distance.
  const volts = () => {
    const p = yPair(props.core);
    return p ? p.high.volts - p.low.volts : null;
  };
  return (
    <If when={delta() || state.point() || volts() !== null}>
      <View testID="measure-readout" accessibilityLabel={t("measure.readout")} class="flex-row items-center gap-3">
        <If when={state.origin() > 0}>
          <Text class="text-xs text-muted-foreground" testID="measure-readout:origin">
            {t("measure.originFromTrigger")}
          </Text>
        </If>
        <If when={delta()}>
          {(d) => (
            <Text class="text-xs tabular-nums text-muted-foreground">
              {`Δ ${deltaText(d()).time} · ${deltaText(d()).frequency}`}
            </Text>
          )}
        </If>
        <If when={volts() !== null}>
          <Text class="text-xs tabular-nums text-muted-foreground" testID="measure-readout:volts">
            {`ΔV ${formatVolts(volts()!)}`}
          </Text>
        </If>
        <If when={delta() && deltaSamplesText(delta()!)}>
          {(n) => <Text class="text-xs tabular-nums text-muted-foreground">{n()}</Text>}
        </If>
        <Each of={pulse()} key={(r) => r.kind}>
          {(r) => <Text class="text-xs tabular-nums text-muted-foreground">{`${r().label} ${r().text}`}</Text>}
        </Each>
      </View>
    </If>
  );
}
