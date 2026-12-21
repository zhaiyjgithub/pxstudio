// The oscilloscope's automatic measurements: one row per kind, one column per
// enabled channel. The numbers change with every frame, so they are not
// animated, and they use tabular numerals.
import { Text, View } from "nsh";
import { t } from "../../i18n";
import type { Core } from "../../store/core";
import { Card, CardContent, CardHeader, CardTitle } from "../../ui";
import { formatMeasure, measureKinds, measureSpecs } from "./format";

export function MeasureTable(props: { core: Core }) {
  const core = props.core;
  const channels = () => [...new Set(core.dsoMeasurements().map((m) => m.channel))].sort((a, b) => a - b);
  const valueOf = (channel: number, kind: (typeof measureKinds)[number]) =>
    core.dsoMeasurements().find((m) => m.channel === channel && m.kind === kind)?.value;
  const nameOf = (index: number) => core.traces().find((t) => t.index === index)?.name ?? t("scope.channel", { index });
  return (
    <Card testID="scope:measurements" accessibilityLabel={t("scope.measurements")}>
      <CardHeader>
        <CardTitle title={t("scope.measurements")} />
      </CardHeader>
      <CardContent>
        <If
          when={channels().length > 0}
          else={<Text class="text-xs text-muted-foreground">{t("scope.measurementsEmpty")}</Text>}
        >
          <View class="h-7 flex-row items-center gap-2">
            <Text class="flex-1 text-xs text-muted-foreground"> </Text>
            <Each of={channels()} key={(c) => c}>
              {(c) => <Text class="w-24 text-right text-xs text-muted-foreground">{nameOf(c())}</Text>}
            </Each>
          </View>
          <Each of={measureKinds} key={(k) => k}>
            {(k) => (
              <View class="h-7 flex-row items-center gap-2" testID={`scope:measure:${k()}`}>
                <Text class="flex-1 text-sm text-muted-foreground">{measureSpecs[k()].title}</Text>
                <Each of={channels()} key={(c) => c}>
                  {(c) => (
                    <Text class="w-24 text-right text-sm tabular-nums" testID={`scope:measure:${k()}:${c()}`}>
                      {formatMeasure(k(), valueOf(c(), k()))}
                    </Text>
                  )}
                </Each>
              </View>
            )}
          </Each>
        </If>
      </CardContent>
    </Card>
  );
}
