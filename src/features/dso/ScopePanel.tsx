// The Scope sidebar panel: the vertical settings of each oscilloscope or
// analog channel and, in oscilloscope mode, the automatic measurements. The
// settings live in the core (`Session.channelConfigs()`); the panel only
// calls `setChannelConfig`.
import { View } from "nsh";
import type { Core } from "../../store/core";
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle, ScrollArea } from "../../ui";
import { ChannelCards } from "./ChannelCard";
import { MeasureTable } from "./MeasureTable";

export function ScopePanel(props: { core: Core }) {
  const core = props.core;
  const hasChannels = () => core.channelConfigs().length > 0;
  return (
    <If
      when={hasChannels()}
      else={
        <Empty>
          <EmptyHeader>
            <EmptyTitle title="No scope channels" />
            <EmptyDescription description="Switch to oscilloscope mode to set volts per division and measure." />
          </EmptyHeader>
        </Empty>
      }
    >
      <ScrollArea class="flex-1">
        <View class="gap-3 p-3" testID="scope:panel">
          <ChannelCards core={core} />
          <If when={core.sampleConfig()?.workMode === "dso"}>
            <MeasureTable core={core} />
          </If>
        </View>
      </ScrollArea>
    </If>
  );
}
