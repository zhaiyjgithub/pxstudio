// `Icon`: one Lucide glyph from the app's set, drawn in the text color
// around it. Sizes follow the density scale: `sm` 14pt (dense rows, the
// small controls), `md` 16pt (the default).
import { Icon as NshIcon } from "nsh-icon";
import { icons, type IconName } from "./icons";

export type IconSize = "sm" | "md";

const sizes: Record<IconSize, number> = { sm: 14, md: 16 };

export interface IconProps {
  /** The icon's Lucide name. */
  name: IconName;
  /** `sm` (14pt) or `md` (16pt, the default). */
  size?: IconSize;
  /** What screen readers say for an icon that stands alone and means
   * something. Without it the icon is decorative and hidden from them. */
  label?: string;
  /** Layout and a text color token (`text-muted-foreground`). */
  class?: string;
  /** For tests: finds the icon. */
  testID?: string;
}

export function Icon(props: IconProps) {
  return (
    <NshIcon
      icon={icons[props.name]}
      size={sizes[props.size ?? "md"]}
      label={props.label ?? null}
      class={props.class}
      testID={props.testID}
    />
  );
}

/** The point size of an icon size, for parts that must line up with it. */
export function iconPoints(size: IconSize): number {
  return sizes[size];
}
