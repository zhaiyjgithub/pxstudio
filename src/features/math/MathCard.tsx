// The math channel's controls: operation, two sources and volts per division.
// Each change goes to the core at once (`Session.setMath`).
import { Text, View } from "nsh";
import type { MathOp, MathPatch } from "pxstudio-core";
import { t } from "../../i18n";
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
        <CardTitle title={t("fn.math")} />
      </CardHeader>
      <CardContent class="gap-3">
        <View class="h-7 flex-row items-center gap-2">
          <Text class="min-w-0 flex-1 text-sm">{t("fn.enable")}</Text>
          <Switch
            size="sm"
            accessibilityLabel={t("fn.enableMath")}
            testID="function:math:enable"
            checked={m().enabled}
            disabled={!m().available}
            onCheckedChange={({ checked }) => apply({ enabled: checked })}
          />
        </View>
        <If when={!m().available}>
          <Text class="text-xs text-muted-foreground" testID="function:math:unavailable">
            {t("fn.mathUnavailable")}
          </Text>
        </If>
        <Field disabled={off()}>
          <FieldLabel label={t("fn.operation")} />
          <Select
            accessibilityLabel={t("fn.mathOp")}
            testID="function:math:op"
            class="w-full"
            items={ops.map((o) => ({ value: o, title: opTitles[o] }))}
            value={m().op}
            disabled={off()}
            onValueChange={({ value }) => value && value !== m().op && apply({ op: value as MathOp })}
          />
        </Field>
        <Field disabled={off()}>
          <FieldLabel label={t("fn.source1")} />
          <Select
            accessibilityLabel={t("fn.mathSource1")}
            testID="function:math:source1"
            class="w-full"
            items={sources()}
            value={String(m().source1)}
            disabled={off()}
            onValueChange={({ value }) => value && Number(value) !== m().source1 && apply({ sources: [Number(value), m().source2] })}
          />
        </Field>
        <Field disabled={off()}>
          <FieldLabel label={t("fn.source2")} />
          <Select
            accessibilityLabel={t("fn.mathSource2")}
            testID="function:math:source2"
            class="w-full"
            items={sources()}
            value={String(m().source2)}
            disabled={off()}
            onValueChange={({ value }) => value && Number(value) !== m().source2 && apply({ sources: [m().source1, Number(value)] })}
          />
        </Field>
        <Field disabled={off()}>
          <FieldLabel label={t("scope.vdiv")} />
          <Select
            accessibilityLabel={t("fn.mathVdiv")}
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
