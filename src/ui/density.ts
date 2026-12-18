// The desktop density scale. One `size` sets a control's height, padding,
// text and icon together: `sm` 24pt, `md` 28pt (the default), `lg` 32pt.
// Table rows are 28pt; icons 14 or 16pt; numbers use tabular numerals.
import type { IconSize } from "./Icon";

export type ControlSize = "sm" | "md" | "lg";

/** Control heights in points. */
export const controlHeight: Record<ControlSize, number> = { sm: 24, md: 28, lg: 32 };

/** The icon size that goes with each control size. */
export const controlIcon: Record<ControlSize, IconSize> = { sm: "sm", md: "md", lg: "md" };

/** Body rows of tables and lists, in points. */
export const rowHeight = 28;

/** Classes for a text field's frame and text at each size (inputs, number
 * inputs and selects share them, so text in a field starts on one line). */
export const fieldSize: Record<ControlSize, string> = {
  sm: "h-6 text-xs",
  md: "h-7 text-sm",
  lg: "h-8 text-sm",
};

/** Horizontal padding of a field's text at each size. */
export const fieldPadding: Record<ControlSize, string> = { sm: "px-2", md: "px-2.5", lg: "px-3" };
