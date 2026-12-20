// `Input`: nsh-shadcn's Input at the desktop density.
import type { ViewRef } from "nsh";
import { Input as ShadcnInput, type InputType } from "nsh-shadcn";
import { type ControlSize, fieldPadding, fieldSize } from "./density";

export interface InputProps {
  value?: string | null;
  defaultValue?: string | null;
  placeholder?: string;
  type?: InputType;
  /** `sm` 24pt, `md` 28pt (default), `lg` 32pt. */
  size?: ControlSize;
  disabled?: boolean;
  readonly?: boolean;
  /** The value fails the app's checks. */
  invalid?: boolean;
  /** What the field is for, when no visible label names it. */
  accessibilityLabel?: string;
  /** Layout only. */
  class?: string;
  testID?: string;
  onChange?: (event: { value: string }) => void;
  onSubmit?: (event: { value: string }) => void;
  /** It lost the keyboard focus. */
  onBlur?: () => void;
  /** The field's node, to focus it (`node.focus()`). */
  inputRef?: (node: ViewRef) => void;
}

export function Input(props: InputProps) {
  const size = () => props.size ?? "md";
  return (
    <ShadcnInput
      value={props.value}
      defaultValue={props.defaultValue}
      placeholder={props.placeholder ?? null}
      type={props.type ?? "text"}
      disabled={props.disabled ?? false}
      readonly={props.readonly ?? false}
      invalid={props.invalid ?? false}
      accessibilityLabel={props.accessibilityLabel ?? null}
      testID={props.testID}
      onChange={props.onChange}
      onSubmit={props.onSubmit}
      onBlur={props.onBlur}
      ref={props.inputRef}
      class={`${fieldSize[size()]} ${fieldPadding[size()]} py-0 ${props.class ?? ""}`}
    />
  );
}
