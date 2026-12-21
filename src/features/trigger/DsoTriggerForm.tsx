// The oscilloscope's trigger: position, source, channel, slope, hold off and
// noise sensitivity. Each change goes to the core at once
// (`Session.setDsoTrigger`), also while the scope runs.
import { signal, Text, View } from "nsh";
import type { DsoTrigger, DsoTriggerSlope, DsoTriggerSource } from "pxstudio-core";
import { t } from "../../i18n";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
import { Button, Field, FieldLabel, NumberInput, Select, Slider } from "../../ui";
import { PositionField } from "./LogicTriggerForm";

const sources = (): { value: DsoTriggerSource; title: string }[] => [
  { value: "auto", title: t("trigger.sourceAuto") },
  { value: "ch0", title: t("trigger.channel0") },
  { value: "ch1", title: t("trigger.channel1") },
  { value: "ch0AndCh1", title: t("trigger.channel01And") },
  { value: "ch0OrCh1", title: t("trigger.channel01Or") },
];
const slopes = (): { value: DsoTriggerSlope; title: string }[] => [
  { value: "rising", title: t("trigger.risingEdge") },
  { value: "falling", title: t("trigger.fallingEdge") },
];
/** Hold-off units, in nanoseconds. */
const units = [
  { value: "s", title: "s", ns: 1e9 },
  { value: "ms", title: "ms", ns: 1e6 },
  { value: "us", title: "µs", ns: 1e3 },
];

/** The largest unit the value fills at least once (µs for 0). */
export function holdoffUnit(ns: number): (typeof units)[number] {
  return units.find((u) => ns >= u.ns) ?? units[units.length - 1];
}

export function DsoTriggerForm(props: { core: Core; trigger: DsoTrigger; locked: boolean }) {
  const core = props.core;
  const apply = (patch: Partial<DsoTrigger>) => act(core.session()?.setDsoTrigger({ ...props.trigger, ...patch }));
  const channels = () =>
    core
      .traces()
      .filter((t) => t.kind === "dso")
      .map((t) => ({ value: String(t.index), title: t.name }));
  // The unit the user chose; else the one the value reads best in.
  const chosenUnit = signal<string | null>(null);
  const unit = () => units.find((u) => u.value === chosenUnit()) ?? holdoffUnit(props.trigger.holdoffNs);
  const margin = signal<number | null>(null);
  // One offset count of the trigger channel, in mV at the probe input.
  const levelStep = () => {
    const c = core.channelConfigs().find((x) => x.index === props.trigger.channel);
    return c ? Math.max(Number(((c.vdivMv * c.factor * 10) / 254).toPrecision(2)), 0.01) : 1;
  };
  const canAuto = () => core.running() && !core.capture()?.instant && core.channelConfigs().some((c) => c.index === props.trigger.channel && c.enabled);
  return (
    <View class="gap-4">
      <PositionField
        value={props.trigger.position}
        min={1}
        max={99}
        disabled={props.locked}
        testID="trigger:dso-position"
        onValue={(position) => apply({ position })}
      />
      <Field disabled={props.locked}>
        <FieldLabel label={t("trigger.source")} />
        <Select
          accessibilityLabel={t("trigger.sourceLabel")}
          testID="trigger:source"
          class="w-full"
          items={sources()}
          value={props.trigger.source}
          disabled={props.locked}
          onValueChange={({ value }) => value && apply({ source: value as DsoTriggerSource })}
        />
      </Field>
      <Field disabled={props.locked}>
        <FieldLabel label={t("trigger.channel")} />
        <Select
          accessibilityLabel={t("trigger.channelLabel")}
          testID="trigger:dso-channel"
          class="w-full"
          placeholder={t("trigger.noScopeChannel")}
          items={channels()}
          value={String(props.trigger.channel)}
          disabled={props.locked || channels().length === 0}
          onValueChange={({ value }) => value && apply({ channel: Number(value) })}
        />
      </Field>
      <Field disabled={props.locked}>
        <FieldLabel label={t("trigger.level")} />
        <View class="flex-row items-center gap-2">
          <NumberInput
            accessibilityLabel={t("trigger.levelLabel")}
            testID="trigger:level"
            class="flex-1"
            min={props.trigger.levelMin}
            max={props.trigger.levelMax}
            step={levelStep()}
            unit="mV"
            value={Number(props.trigger.level.toPrecision(6))}
            disabled={props.locked || channels().length === 0}
            onChange={({ value }) => {
              if (value === null) return;
              const next = Math.min(props.trigger.levelMax, Math.max(props.trigger.levelMin, value));
              if (Math.abs(next - props.trigger.level) > 1e-9) apply({ level: next });
            }}
          />
          <Button
            label={t("trigger.autoSet")}
            testID="trigger:auto-set"
            variant="outline"
            disabled={!canAuto()}
            onPress={() => act(core.session()?.dsoAutoSet(props.trigger.channel))}
          />
        </View>
      </Field>
      <Field disabled={props.locked}>
        <FieldLabel label={t("trigger.slope")} />
        <Select
          accessibilityLabel={t("trigger.slopeLabel")}
          testID="trigger:slope"
          class="w-full"
          items={slopes()}
          value={props.trigger.slope}
          disabled={props.locked}
          onValueChange={({ value }) => value && apply({ slope: value as DsoTriggerSlope })}
        />
      </Field>
      <Field disabled={props.locked}>
        <FieldLabel label={t("trigger.holdOff")} />
        <View class="flex-row items-center gap-2">
          <NumberInput
            accessibilityLabel={t("trigger.holdOffTime")}
            testID="trigger:holdoff"
            class="flex-1"
            min={0}
            max={10e9 / unit().ns}
            step={1}
            value={Number((props.trigger.holdoffNs / unit().ns).toPrecision(6))}
            disabled={props.locked}
            onChange={({ value }) => {
              if (value === null || value < 0) return;
              const ns = Math.round(value * unit().ns);
              if (ns !== props.trigger.holdoffNs && ns <= 10e9) apply({ holdoffNs: ns });
            }}
          />
          <Select
            accessibilityLabel={t("trigger.holdOffUnit")}
            testID="trigger:holdoff-unit"
            class="w-20"
            items={units.map((u) => ({ value: u.value, title: u.title }))}
            value={unit().value}
            disabled={props.locked}
            onValueChange={({ value }) => chosenUnit.set(value)}
          />
        </View>
      </Field>
      <Field disabled={props.locked}>
        <View class="flex-row items-center">
          <FieldLabel label={t("trigger.noise")} class="flex-1" />
          <Text class="text-xs tabular-nums text-muted-foreground" testID="trigger:margin:value">
            {String(margin() ?? props.trigger.margin)}
          </Text>
        </View>
        <Slider
          accessibilityLabel={t("trigger.noise")}
          testID="trigger:margin"
          min={0}
          max={15}
          value={[margin() ?? props.trigger.margin]}
          disabled={props.locked}
          onValueChange={({ value }) => margin.set(value[0] ?? null)}
          onValueCommit={({ value }) => {
            margin.set(null);
            const v = value[0];
            if (v !== undefined && v !== props.trigger.margin) apply({ margin: v });
          }}
        />
      </Field>
    </View>
  );
}
