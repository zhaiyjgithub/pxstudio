// The Lissajous (XY) plot's controls. Each change goes to the core at once
// (`Session.setXy`); the percent applies when the slider is released.
import { signal, Text, View } from "nsh";
import type { XyPatch } from "pxstudio-core";
import { t } from "../../i18n";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
import { Card, CardContent, CardHeader, CardTitle, Field, FieldLabel, Select, Slider, Switch } from "../../ui";
import { channelName } from "./format";

export function XyCard(props: { core: Core }) {
  const core = props.core;
  const x = () => core.functions()!.xy;
  const apply = (patch: XyPatch) => act(core.session()?.setXy(patch));
  const off = () => !x().available || !x().enabled;
  const draft = signal<number | null>(null);
  const percent = () => draft() ?? x().percent;
  const items = () => x().sources.map((i) => ({ value: String(i), title: channelName(core.traces(), i) }));
  return (
    <Card testID="function:xy:card">
      <CardHeader>
        <CardTitle title={t("fn.lissajous")} />
      </CardHeader>
      <CardContent class="gap-3">
        <View class="h-7 flex-row items-center gap-2">
          <Text class="min-w-0 flex-1 text-sm">{t("fn.enable")}</Text>
          <Switch
            size="sm"
            accessibilityLabel={t("fn.enableXy")}
            testID="function:xy:enable"
            checked={x().enabled}
            disabled={!x().available}
            onCheckedChange={({ checked }) => apply({ enabled: checked })}
          />
        </View>
        <If when={!x().available}>
          <Text class="text-xs text-muted-foreground" testID="function:xy:unavailable">
            {t("fn.xyUnavailable")}
          </Text>
        </If>
        <Field disabled={off()}>
          <FieldLabel label={t("fn.xChannel")} />
          <Select
            accessibilityLabel={t("fn.xyX")}
            testID="function:xy:x"
            class="w-full"
            items={items()}
            value={String(x().x)}
            disabled={off()}
            onValueChange={({ value }) => value && Number(value) !== x().x && apply({ x: Number(value) })}
          />
        </Field>
        <Field disabled={off()}>
          <FieldLabel label={t("fn.yChannel")} />
          <Select
            accessibilityLabel={t("fn.xyY")}
            testID="function:xy:y"
            class="w-full"
            items={items()}
            value={String(x().y)}
            disabled={off()}
            onValueChange={({ value }) => value && Number(value) !== x().y && apply({ y: Number(value) })}
          />
        </Field>
        <Field disabled={off()}>
          <FieldLabel label={t("fn.percent", { percent: percent() })} />
          <Slider
            accessibilityLabel={t("fn.xyPercent")}
            testID="function:xy:percent"
            min={x().percentMin}
            max={100}
            step={1}
            value={[percent()]}
            disabled={off()}
            onValueChange={({ value }) => draft.set(value[0])}
            onValueCommit={({ value }) => {
              draft.set(null);
              if (value[0] !== x().percent) apply({ percent: value[0] });
            }}
          />
        </Field>
      </CardContent>
    </Card>
  );
}
