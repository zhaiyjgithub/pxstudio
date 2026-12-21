// The math channel's controls: operation, two sources and volts per division.
// Each change goes to the core at once (`Session.setMath`).
import { Text, View } from "nsh";
import type { MathOp, MathPatch } from "pxstudio-core";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
import { Card, CardContent, CardHeader, CardTitle, Field, FieldLabel, Select, Switch } from "../../ui";
import { channelName, formatMathVdiv, opTitles } from "./format";

const ops = Object.keys(opTitles) as MathOp[];

export function MathCard(props: { core: Core }) {
  const core = props.core;
  const m = () => core.functions()!.math;
  const apply = (patch: MathPatch) => act(core.session()?.setMath(patch));
  const off = () => !m().available || !m().enabled;
  const sources = () => m().sources.map((i) => ({ value: String(i), title: channelName(core.traces(), i) }));
  return (
    <Card testID="function:math:card">
      <CardHeader>
        <CardTitle title="Math" />
      </CardHeader>
      <CardContent class="gap-3">
        <View class="h-7 flex-row items-center gap-2">
          <Text class="min-w-0 flex-1 text-sm">Enable</Text>
          <Switch
            size="sm"
            accessibilityLabel="Enable math"
            testID="function:math:enable"
            checked={m().enabled}
            disabled={!m().available}
            onCheckedChange={({ checked }) => apply({ enabled: checked })}
          />
        </View>
        <If when={!m().available}>
          <Text class="text-xs text-muted-foreground" testID="function:math:unavailable">
            Math needs two enabled oscilloscope channels.
          </Text>
        </If>
        <Field disabled={off()}>
          <FieldLabel label="Operation" />
          <Select
            accessibilityLabel="Math operation"
            testID="function:math:op"
            class="w-full"
            items={ops.map((o) => ({ value: o, title: opTitles[o] }))}
            value={m().op}
            disabled={off()}
            onValueChange={({ value }) => value && value !== m().op && apply({ op: value as MathOp })}
          />
        </Field>
        <Field disabled={off()}>
          <FieldLabel label="Source 1" />
          <Select
            accessibilityLabel="Math source 1"
            testID="function:math:source1"
            class="w-full"
            items={sources()}
            value={String(m().source1)}
            disabled={off()}
            onValueChange={({ value }) => value && Number(value) !== m().source1 && apply({ sources: [Number(value), m().source2] })}
          />
        </Field>
        <Field disabled={off()}>
          <FieldLabel label="Source 2" />
          <Select
            accessibilityLabel="Math source 2"
            testID="function:math:source2"
            class="w-full"
            items={sources()}
            value={String(m().source2)}
            disabled={off()}
            onValueChange={({ value }) => value && Number(value) !== m().source2 && apply({ sources: [m().source1, Number(value)] })}
          />
        </Field>
        <Field disabled={off()}>
          <FieldLabel label="Volts per division" />
          <Select
            accessibilityLabel="Math V/div"
            testID="function:math:vdiv"
            class="w-full"
            items={m().vdivs.map((v) => ({ value: String(v), title: formatMathVdiv(v, m().unit) }))}
            value={String(m().vdiv)}
            disabled={off()}
            onValueChange={({ value }) => value && Number(value) !== m().vdiv && apply({ vdiv: Number(value) })}
          />
        </Field>
      </CardContent>
    </Card>
  );
}
