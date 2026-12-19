// The sidebar: the shown panel's title and content, the full height of the
// window under the toolbar. The activity bar next to it chooses the panel.
import { Text, View } from "nsh";
import type { Core } from "../store/core";
import { Placeholder, specOf, titleOf } from "./panels";
export function Sidebar(props: { core: Core; panel: string }) {
  return (
    <View class="flex-1 bg-background" testID="sidebar" accessibilityLabel={titleOf(props.panel)}>
      <View class="h-9 shrink-0 flex-row items-center border-b border-border px-3">
        <Text class="text-sm font-medium">{titleOf(props.panel)}</Text>
      </View>
      <View class="flex-1">{specOf(props.panel)?.render?.(props.core) ?? <Placeholder title={titleOf(props.panel)} />}</View>
    </View>
  );
}
