// The Device panel: the demo device's pattern and the channels, each
// switched on or off and named. (The device's own options, read from its
// SR_CONF description, join it when the core exposes them.)
import { Text, View } from "nsh";
import { Button, Checkbox, Field, FieldLabel, Input, ScrollArea, Select } from "../../ui";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
export function DevicePanel(props: { core: Core }) {
  const core = props.core;
  const locked = () => core.running();
  const setAll = (enabled: boolean) => {
    for (const t of core.traces()) if (t.enabled !== enabled) act(core.session()?.setTrace(t.index, { enabled }));
  };
  const enabled = () => core.traces().filter((t) => t.enabled).length;
  return (
    <ScrollArea class="flex-1">
      <View class="gap-4 p-3">
        <If when={core.sampleConfig()?.pattern}>
          {(pattern) => (
            <Field>
              <FieldLabel label="Demo pattern" />
              <Select
                accessibilityLabel="Demo pattern"
                testID="device:pattern"
                class="w-full"
                items={(core.sampleConfig()?.patterns ?? []).map((p) => ({ value: p, title: p }))}
                value={pattern()}
                disabled={locked()}
                onValueChange={({ value }) => value && act(core.session()?.setDemoPattern(value))}
              />
            </Field>
          )}
        </If>
        <View class="gap-1">
          <View class="h-7 flex-row items-center gap-2">
            <Text class="flex-1 text-sm font-medium">Channels</Text>
            <Text class="text-xs tabular-nums text-muted-foreground">{`${enabled()} of ${core.traces().length}`}</Text>
            <Button label="All" size="sm" variant="ghost" disabled={locked()} onPress={() => setAll(true)} />
            <Button label="None" size="sm" variant="ghost" disabled={locked()} onPress={() => setAll(false)} />
          </View>
          <Each of={core.traces()} key={(t) => t.index}>
            {(t) => (
              <View class="h-7 flex-row items-center gap-2" testID={`channel:${t().index}`}>
                <Checkbox
                  accessibilityLabel={`Capture channel ${t().index}`}
                  checked={t().enabled}
                  disabled={locked()}
                  onCheckedChange={({ checked }) => act(core.session()?.setTrace(t().index, { enabled: checked }))}
                />
                {/* The channel's own color is user data (the trace model), not a theme token. */}
                <View class="size-2.5 rounded-full" style={{ backgroundColor: t().color || undefined }} />
                <Text class="w-6 text-xs tabular-nums text-muted-foreground">{String(t().index)}</Text>
                <Input
                  size="sm"
                  accessibilityLabel={`Name of channel ${t().index}`}
                  class="min-w-0 flex-1"
                  defaultValue={t().name}
                  disabled={locked()}
                  onChange={({ value }) => act(core.session()?.setTrace(t().index, { name: value }))}
                />
              </View>
            )}
          </Each>
        </View>
      </View>
    </ScrollArea>
  );
}
