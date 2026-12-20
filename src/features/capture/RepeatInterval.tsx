// The repeat interval: seconds between captures in Repeat mode. A popover on
// the "Interval" button; OK applies it. Devices that fix the interval (the
// demo, stream mode) never show it.
import { signal, Text, View } from "nsh";
import { Button, DropdownMenuTrigger, NumberInput, Popover, PopoverContent, Slider } from "../../ui";
export const MIN_INTERVAL = 0.1;
export const MAX_INTERVAL = 10;
/** The field's value as the core takes it: 0.1 s steps within the range. */
export function clampInterval(value: number | null | undefined, fallback: number): number {
  if (value === null || value === undefined || !Number.isFinite(value)) return fallback;
  return Math.min(MAX_INTERVAL, Math.max(MIN_INTERVAL, Math.round(value * 10) / 10));
}
export function RepeatInterval(props: {
  open: boolean;
  /** The interval now, in seconds. */
  value: number;
  onOpenChange: (open: boolean) => void;
  onApply: (seconds: number) => void;
}) {
  const draft = signal<number | null>(null);
  const shown = () => draft() ?? props.value;
  return (
    <Popover
      open={props.open}
      onOpenChange={({ open }) => {
        if (open) draft.set(null);
        props.onOpenChange(open);
      }}
      align="start"
      trigger={
        <DropdownMenuTrigger
          variant="outline"
          size="sm"
          label="Interval"
          accessibilityLabel="Repeat interval"
          testID="capture:interval"
          role="button"
          class="h-7 px-2.5"
        />
      }
    >
      <PopoverContent class="w-64 gap-3">
        <Text class="text-sm font-medium">Repeat interval</Text>
        <View class="flex-row items-center gap-2">
          <NumberInput
            accessibilityLabel="Repeat interval (s)"
            testID="capture:interval-value"
            class="flex-1"
            min={MIN_INTERVAL}
            max={MAX_INTERVAL}
            step={0.1}
            unit="s"
            value={shown()}
            onChange={({ value }) => draft.set(value)}
            onSubmit={({ value }) => props.onApply(clampInterval(value, props.value))}
          />
        </View>
        <Slider
          accessibilityLabel="Repeat interval slider"
          testID="capture:interval-slider"
          min={0}
          max={10}
          step={1}
          value={[Math.round(shown())]}
          onValueChange={({ value }) => draft.set(clampInterval(value[0], props.value))}
        />
        <View class="flex-row justify-end gap-2">
          <Button
            variant="outline"
            size="sm"
            label="Cancel"
            accessibilityLabel="Cancel interval"
            testID="capture:interval-cancel"
            onPress={() => props.onOpenChange(false)}
          />
          <Button
            size="sm"
            label="OK"
            accessibilityLabel="Apply interval"
            testID="capture:interval-ok"
            onPress={() => props.onApply(clampInterval(shown(), props.value))}
          />
        </View>
      </PopoverContent>
    </Popover>
  );
}
