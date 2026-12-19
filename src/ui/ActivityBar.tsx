// `ActivityBar`: a column of icon tabs at the window's edge, one per
// sidebar panel (as VS Code's activity bar). A press shows its panel; a press
// on the shown one hides the sidebar. It is a vertical tab list (nsh/base
// `Tabs`): one stop of Tab, Up and Down move between the icons, screen
// readers hear each icon's name and whether it is selected.
import { Tab, Tabs } from "nsh/base";
import { Icon } from "./Icon";
import type { IconName } from "./icons";
import { motionClass, pressClass } from "./motion";
import { hint } from "./Tooltip";
export interface ActivityItem {
  id: string;
  /** Its panel's name: the icon's screen reader name and hint. */
  label: string;
  icon: IconName;
  /** The keys that show it, for the hint. */
  shortcut?: string;
}
export interface ActivityBarProps {
  /** What screen readers call the bar. */
  label: string;
  items: ActivityItem[];
  /** The shown panel's id; `null` while the sidebar is hidden. */
  active: string | null;
  /** Show `id`, or hide the sidebar (`null`) when `id` is the shown one. */
  onActiveChange: (id: string | null) => void;
  /** Layout only. */
  class?: string;
  testID?: string;
}
const ITEM =
  "size-9 items-center justify-center text-muted-foreground outline-none " +
  "hover:text-foreground selected:text-foreground " +
  "focus-visible:ring-[3px] focus-visible:ring-ring/50 " +
  `${motionClass.wash} ${pressClass.icon}`;
export function ActivityBar(props: ActivityBarProps) {
  return (
    <Tabs
      orientation="vertical"
      accessibilityLabel={props.label}
      testID={props.testID}
      // The selection's fill slides between the icons (NSH moves it natively, `base` timing; instant under reduced motion).
      indicatorClass="inset-x-1 rounded-md bg-accent"
      class={`w-11 shrink-0 items-center gap-1 border-s border-border bg-background py-1 ${props.class ?? ""}`}
    >
      <Each of={props.items} key={(i) => i.id}>
        {(item) => (
          <Tab
            accessibilityLabel={item().label}
            selected={props.active === item().id}
            tooltip={hint(item().label, item().shortcut)}
            testID={`activity:${item().id}`}
            class={ITEM}
            onPress={() => props.onActiveChange(props.active === item().id ? null : item().id)}
          >
            <Icon name={item().icon} />
          </Tab>
        )}
      </Each>
    </Tabs>
  );
}
