// The Device panel: the demo device's pattern, the options the driver
// lists (a Switch, Select or NumberInput per option kind), and the
// channels, each switched on or off and named.
import { signal, Text, View } from "nsh";
import type { DeviceOption, DeviceOptionValue, TraceInfo } from "pxstudio-core";
import { Button, Checkbox, Field, FieldLabel, Input, NumberInput, ScrollArea, Select, Switch } from "../../ui";
import { t } from "../../i18n";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
/* A channel's name field: it holds only the name the user typed; the
 * placeholder shows the name in use (a decoder's `I²C SDA` or the driver's).
 * The text is set on Enter or when the field loses focus; an empty field goes
 * back to the automatic name. While the user types, the draft is the field's. */
function ChannelName(props: { core: Core; channel: TraceInfo; disabled: boolean }) {
  const draft = signal<string | null>(null);
  const typed = () => (props.channel.custom ? props.channel.name : "");
  const commit = () => {
    const text = draft();
    draft.set(null);
    if (text === null || text.trim() === typed()) return;
    act(props.core.session()?.setTrace(props.channel.index, { name: text.trim() }));
  };
  return (
    <Input
      size="sm"
      accessibilityLabel={t("device.channelName", { index: props.channel.index })}
      class="min-w-0 flex-1"
      value={draft() ?? typed()}
      placeholder={props.channel.name}
      disabled={props.disabled}
      onChange={({ value }) => draft.set(value)}
      onSubmit={commit}
      onBlur={commit}
    />
  );
}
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
              <FieldLabel label={t("device.pattern")} />
              <Select
                accessibilityLabel={t("device.pattern")}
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
            <Text class="h-7 text-sm font-medium">{t("device.options")}</Text>
            <Each of={core.deviceOptions()} key={(o) => o.id}>
              {(o) => <OptionRow core={core} option={o()} />}
            </Each>
          </View>
        </If>
        <View class="gap-1">
          <View class="h-7 flex-row items-center gap-2">
            <Text class="flex-1 text-sm font-medium">{t("device.channels")}</Text>
            <Text class="text-xs tabular-nums text-muted-foreground">{t("device.enabledOf", { on: enabled(), total: core.traces().length })}</Text>
            <Button label={t("common.all")} size="sm" variant="ghost" disabled={locked()} onPress={() => setAll(true)} />
            <Button label={t("common.none")} size="sm" variant="ghost" disabled={locked()} onPress={() => setAll(false)} />
          </View>
          <Each of={core.traces()} key={(ch) => ch.index}>
            {(ch) => (
              <View class="h-7 flex-row items-center gap-2" testID={`channel:${ch().index}`}>
                <Checkbox
                  accessibilityLabel={t("device.captureChannel", { index: ch().index })}
                  checked={ch().enabled}
                  disabled={locked()}
                  onCheckedChange={({ checked }) => act(core.session()?.setTrace(ch().index, { enabled: checked }))}
                />
                {/* The channel's own color is user data (the trace model), not a theme token. */}
                <View class="size-2.5 rounded-full" style={{ backgroundColor: ch().color || undefined }} />
                <Text class="w-6 text-xs tabular-nums text-muted-foreground">{String(ch().index)}</Text>
                <ChannelName core={core} channel={ch()} disabled={locked()} />
              </View>
            )}
          </Each>
        </View>
      </View>
    </ScrollArea>
  );
}
