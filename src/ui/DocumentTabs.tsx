// `DocumentTabs`: the open documents as a row of tabs (a browser's or an
// editor's), one per session. A press selects, the close button and a middle
// click close, the plus adds. The selected tab's fill slides to the tab the
// app selects (NSH moves it natively; instant under reduced motion). It is a
// tab list (nsh/base `Tabs`): one stop of Tab, Left and Right move between the
// tabs, screen readers hear each tab's name and whether it is selected.
import { createMotion, Text, View, type JSX } from "nsh";
import { Tab, Tabs } from "nsh/base";
import { IconButton } from "./Button";
import { Icon } from "./Icon";
import type { IconName } from "./icons";
import { motionClass, pressClass } from "./motion";

export interface DocumentTab {
  id: string;
  /** The tab's name: what it shows and what screen readers say. */
  title: string;
  icon: IconName;
  /** Something is running in it: a dot that breathes. */
  running?: boolean;
  /** Said after the name by screen readers, and the dot's own name. */
  runningLabel?: string;
  /** Whether it shows a close button; `true` by default. */
  closable?: boolean;
  /** What the close button says, for this tab ("Close Demo Device"). */
  closeLabel: string;
}

export interface DocumentTabsProps {
  /** What screen readers call the list. */
  label: string;
  tabs: DocumentTab[];
  /** The selected tab's id. */
  active: string | null;
  onSelect: (id: string) => void;
  onClose: (id: string) => void;
  /** The plus button after the tabs; left out, there is none. */
  onAdd?: () => void;
  /** The plus button's name and hint. */
  addLabel?: string;
  /** The keys that add a tab, for the hint. */
  addShortcut?: string;
  /** What the selected tab holds after its name (a menu of its own). */
  trailing?: (tab: DocumentTab) => JSX.Element;
  /** Layout only. */
  class?: string;
  testID?: string;
}

const TAB =
  "group h-7 max-w-52 flex-row items-center rounded-md text-muted-foreground outline-none " +
  "hover:text-foreground selected:text-foreground " +
  "focus-visible:ring-[3px] focus-visible:ring-ring/50 " +
  motionClass.wash;

function DocumentTabItem(props: { tab: DocumentTab; selected: boolean; p: DocumentTabsProps }) {
  const tab = () => props.tab;
  // A new tab fades in (`fast`); a closed one leaves at once, and the
  // indicator slides to the tab that takes its place.
  const motion = createMotion({ enter: "fadeIn", duration: 180 });
  return (
    <Tab
      accessibilityLabel={tab().title}
      accessibilityDescription={tab().running ? tab().runningLabel : undefined}
      selected={props.selected}
      testID={`session-tab:${tab().id}`}
      class={TAB}
      style={motion.style}
      onPress={() => props.p.onSelect(tab().id)}
    >
      {/* A middle click closes (the browser's convention). */}
      <View
        testID={`session-tab-body:${tab().id}`}
        class="h-7 min-w-0 flex-row items-center gap-1.5 ps-2.5 pe-1"
        onAuxClick={(e) => {
          if (e.button === "middle" && tab().closable !== false) props.p.onClose(tab().id);
        }}
      >
        <Icon name={tab().icon} size="sm" />
        <Text class="min-w-0 shrink truncate text-sm">
          {tab().title}
        </Text>
        <If when={tab().running}>
          <View
            testID={`session-running:${tab().id}`}
            accessibilityLabel={tab().runningLabel}
            class="size-1.5 rounded-full bg-success animate-pulse motion-reduce:animate-none"
          />
        </If>
        <If when={props.selected && props.p.trailing}>{() => props.p.trailing!(tab())}</If>
        <If when={tab().closable !== false}>
          <IconButton
            icon="x"
            size="sm"
            label={tab().closeLabel}
            testID={`session-close:${tab().id}`}
            class={`${pressClass.icon}`}
            onPress={() => props.p.onClose(tab().id)}
          />
        </If>
      </View>
    </Tab>
  );
}

export function DocumentTabs(props: DocumentTabsProps) {
  return (
    <Tabs
      orientation="horizontal"
      accessibilityLabel={props.label}
      testID={props.testID}
      indicatorClass="inset-y-0.5 rounded-md bg-accent"
      class={`min-w-0 shrink flex-row items-center gap-0.5 ${props.class ?? ""}`}
    >
      <Each of={props.tabs} key={(tab) => tab.id}>
        {(tab) => <DocumentTabItem tab={tab()} selected={props.active === tab().id} p={props} />}
      </Each>
      <If when={props.onAdd}>
        {() => (
          <View class="ps-1">
            <IconButton
              icon="plus"
              size="sm"
              label={props.addLabel ?? ""}
              shortcut={props.addShortcut}
              testID="session-add"
              onPress={props.onAdd}
            />
          </View>
        )}
      </If>
    </Tabs>
  );
}
