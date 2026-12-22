// The status bar: what the capture is doing, how much data there is, and
// the device. Numbers that change while capturing are never animated.
import { Text, View } from "nsh";
import { t } from "../i18n";
import type { Core } from "../store/core";
import { MeasurePicker } from "../features/dso/MeasurePicker";
import { MeasureReadout } from "../features/measure/MeasureReadout";
import { phaseLabel } from "../features/trigger/TriggerPanel";
import { captureLabel, formatCount, formatRate } from "./format";
export function StatusBar(props: { core: Core }) {
  const core = props.core;
  const status = () => core.capture();
  const recording = () => status()?.state === "recording";
  const enabled = () => core.traces().filter((t) => t.enabled).length;
  return (
    <View
      testID="status-bar"
      accessibilityLabel={t("status.label")}
      class="h-6 shrink-0 flex-row items-center gap-4 border-t border-border bg-background px-3"
    >
      <View class="flex-row items-center gap-1.5">
        {/* Breathes while recording; still otherwise and under reduced motion. */}
        <View
          class={
            recording()
              ? "size-2 rounded-full bg-success animate-pulse motion-reduce:animate-none"
              : "size-2 rounded-full bg-muted-foreground"
          }
        />
        <Text class="text-xs text-foreground">{captureLabel(status())}</Text>
        {/* PXTOOL's "Waiting for Trigger!" / "Trig'd" / "Auto" while a capture runs. */}
        <If when={phaseLabel(status()?.triggerPhase)}>
          {(label) => (
            <Text class="text-xs text-trigger" testID="status:trigger">
              {label()}
            </Text>
          )}
        </If>
        <If when={recording()}>
          <Text class="text-xs tabular-nums text-muted-foreground">
            {`${Math.round((status()?.progress ?? 0) * 100)}%`}
          </Text>
        </If>
      </View>
      <Text class="text-xs tabular-nums text-muted-foreground">
        {t("status.samples", { count: formatCount(status()?.samples ?? 0) })}
      </Text>
      <If when={(status()?.sampleRate ?? 0) > 0}>
        <Text class="text-xs tabular-nums text-muted-foreground">{formatRate(status()?.sampleRate ?? 0)}</Text>
      </If>
      {/* Cursor delta and pulse measurements, readable with the Measure panel closed. */}
      <MeasureReadout core={core} />
      {/* The oscilloscope's chosen measurements per channel (PXTOOL's status area). */}
      <If when={core.sampleConfig()?.workMode === "dso"}>
        <MeasurePicker core={core} />
      </If>
      <View class="flex-1" />
      <Text class="text-xs text-muted-foreground">{t("status.channels", { count: enabled() })}</Text>
      <Text class="text-xs text-muted-foreground">{core.device()?.name ?? t("status.noDevice")}</Text>
    </View>
  );
}
