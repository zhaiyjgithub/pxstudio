// `Button` and `IconButton`: nsh-shadcn's Button at the desktop density
// (24/28/32pt), with icons from the app's Lucide set and a press that
// scales on the soft settle.
import { Button as ShadcnButton, type ButtonVariant } from "nsh-shadcn";
import { type ControlSize, controlIcon } from "./density";
import { Icon } from "./Icon";
import type { IconName } from "./icons";
import { motionClass, pressClass } from "./motion";
import { hint } from "./Tooltip";

export type { ButtonVariant };

// nsh-shadcn's sizes are 24 (xs), 32 (sm), 36 and 40; `md` is 28.
const shadcnSize = { sm: "xs", md: "sm", lg: "sm" } as const;
const shadcnIconSize = { sm: "icon-xs", md: "icon-sm", lg: "icon-sm" } as const;
const textSize: Record<ControlSize, string> = { sm: "", md: "h-7 px-2.5", lg: "" };
const iconSize: Record<ControlSize, string> = { sm: "", md: "size-7", lg: "" };

export interface ButtonProps {
  /** What it says, and what screen readers say. */
  label: string;
  /** `default` (the primary commit), `secondary`, `outline`, `ghost`,
   * `destructive` or `link`. */
  variant?: ButtonVariant;
  /** `sm` 24pt, `md` 28pt (default), `lg` 32pt. */
  size?: ControlSize;
  /** An icon before the label. */
  icon?: IconName;
  disabled?: boolean;
  /** A screen reader name that says more than the label. */
  accessibilityLabel?: string;
  /** Layout only: width, flex, margin. */
  class?: string;
  testID?: string;
  onPress?: () => void;
}

export function Button(props: ButtonProps) {
  const size = () => props.size ?? "md";
  return (
    <ShadcnButton
      label={props.label}
      variant={props.variant ?? "default"}
      size={shadcnSize[size()]}
      disabled={props.disabled ?? false}
      accessibilityLabel={props.accessibilityLabel ?? null}
      leading={props.icon ? <Icon name={props.icon} size={controlIcon[size()]} /> : undefined}
      testID={props.testID}
      onPress={props.onPress}
      class={`${textSize[size()]} ${motionClass.press} ${pressClass.button} ${props.class ?? ""}`}
    />
  );
}

export interface IconButtonProps {
  /** The icon. */
  icon: IconName;
  /** What it does: its screen reader name and its hint. */
  label: string;
  /** The keys that do the same, shown in the hint. */
  shortcut?: string;
  /** `ghost` (default, for toolbars), `outline`, `secondary`, `default`,
   * `destructive`. */
  variant?: ButtonVariant;
  /** `sm` 24pt, `md` 28pt (default), `lg` 32pt: a square. */
  size?: ControlSize;
  disabled?: boolean;
  class?: string;
  testID?: string;
  onPress?: () => void;
}

export function IconButton(props: IconButtonProps) {
  const size = () => props.size ?? "md";
  return (
    <ShadcnButton
      variant={props.variant ?? "ghost"}
      size={shadcnIconSize[size()]}
      disabled={props.disabled ?? false}
      accessibilityLabel={props.label}
      leading={<Icon name={props.icon} size={controlIcon[size()]} />}
      tooltip={hint(props.label, props.shortcut)}
      testID={props.testID}
      onPress={props.onPress}
      class={`${iconSize[size()]} ${motionClass.press} ${pressClass.icon} ${props.class ?? ""}`}
    />
  );
}
