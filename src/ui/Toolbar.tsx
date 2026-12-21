// `Toolbar`: a bar of icon actions in named groups, with the controls a
// group adds of its own (a select, a number input), that collapses the
// groups that no longer fit into a "More" menu, lowest priority first.
//
// The bar is nsh/base's Toolbar: one stop of Tab, the arrow keys, Home and
// End move between its actions, and screen readers hear a toolbar of
// groups. Its actions are nsh/base Buttons and Toggles drawn as nsh-shadcn's
// ghost icon buttons (nsh-shadcn's Button is a view with a button role, not
// an nsh/base Button, so a Toolbar would not take it as an item).
import { computed, signal, Text, View, type JSX } from "nsh";
import { Button as BaseButton, Toggle, Toolbar as BaseToolbar, ToolbarGroup, ToolbarSeparator } from "nsh/base";
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuTrigger,
} from "nsh-shadcn";
import { t } from "../i18n";
import { type ControlSize, controlHeight, controlIcon } from "./density";
import { Icon } from "./Icon";
import type { IconName } from "./icons";
import { motionClass, pressClass } from "./motion";
import { hint } from "./Tooltip";

export interface ToolbarAction {
  /** Stable id, unique in the toolbar. */
  id: string;
  /** What it does: its screen reader name, hint and overflow menu label. */
  label: string;
  /** What the pointer hint says when `label` is not all of it. */
  hint?: string;
  icon: IconName;
  /** The keys that do the same, shown in the hint and the menu. */
  shortcut?: string;
  disabled?: boolean;
  /** Set for an on/off action (a toggle): whether it is on. */
  pressed?: boolean;
  onPress?: () => void;
  /** A toggle asks for its other state. */
  onPressedChange?: (pressed: boolean) => void;
}

export interface ToolbarGroupSpec {
  /** Stable id, unique in the toolbar. */
  id: string;
  /** What screen readers call the group. */
  label: string;
  /** Icon actions; a group of actions can collapse into the overflow menu. */
  actions?: ToolbarAction[];
  /** Controls of the group's own (a Select, a NumberInput), after its
   * actions. A group with content never collapses. */
  content?: () => JSX.Element;
  /** Groups with a lower priority collapse first (default 0); among equal
   * priorities the last group goes first. */
  priority?: number;
}

export interface ToolbarProps {
  /** What screen readers call the toolbar. */
  label: string;
  groups: ToolbarGroupSpec[];
  /** `sm` 24pt, `md` 28pt (default), `lg` 32pt; one size throughout. */
  size?: ControlSize;
  /** Every action is disabled. */
  disabled?: boolean;
  /** Layout only. */
  class?: string;
  testID?: string;
}

const ITEM =
  "items-center justify-center rounded-md text-foreground outline-none " +
  "enabled:hover:bg-accent enabled:hover:text-accent-foreground dark:enabled:hover:bg-accent/50 " +
  "focus-visible:ring-[3px] focus-visible:ring-ring/50 disabled:opacity-50";
const TOGGLE_ON = "aria-pressed:bg-accent aria-pressed:text-accent-foreground";
const SQUARE: Record<ControlSize, string> = { sm: "size-6", md: "size-7", lg: "size-8" };
// A separator is a hairline with 4pt on each side.
const SEPARATOR_WIDTH = 9;

export function Toolbar(props: ToolbarProps) {
  const size = () => props.size ?? "md";
  const width = signal(0);
  const widths = signal<Record<string, number>>({});

  const measure = (id: string, w: number) => {
    if (widths()[id] !== w) widths.update((all) => ({ ...all, [id]: w }));
  };

  // The groups that do not fit, by id.
  const hidden = computed(() => {
    const available = width();
    const all = widths();
    const groups = props.groups;
    const none = new Set<string>();
    if (available <= 0) return none;
    // Each group's measured width includes the separator before it.
    const w = (g: ToolbarGroupSpec) => all[g.id] ?? 0;
    let total = groups.reduce((sum, g) => sum + w(g), 0);
    if (total <= available) return none;
    const reserve = controlHeight[size()] + SEPARATOR_WIDTH;
    const candidates = groups
      .map((g, index) => ({ g, index }))
      .filter(({ g }) => (g.actions?.length ?? 0) > 0 && !g.content)
      .sort((a, b) => (a.g.priority ?? 0) - (b.g.priority ?? 0) || b.index - a.index);
    const out = new Set<string>();
    for (const { g } of candidates) {
      if (total + reserve <= available) break;
      out.add(g.id);
      total -= w(g);
    }
    return out;
  });

  const shown = () => props.groups.filter((g) => !hidden().has(g.id));
  const collapsed = () => props.groups.filter((g) => hidden().has(g.id));

  // `a` follows the action as the groups change (its label, icon, state);
  // whether it is a toggle is read once, when its item is made.
  const action = (a: () => ToolbarAction) => {
    const cls = () => `${ITEM} ${SQUARE[size()]} ${motionClass.press} ${pressClass.icon}`;
    const glyph = () => <Icon name={a().icon} size={controlIcon[size()]} />;
    return a().pressed === undefined ? (
      <BaseButton
        accessibilityLabel={a().label}
        disabled={a().disabled ?? false}
        tooltip={hint(a().hint ?? a().label, a().shortcut)}
        testID={`toolbar:${a().id}`}
        onPress={() => a().onPress?.()}
        class={cls()}
      >
        {glyph()}
      </BaseButton>
    ) : (
      <Toggle
        accessibilityLabel={a().label}
        pressed={a().pressed ?? false}
        disabled={a().disabled ?? false}
        tooltip={hint(a().hint ?? a().label, a().shortcut)}
        testID={`toolbar:${a().id}`}
        onChange={({ pressed }) => a().onPressedChange?.(pressed)}
        class={`${cls()} ${TOGGLE_ON}`}
      >
        {glyph()}
      </Toggle>
    );
  };

  return (
    <View
      class={`min-w-0 flex-row items-center ${props.class ?? ""}`}
      testID={props.testID}
      onLayout={(e) => width.set(e.bounds.size.width)}
    >
      <BaseToolbar
        accessibilityLabel={props.label}
        disabled={props.disabled ?? false}
        class="min-w-0 flex-1 flex-row items-center overflow-hidden"
      >
        <Each of={shown()} key={(g) => g.id}>
          {(g, i) => (
            <View class="flex-row items-center" onLayout={(e) => measure(g().id, e.bounds.size.width)}>
              <If when={i() > 0}>
                <ToolbarSeparator class="mx-1 h-4 w-px bg-border" />
              </If>
              <ToolbarGroup accessibilityLabel={g().label} class="flex-row items-center gap-0.5">
                <Each of={g().actions ?? []} key={(a) => a.id}>
                  {(a) => action(a)}
                </Each>
                <If when={g().content}>{(content) => content()()}</If>
              </ToolbarGroup>
            </View>
          )}
        </Each>
        <If when={collapsed().length > 0}>
          <ToolbarSeparator class="mx-1 h-4 w-px bg-border" />
          <DropdownMenu
            align="end"
            trigger={
              <DropdownMenuTrigger
                variant="ghost"
                size={size() === "sm" ? "icon-xs" : "icon-sm"}
                accessibilityLabel={t("ui.more")}
                // nsh-shadcn's trigger has no role of its own (see DESIGN.md).
                role="button"
                class={SQUARE[size()]}
              >
                <Icon name="ellipsis" size={controlIcon[size()]} />
              </DropdownMenuTrigger>
            }
          >
            <Each of={collapsed()} key={(g) => g.id}>
              {(g, gi) => (
                <View>
                  <If when={gi() > 0}>
                    <DropdownMenuSeparator />
                  </If>
                  <Each of={g().actions ?? []} key={(a) => a.id}>
                    {(a) =>
                      a().pressed === undefined ? (
                        <DropdownMenuItem
                          label={a().label}
                          disabled={a().disabled ?? false}
                          onSelect={() => a().onPress?.()}
                        >
                          {a().shortcut ? <DropdownMenuShortcut keys={a().shortcut!} /> : null}
                        </DropdownMenuItem>
                      ) : (
                        <DropdownMenuCheckboxItem
                          label={a().label}
                          checked={a().pressed ?? false}
                          disabled={a().disabled ?? false}
                          onCheckedChange={({ checked }) => a().onPressedChange?.(checked)}
                        />
                      )
                    }
                  </Each>
                </View>
              )}
            </Each>
          </DropdownMenu>
        </If>
      </BaseToolbar>
    </View>
  );
}

/** A label inside a toolbar group (a unit, a short caption). */
export function ToolbarText(props: { text: string }) {
  return <Text class="px-1 text-xs text-muted-foreground">{props.text}</Text>;
}
