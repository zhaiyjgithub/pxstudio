// `ColorPicker`: a swatch that opens a popover of palette swatches and a hex
// field. The value is `#rrggbb` (data such as a trace's color, not a theme
// token), so the swatches here are data too: the usual logic analyzer trace
// colors, which stay legible on both the light and the dark waveform.
import { signal, View } from "nsh";
import { Popover, PopoverContent } from "nsh-shadcn";
import { t } from "../i18n";
import { Input } from "./Input";
import { motionClass, pressClass } from "./motion";

/** Trace colors offered as swatches. */
export const tracePalette = [
  "#e5484d",
  "#f76b15",
  "#f5c000",
  "#30a46c",
  "#12a594",
  "#0090ff",
  "#6e56cf",
  "#d6409f",
  "#8b8d98",
  "#ffffff",
] as const;

/** `#rrggbb` (lowercase) from `#rrggbb`, `rrggbb` or `#rrggbbaa`; `null` when `text` is none of them. */
export function parseHex(text: string): string | null {
  const m = /^#?([0-9a-f]{6})(?:[0-9a-f]{2})?$/i.exec(text.trim());
  return m ? `#${m[1].toLowerCase()}` : null;
}

export interface ColorPickerProps {
  /** `#rrggbb` or `#rrggbbaa`. */
  value: string;
  /** What the swatch is for: its screen reader name. */
  label: string;
  /** A color was chosen: `#rrggbb`. */
  onChange: (value: string) => void;
  disabled?: boolean;
  /** Layout only. */
  class?: string;
  testID?: string;
}

export function ColorPicker(props: ColorPickerProps) {
  const open = signal(false);
  const draft = signal<string | null>(null);
  const shown = () => parseHex(props.value) ?? "#8b8d98";
  const pick = (hex: string) => {
    props.onChange(hex);
    draft.set(null);
    open.set(false);
  };
  const entered = () => draft() ?? shown();
  return (
    <Popover
      open={open()}
      onOpenChange={(e) => {
        open.set(e.open && !props.disabled);
        if (!e.open) draft.set(null);
      }}
      side="bottom"
      align="start"
      trigger={
        <View
          role="button"
          focusable
          accessibilityLabel={props.label}
          accessibilityState={{ disabled: props.disabled ?? false }}
          testID={props.testID}
          style={{ backgroundColor: shown() }}
          class={`size-4 rounded-sm border ${props.disabled ? "opacity-50" : ""} border-border outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50 ${motionClass.wash} ${pressClass.icon} ${props.class ?? ""}`}
        />
      }
    >
      <PopoverContent>
        <View class="w-44 gap-2">
          <View class="flex-row flex-wrap gap-1.5">
            <Each of={[...tracePalette]}>
              {(c) => (
                <View
                  role="button"
                  focusable
                  accessibilityLabel={t("ui.color", { value: c() })}
                  accessibilityState={{ selected: shown() === c() }}
                  style={{ backgroundColor: c() }}
                  class={`size-5 rounded-sm border outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50 ${
                    shown() === c() ? "border-foreground" : "border-border"
                  } ${pressClass.icon}`}
                  onPress={() => pick(c())}
                />
              )}
            </Each>
          </View>
          <Input
            size="sm"
            accessibilityLabel={t("ui.hexColor")}
            value={entered()}
            invalid={draft() !== null && parseHex(draft()!) === null}
            onChange={(e) => draft.set(e.value)}
            onSubmit={(e) => {
              const hex = parseHex(e.value);
              if (hex) pick(hex);
            }}
          />
        </View>
      </PopoverContent>
    </Popover>
  );
}
