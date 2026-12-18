// `NumberInput`: nsh/base's NumberInput drawn as nsh-shadcn's Input (the
// same frame, border, focus ring and text), with a step button at each end
// and an optional unit. Numbers use tabular numerals.
import { Text } from "nsh";
import { NumberInput as BaseNumberInput } from "nsh/base";
import { type ControlSize, fieldPadding, fieldSize } from "./density";
import { Icon } from "./Icon";
import { motionClass } from "./motion";

export interface NumberInputProps {
  /** The value (controlled), `null` for an empty field. */
  value?: number | null;
  defaultValue?: number | null;
  min?: number;
  max?: number;
  /** How far a step goes (default 1); Page Up / Page Down take ten. */
  step?: number;
  /** A unit after the number (`MHz`, `ms`). */
  unit?: string;
  placeholder?: string;
  /** `sm` 24pt, `md` 28pt (default), `lg` 32pt. */
  size?: ControlSize;
  disabled?: boolean;
  readonly?: boolean;
  /** The value fails the app's checks: a destructive border and ring. */
  invalid?: boolean;
  /** What screen readers call it, when no visible label names it. */
  accessibilityLabel?: string;
  /** Layout only. */
  class?: string;
  testID?: string;
  onChange?: (event: { value: number | null }) => void;
  onSubmit?: (event: { value: number | null }) => void;
}

// nsh-shadcn's Input frame (forms/input.rs), on the row around the field.
const FRAME =
  "flex-row items-center min-w-0 rounded-md border border-input bg-transparent shadow-xs dark:bg-input/30 " +
  "focus-within:border-ring focus-within:ring-[3px] focus-within:ring-ring/50 disabled:opacity-50";
const INVALID = "border-destructive ring-destructive/20 dark:ring-destructive/40";
const STEP =
  "h-full aspect-square items-center justify-center text-muted-foreground " +
  "enabled:hover:bg-accent enabled:hover:text-accent-foreground active:bg-muted disabled:opacity-40";

export function NumberInput(props: NumberInputProps) {
  const size = () => props.size ?? "md";
  return (
    <BaseNumberInput
      value={props.value}
      defaultValue={props.defaultValue}
      min={props.min ?? null}
      max={props.max ?? null}
      step={props.step ?? 1}
      placeholder={props.placeholder ?? null}
      disabled={props.disabled ?? false}
      readonly={props.readonly ?? false}
      accessibilityLabel={props.accessibilityLabel ?? null}
      testID={props.testID}
      onChange={props.onChange}
      onSubmit={props.onSubmit}
      class={`${FRAME} ${motionClass.wash} ${fieldSize[size()]} ${props.invalid ? INVALID : ""} ${props.class ?? ""}`}
      inputClass={`flex-1 min-w-0 ${fieldPadding[size()]} text-foreground tabular-nums placeholder:text-muted-foreground`}
      decrementButtonClass={`${STEP} rounded-s-md border-e border-input ${motionClass.wash}`}
      incrementButtonClass={`${STEP} rounded-e-md border-s border-input ${motionClass.wash}`}
      decrementButton={<Icon name="minus" size="sm" />}
      incrementButton={<Icon name="plus" size="sm" />}
      suffix={props.unit ? <Text class="pe-2 text-xs text-muted-foreground">{props.unit}</Text> : undefined}
    />
  );
}
