// The Device panel: the demo device's pattern, the options the driver
// lists (a Switch, Select or NumberInput per option kind), and the
// channels, each switched on or off and named.
import { Text, View } from "nsh";
import type { DeviceOption, DeviceOptionValue } from "pxstudio-core";
import { Button, Checkbox, Field, FieldLabel, Input, NumberInput, ScrollArea, Select, Switch } from "../../ui";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
function OptionRow(props: { core: Core; option: DeviceOption }) {
  const core = props.core;
  const o = () => props.option;
  const off = () => core.running() || o().locked;
  const set = (value: DeviceOptionValue) => act(core.session()?.setDeviceOption(o().id, value));
  return (
    <>
      <If when={o().kind === "bool"}>
        <View class="h-7 flex-row items-center gap-2">
          <Text class="min-w-0 flex-1 text-sm">{o().label}</Text>
          <Switch
            size="sm"
            accessibilityLabel={o().label}
            testID={`device-option:${o().id}`}
            checked={o().boolValue ?? false}
            disabled={off()}
            onCheckedChange={({ checked }) => set({ boolValue: checked })}
          />
        </View>
      </If>
      <If when={o().kind === "choice"}>
        <Field>
          <FieldLabel label={o().label} />
          <Select
            accessibilityLabel={o().label}
            testID={`device-option:${o().id}`}
            class="w-full"
            items={o().choices.map((c) => ({ value: c.id, title: c.label }))}
            value={o().choiceValue ?? undefined}
            disabled={off()}
            onValueChange={({ value }) => value && value !== o().choiceValue && set({ choiceValue: value })}
          />
        </Field>
      </If>
      <If when={o().kind === "number"}>
        <Field>
          <FieldLabel label={o().label} />
          <NumberInput
            accessibilityLabel={o().label}
            testID={`device-option:${o().id}`}
            class="w-full"
            min={o().min ?? undefined}
            max={o().max ?? undefined}
            step={o().step ?? 1}
            unit={o().unit || undefined}
            value={o().numberValue ?? null}
            disabled={off()}
            onChange={({ value }) => {
              if (value === null) return;
              const places = 10 ** o().decimals;
              const next = Math.round(value * places) / places;
              if (next !== o().numberValue) set({ numberValue: next });
            }}
          />
        </Field>
      </If>
    </>
  );
}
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
        <If when={core.deviceOptions().length > 0}>
          <View class="gap-2" testID="device:options">
            <Text class="h-7 text-sm font-medium">Options</Text>
            <Each of={core.deviceOptions()} key={(o) => o.id}>
              {(o) => <OptionRow core={core} option={o()} />}
            </Each>
          </View>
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
