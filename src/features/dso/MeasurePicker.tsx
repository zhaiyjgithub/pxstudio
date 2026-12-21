// The oscilloscope measurements the user keeps in view, in one line: a menu
// of every kind to tick, and the ticked kinds' values per enabled channel.
// Meant for the status bar (DESIGN.md, UI polish); numbers are never animated.
import { Text, View } from "nsh";
import { t } from "../../i18n";
import type { Core } from "../../store/core";
import { DropdownMenu, DropdownMenuCheckboxItem, DropdownMenuTrigger } from "../../ui";
import { formatMeasure, measureKinds, measureSpecs } from "./format";
import { createMeasurePicker, type MeasurePicker as Picker } from "./picker";
export function MeasurePicker(props: { core: Core; picker?: Picker }) {
  const core = props.core;
  const picker = props.picker ?? createMeasurePicker();
  const channels = () => [...new Set(core.dsoMeasurements().map((m) => m.channel))].sort((a, b) => a - b);
  const valueOf = (channel: number, kind: (typeof measureKinds)[number]) =>
    core.dsoMeasurements().find((m) => m.channel === channel && m.kind === kind)?.value;
  const nameOf = (index: number) => core.traces().find((tr) => tr.index === index)?.name ?? t("scope.channel", { index });
  return (
    <View class="flex-row items-center gap-3" testID="dso:picker">
      <DropdownMenu
        trigger={<DropdownMenuTrigger label={t("scope.pickMeasurements")} variant="ghost" size="sm" class="h-6 px-2" />}
      >
        <Each of={measureKinds} key={(k) => k}>
          {(k) => (
            <DropdownMenuCheckboxItem
              label={measureSpecs[k()].title}
              checked={picker.picked().includes(k())}
              onCheckedChange={({ checked }) => picker.set(k(), checked)}
            />
          )}
        </Each>
      </DropdownMenu>
      <Each of={picker.picked()} key={(k) => k}>
        {(k) => (
          <View class="flex-row items-center gap-1" testID={`dso:picked:${k()}`}>
            <Text class="text-xs text-muted-foreground">{measureSpecs[k()].title}</Text>
            <Each of={channels()} key={(c) => c}>
              {(c) => (
                <Text class="text-xs tabular-nums" testID={`dso:picked:${k()}:${c()}`}>
                  {`${nameOf(c())} ${formatMeasure(k(), valueOf(c(), k()))}`}
                </Text>
              )}
            </Each>
          </View>
        )}
      </Each>
    </View>
  );
}
