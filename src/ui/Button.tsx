// `Button` and `IconButton`: nsh-shadcn's Button at the desktop density
// (24/28/32pt), with icons from the app's Lucide set and a press that
// scales on the soft settle. `IconToggle`: an icon that is on or off, on
// nsh/base's Toggle (nsh-shadcn's Toggle is 32pt at the smallest).
import { Toggle as BaseToggle } from "nsh/base";
import { Button as ShadcnButton, type ButtonVariant, Spinner } from "nsh-shadcn";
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
  /** Working on it (starting, stopping): a spinner replaces the icon, and screen readers hear it is busy (not while it is
   * disabled: nsh-shadcn's Button then reports its disabled state only). */
  busy?: boolean;
  /** What the pointer hint says, with `shortcut`; no hint without it. */
  hint?: string;
  /** The keys that do the same, shown in the hint. */
  shortcut?: string;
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
      accessibilityState={props.busy ? { busy: true } : undefined}
      tooltip={props.hint ? hint(props.hint, props.shortcut) : undefined}
      leading={
        props.busy ? (
          <Spinner accessibilityLabel={null} class={controlIcon[size()] === "sm" ? "size-3.5" : "size-4"} />
        ) : props.icon ? (
          <Icon name={props.icon} size={controlIcon[size()]} />
        ) : undefined
      }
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

/** How an `IconToggle` shows that it is on: the toolbar's `accent` wash, or a `primary` fill (a choice that must stand out, as a header's trigger condition). */
export type IconToggleTone = "accent" | "primary";
export interface IconToggleProps {
  icon: IconName;
  /** What it turns on: its screen reader name and its hint. */
  label: string;
  /** The keys that do the same, shown in the hint. */
  shortcut?: string;
  pressed: boolean;
  tone?: IconToggleTone;
  /** `sm` 24pt, `md` 28pt (default), `lg` 32pt: a square. */
  size?: ControlSize;
  disabled?: boolean;
  class?: string;
  testID?: string;
  /** It was pressed: the state it asks for. */
  onPressedChange?: (pressed: boolean) => void;
}
const TOGGLE =
  "items-center justify-center rounded-md text-foreground outline-none " +
  "enabled:hover:bg-accent enabled:hover:text-accent-foreground dark:enabled:hover:bg-accent/50 " +
  "focus-visible:ring-[3px] focus-visible:ring-ring/50 disabled:opacity-50";
const TOGGLE_ON: Record<IconToggleTone, string> = {
  accent: "aria-pressed:bg-accent aria-pressed:text-accent-foreground",
  primary: "aria-pressed:bg-primary aria-pressed:text-primary-foreground",
};
const TOGGLE_SQUARE: Record<ControlSize, string> = { sm: "size-6", md: "size-7", lg: "size-8" };
export function IconToggle(props: IconToggleProps) {
  const size = () => props.size ?? "md";
  return (
    <BaseToggle
      accessibilityLabel={props.label}
      pressed={props.pressed}
      disabled={props.disabled ?? false}
      tooltip={hint(props.label, props.shortcut)}
      testID={props.testID}
      onChange={({ pressed }) => props.onPressedChange?.(pressed)}
      class={`${TOGGLE} ${TOGGLE_ON[props.tone ?? "accent"]} ${TOGGLE_SQUARE[size()]} ${motionClass.press} ${pressClass.icon} ${props.class ?? ""}`}
    >
      <Icon name={props.icon} size={controlIcon[size()]} />
    </BaseToggle>
  );
}
