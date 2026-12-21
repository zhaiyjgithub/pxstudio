// `Dock`: nsh/base's DockArea drawn with nsh-shadcn's tokens: tab bars of
// line tabs, hairline handles that show the ring color while dragged, a
// muted drop indicator, and panel titles from the app.
import { split, Text, View, type JSX } from "nsh";
import { DockArea, type DockAreaProps, type DockTab } from "nsh/base";
import { t } from "../i18n";
import { motionClass } from "./motion";

export type {
  DockAreaLayout,
  DockAreaRef,
  DockNode,
  DockPanel,
  DockPanelOptions,
  DockPlacement,
  DockRegion,
  DockTab,
} from "nsh/base";

export interface DockProps
  extends Omit<
    DockAreaProps,
    | "class"
    | "style"
    | "renderTab"
    | `${string}Class`
    | `${string}Style`
    | "handleAccessibilityLabel"
  > {
  /** A panel's title, for its tab and screen readers. */
  title: (panel: string) => string;
  /** Layout only: its size in its parent (`flex-1`). */
  class?: string;
}

const TAB =
  "h-8 flex-row items-center px-3 text-muted-foreground hover:text-foreground " +
  "selected:text-foreground selected:bg-background " +
  motionClass.wash;

export function Dock(props: DockProps) {
  const [own, rest] = split(props, ["title", "class"]);
  return (
    <DockArea
      class={`bg-background ${own.class ?? ""}`}
      groupClass="bg-background"
      tabBarClass="h-8 flex-row border-b border-border bg-muted/40"
      tabClass={TAB}
      contentClass="bg-background"
      handleClass={`bg-border group-hover:bg-ring group-active:bg-ring ${motionClass.wash}`}
      dropIndicatorClass="rounded-md border border-ring bg-primary/10"
      dockClass="bg-background"
      drawerClass="border-e border-border bg-background"
      sheetClass="rounded-t-lg border-t border-border bg-background"
      backdropClass="bg-foreground/20"
      handleAccessibilityLabel={t("ui.resize")}
      renderTab={(tab: DockTab): JSX.Element => <Text class="text-sm">{own.title(tab.panel)}</Text>}
      renderDragPreview={(tab: DockTab) => (
        <View class="rounded-md border border-border bg-popover px-3 py-1 shadow-md">
          <Text class="text-sm text-popover-foreground">{own.title(tab.panel)}</Text>
        </View>
      )}
      {...rest}
    />
  );
}
