// `Select`: one value from a list its trigger opens, drawn as nsh-shadcn's
// Select at the desktop density (24/28/32pt). It is nsh/base's Select with
// nsh-shadcn's classes (menus/select.rs, 0.1.3): nsh-shadcn's own Select
// puts the app's `class` on a box around a fixed 32 or 36pt trigger, so its
// height cannot follow the app's scale.
import { computed, Text, View } from "nsh";
import { Select as BaseSelect, type SelectItem as BaseItem } from "nsh/base";
import { type ControlSize, controlIcon, fieldPadding, fieldSize } from "./density";
import { Icon } from "./Icon";
/** An item: nsh/base's, with an optional `detail` its row shows after the title in muted text
 * (`128K · 5.243 ms`). The closed trigger and screen readers use the title only. */
export interface SelectItem extends BaseItem {
  detail?: string;
}
export interface SelectProps {
  items: SelectItem[];
  /** The chosen item's value (controlled); `null` for none. */
  value?: string | null;
  defaultValue?: string | null;
  /** What the trigger says while nothing is chosen. */
  placeholder?: string;
  /** `sm` 24pt, `md` 28pt (default), `lg` 32pt. */
  size?: ControlSize;
  disabled?: boolean;
  /** The value fails the app's checks: a destructive border. */
  invalid?: boolean;
  /** What screen readers call it: what the choice is for. */
  accessibilityLabel: string;
  /** Layout only: its width (the trigger fills it; a longer title is cut short, the chevron stays inside). */
  class?: string;
  testID?: string;
  onValueChange?: (event: { value: string | null }) => void;
  onOpenChange?: (event: { open: boolean }) => void;
}
const TRIGGER =
  "flex-row items-center justify-between gap-2 rounded-md border border-input bg-transparent " +
  "whitespace-nowrap shadow-xs transition outline-none " +
  "focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50 " +
  "disabled:opacity-50 dark:bg-input/30 dark:hover:bg-input/50";
const INVALID = "border-destructive ring-destructive/20 dark:ring-destructive/40";
const POPUP =
  "min-w-[8rem] rounded-md border border-border bg-popover text-popover-foreground shadow-md " +
  "transition duration-150 ease-[cubic-bezier(0.25,0.1,0.25,1)]";
const PRESENCE = "opacity-0 scale-95";
const ITEM =
  "group relative w-full flex-col items-stretch rounded-sm py-1.5 pr-8 pl-2 text-sm " +
  "focus:bg-accent focus:text-accent-foreground disabled:opacity-50";
const INDICATOR = "absolute -right-6 size-3.5 items-center justify-center opacity-0 group-selected:opacity-100";
export function Select(props: SelectProps) {
  const size = () => props.size ?? "md";
  const title = computed(() => props.items.find((i) => i.value === props.value)?.title ?? null);
  const base = computed(() => props.items.map(({ detail: _, ...item }) => item));
  const detail = (value: string) => props.items.find((i) => i.value === value)?.detail;
  return (
    <View class={`w-fit ${props.class ?? ""}`}>
      <BaseSelect
        items={base()}
        value={props.value}
        defaultValue={props.defaultValue}
        placeholder={props.placeholder ?? null}
        disabled={props.disabled ?? false}
        accessibilityLabel={props.accessibilityLabel}
        testID={props.testID}
        popupClass={POPUP}
        popupStartingClass={PRESENCE}
        popupEndingClass={PRESENCE}
        listClass="p-1"
        itemClass={ITEM}
        groupClass="px-2 py-1.5 text-xs text-muted-foreground"
        onChange={(e) => props.onValueChange?.(e)}
        onOpenChange={(e) => props.onOpenChange?.({ open: e.open })}
        renderItem={(entry) => (
          <View class="flex-1 flex-row items-center gap-2">
            <Text class="text-sm line-clamp-1">{entry.title}</Text>
            <If when={detail(entry.value)}>
              {(d) => <Text class="text-sm text-muted-foreground line-clamp-1">{`· ${d()}`}</Text>}
            </If>
            <View class={INDICATOR}>
              <Icon name="check" size="md" class="text-muted-foreground" />
            </View>
          </View>
        )}
        trigger={
          <View
            class={`${TRIGGER} ${fieldSize[size()]} ${fieldPadding[size()]} ${props.invalid ? INVALID : ""}`}
          >
            <Text
              class={`min-w-0 shrink line-clamp-1 ${title() === null ? "text-muted-foreground" : "text-foreground"}`}
             
            >
              {title() ?? props.placeholder ?? ""}
            </Text>
            <Icon
              name="chevron-down"
              size={controlIcon[size()]}
              class="shrink-0 text-muted-foreground opacity-50"
              testID={props.testID ? `${props.testID}:chevron` : undefined}
            />
          </View>
        }
      />
    </View>
  );
}
