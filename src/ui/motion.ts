// The app's motion tokens, defined once. Components take their durations
// and curves from here, as classes (transitions) or as numbers (animated
// values, LayoutAnimation). Every class set ends in its `motion-reduce:`
// counterpart, and code that animates values checks `reduceMotion()`.
import { reduceMotion } from "nsh";

/** Durations in milliseconds. */
export const duration = {
  /** A hover wash, a color change. */
  instant: 120,
  /** A press, a control's state. */
  fast: 180,
  /** Moving into place: a selection sliding, a glyph swapping, a popup leaving. */
  base: 240,
  /** Reveals: a menu or dialog opening. */
  slow: 360,
} as const;

export type Duration = keyof typeof duration;

/** Curves as CSS timing functions (and `bezier` control points for
 * `LayoutAnimation`). */
export const easing = {
  /** Entering. */
  out: "ease-out",
  /** Between two places. */
  inOut: "ease-in-out",
  /** Leaving. */
  in: "ease-in",
  /** A press settling: AffectUI's long soft settle. */
  settle: "cubic-bezier(0.22, 1, 0.36, 1)",
} as const;

export const settleBezier: [number, number, number, number] = [0.22, 1, 0.36, 1];

/** Distances in points: a label rising, a popup sliding, items entering. */
export const distance = { sm: 4, md: 8, lg: 16 } as const;

/** Scales: a press, an icon button's press, an entrance. */
export const scale = { press: 0.97, pressIcon: 0.95, enter: 0.97 } as const;

/** The transition classes, one per job. Static strings so the build's
 * class check sees them; each stops under reduced motion. */
export const motionClass = {
  /** A hover wash or color change: `instant`, ease-out. */
  wash: "transition-colors duration-120 ease-out motion-reduce:transition-none",
  /** A press: colors and the scale, `fast`, on the soft settle. */
  press:
    "transition duration-180 ease-[cubic-bezier(0.22,1,0.36,1)] motion-reduce:transition-none",
  /** A control's state (checked, open): `fast`, ease-out. */
  state: "transition duration-180 ease-out motion-reduce:transition-none",
  /** Something moving into place: `base`, ease-in-out. */
  move: "transition duration-240 ease-in-out motion-reduce:transition-none",
  /** A reveal: `slow`, ease-out. */
  reveal: "transition duration-360 ease-out motion-reduce:transition-none",
} as const;

/** The pressed scale of a button, and of an icon button. */
export const pressClass = {
  button: "active:scale-[0.97] motion-reduce:active:scale-100",
  icon: "active:scale-[0.95] motion-reduce:active:scale-100",
} as const;

/** A duration, or 0 while the user asks for less motion. Reactive. */
export function ms(name: Duration): number {
  return reduceMotion() ? 0 : duration[name];
}
