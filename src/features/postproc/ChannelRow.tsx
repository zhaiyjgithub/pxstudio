// One logic channel in the Filter panel: invert, glitch removal and its
// threshold and mode.
import { Text, View } from "nsh";
import type { GlitchChannel, GlitchMode } from "pxstudio-core";
import { NumberInput, Select, Switch } from "../../ui";
import { MAX_THRESHOLD, MIN_THRESHOLD } from "./state";
const modeItems = [
  { value: "both", title: "Both" },
  { value: "high", title: "High only" },
  { value: "low", title: "Low only" },
];
export function ChannelRow(props: {
  row: GlitchChannel;
  name: string;
  disabled: boolean;
  onEdit: (edit: Partial<GlitchChannel>) => void;
}) {
  const r = () => props.row;
  return (
    <View class="gap-1 border-b border-border py-2" testID={`postproc:row:${r().index}`}>
      <View class="h-7 flex-row items-center gap-2">
        <Text class="w-6 text-xs tabular-nums text-muted-foreground">{String(r().index)}</Text>
        <Text class="min-w-0 flex-1 text-sm">{props.name}</Text>
        <Text class="text-xs text-muted-foreground">Invert</Text>
        <Switch
          size="sm"
          accessibilityLabel={`Invert channel ${r().index}`}
          testID={`postproc:invert:${r().index}`}
          checked={r().invert}
          disabled={props.disabled}
          onCheckedChange={({ checked }) => props.onEdit({ invert: checked })}
        />
      </View>
      <View class="h-7 flex-row items-center gap-2">
        <View class="w-6" />
        <Text class="min-w-0 flex-1 text-xs text-muted-foreground">Remove glitches</Text>
        <Switch
          size="sm"
          accessibilityLabel={`Remove glitches on channel ${r().index}`}
          testID={`postproc:enable:${r().index}`}
          checked={r().enabled}
          disabled={props.disabled}
          onCheckedChange={({ checked }) => props.onEdit({ enabled: checked })}
        />
      </View>
        <View class="h-7 flex-row items-center gap-2">
          <View class="w-6" />
          <NumberInput
            size="sm"
            class="w-28"
            accessibilityLabel={`Glitch width of channel ${r().index}`}
            testID={`postproc:threshold:${r().index}`}
            min={MIN_THRESHOLD}
            max={MAX_THRESHOLD}
            step={1}
            unit="smp"
            value={r().threshold}
            disabled={props.disabled || !r().enabled}
            onChange={({ value }) => {
              if (value === null) return;
              props.onEdit({ threshold: Math.min(MAX_THRESHOLD, Math.max(MIN_THRESHOLD, Math.round(value))) });
            }}
          />
          <Select
            size="sm"
            class="min-w-0 flex-1"
            accessibilityLabel={`Glitch mode of channel ${r().index}`}
            testID={`postproc:mode:${r().index}`}
            items={modeItems}
            value={r().mode}
            disabled={props.disabled || !r().enabled}
            onValueChange={({ value }) => value && props.onEdit({ mode: value as GlitchMode })}
          />
        </View>
    </View>
  );
}
