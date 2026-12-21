// One oscilloscope or analog channel's vertical settings: volts per
// division, zero line, coupling and probe attenuation. Each change goes to the
// core at once (`Session.setChannelConfig`), also while the scope runs.
import { Text, View } from "nsh";
import type { ChannelConfig, ChannelConfigPatch, Coupling } from "pxstudio-core";
import { t } from "../../i18n";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
import { Card, CardContent, CardHeader, CardTitle, Field, FieldLabel, NumberInput, Select } from "../../ui";
import { couplingTitles, factorTitle, formatVdiv } from "./format";

export function ChannelCard(props: { core: Core; config: ChannelConfig }) {
  const core = props.core;
  const c = () => props.config;
  const name = () => core.traces().find((t) => t.index === c().index)?.name ?? t("scope.channel", { index: c().index });
  const instant = () => core.running() && core.capture()?.instant === true;
  const off = () => !c().enabled || instant();
  const apply = (patch: ChannelConfigPatch) => act(core.session()?.setChannelConfig(c().index, patch));
  const id = (what: string) => `scope:${what}:${c().index}`;
  return (
    <Card testID={id("card")}>
      <CardHeader>
        <CardTitle title={name()} />
      </CardHeader>
      <CardContent class="gap-3">
        <If when={!c().enabled}>
          <Text class="text-xs text-muted-foreground" testID={id("off")}>
            {t("scope.channelOff")}
          </Text>
        </If>
        <Field disabled={off()}>
          <FieldLabel label={t("scope.vdiv")} />
          <Select
            accessibilityLabel={t("scope.vdivOf", { index: c().index })}
            testID={id("vdiv")}
            class="w-full"
            items={c().vdivsMv.map((mv) => ({ value: String(mv), title: formatVdiv(mv) }))}
            value={String(c().vdivMv)}
            disabled={off()}
            onValueChange={({ value }) => value && Number(value) !== c().vdivMv && apply({ vdivMv: Number(value) })}
          />
        </Field>
        <Field disabled={off()}>
          <FieldLabel label={t("scope.offset")} />
          <NumberInput
            accessibilityLabel={t("scope.offsetOf", { index: c().index })}
            testID={id("offset")}
            class="w-full"
            min={c().offsetMin}
            max={c().offsetMax}
            step={1}
            value={c().offset}
            disabled={off()}
            onChange={({ value }) => {
              if (value === null) return;
              const next = Math.min(c().offsetMax, Math.max(c().offsetMin, Math.round(value)));
              if (next !== c().offset) apply({ offset: next });
            }}
          />
        </Field>
        <Field disabled={off()}>
          <FieldLabel label={t("scope.coupling")} />
          <Select
            accessibilityLabel={t("scope.couplingOf", { index: c().index })}
            testID={id("coupling")}
            class="w-full"
            items={c().couplings.map((k) => ({ value: k, title: couplingTitles[k] }))}
            value={c().coupling}
            disabled={off() || c().couplings.length < 2}
            onValueChange={({ value }) => value && value !== c().coupling && apply({ coupling: value as Coupling })}
          />
        </Field>
        <If when={c().kind === "dso"}>
          <Field disabled={off()}>
            <FieldLabel label={t("scope.probe")} />
            <Select
              accessibilityLabel={t("scope.factorOf", { index: c().index })}
              testID={id("factor")}
              class="w-full"
              items={c().factors.map((f) => ({ value: String(f), title: factorTitle(f) }))}
              value={String(c().factor)}
              disabled={off()}
              onValueChange={({ value }) => value && Number(value) !== c().factor && apply({ factor: Number(value) })}
            />
          </Field>
        </If>
      </CardContent>
    </Card>
  );
}

export function ChannelCards(props: { core: Core }) {
  return (
    <View class="gap-3">
      <Each of={props.core.channelConfigs()} key={(c) => c.index}>
        {(c) => <ChannelCard core={props.core} config={c()} />}
      </Each>
    </View>
  );
}
