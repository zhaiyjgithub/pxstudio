// The FFT's controls. Each change goes to the core at once (`Session.setFft`).
import { Text, View } from "nsh";
import type { FftPatch, FftWindow, FftYMode } from "pxstudio-core";
import { t } from "../../i18n";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
import { Button, Card, CardContent, CardHeader, CardTitle, Field, FieldLabel, Select, Switch } from "../../ui";
import { channelName, formatCount, formatDbv, windowTitles, yModeTitles } from "./format";

const windows = Object.keys(windowTitles) as FftWindow[];
const yModes = Object.keys(yModeTitles) as FftYMode[];

export function FftCard(props: { core: Core }) {
  const core = props.core;
  const f = () => core.functions()!.fft;
  const apply = (patch: FftPatch) => act(core.session()?.setFft(patch));
  const off = () => !f().available || !f().enabled;
  const numeric = (current: () => number, key: "source" | "length" | "interval" | "dbvRange") => ({ value }: { value: string | null }) =>
    value && Number(value) !== current() && apply({ [key]: Number(value) });
  return (
    <Card testID="function:fft:card">
      <CardHeader>
        <CardTitle title={t("fn.fft")} />
      </CardHeader>
      <CardContent class="gap-3">
        <View class="h-7 flex-row items-center gap-2">
          <Text class="min-w-0 flex-1 text-sm">{t("fn.enable")}</Text>
          <Switch
            size="sm"
            accessibilityLabel={t("fn.enableFft")}
            testID="function:fft:enable"
            checked={f().enabled}
            disabled={!f().available}
            onCheckedChange={({ checked }) => apply({ enabled: checked })}
          />
        </View>
        <If when={!f().available}>
          <Text class="text-xs text-muted-foreground" testID="function:fft:unavailable">
            {t("fn.fftUnavailable")}
          </Text>
        </If>
        <Field disabled={off()}>
          <FieldLabel label={t("fn.source")} />
          <Select
            accessibilityLabel={t("fn.fftSource")}
            testID="function:fft:source"
            class="w-full"
            items={f().sources.map((i) => ({ value: String(i), title: channelName(core.traces(), i) }))}
            value={String(f().source)}
            disabled={off()}
            onValueChange={numeric(() => f().source, "source")}
          />
        </Field>
        <Field disabled={off()}>
          <FieldLabel label={t("fn.length")} />
          <Select
            accessibilityLabel={t("fn.fftLength")}
            testID="function:fft:length"
            class="w-full"
            items={f().lengths.map((n) => ({ value: String(n), title: formatCount(n) }))}
            value={String(f().length)}
            disabled={off()}
            onValueChange={numeric(() => f().length, "length")}
          />
        </Field>
        <Field disabled={off()}>
          <FieldLabel label={t("fn.interval")} />
          <Select
            accessibilityLabel={t("fn.fftInterval")}
            testID="function:fft:interval"
            class="w-full"
            items={f().intervals.map((n) => ({ value: String(n), title: formatCount(n) }))}
            value={String(f().interval)}
            disabled={off()}
            onValueChange={numeric(() => f().interval, "interval")}
          />
        </Field>
        <Field disabled={off()}>
          <FieldLabel label={t("fn.window")} />
          <Select
            accessibilityLabel={t("fn.fftWindow")}
            testID="function:fft:window"
            class="w-full"
            items={windows.map((w) => ({ value: w, title: windowTitles[w] }))}
            value={f().window}
            disabled={off()}
            onValueChange={({ value }) => value && value !== f().window && apply({ window: value as FftWindow })}
          />
        </Field>
        <View class="h-7 flex-row items-center gap-2">
          <Text class="min-w-0 flex-1 text-sm">{t("fn.dcIgnored")}</Text>
          <Switch
            size="sm"
            accessibilityLabel={t("fn.fftDc")}
            testID="function:fft:dc"
            checked={f().dcIgnored}
            disabled={off()}
            onCheckedChange={({ checked }) => apply({ dcIgnored: checked })}
          />
        </View>
        <Field disabled={off()}>
          <FieldLabel label={t("fn.yAxis")} />
          <Select
            accessibilityLabel={t("fn.fftYAxis")}
            testID="function:fft:ymode"
            class="w-full"
            items={yModes.map((m) => ({ value: m, title: yModeTitles[m] }))}
            value={f().yMode}
            disabled={off()}
            onValueChange={({ value }) => value && value !== f().yMode && apply({ yMode: value as FftYMode })}
          />
        </Field>
        <Field disabled={off() || f().yMode !== "dbv"}>
          <FieldLabel label={t("fn.dbvRange")} />
          <Select
            accessibilityLabel={t("fn.fftDbvRange")}
            testID="function:fft:dbvrange"
            class="w-full"
            items={f().dbvRanges.map((n) => ({ value: String(n), title: formatDbv(n) }))}
            value={String(f().dbvRange)}
            disabled={off() || f().yMode !== "dbv"}
            onValueChange={numeric(() => f().dbvRange, "dbvRange")}
          />
        </Field>
        <Button
          variant="outline"
          size="sm"
          label={t("fn.resetZoom")}
          accessibilityLabel={t("fn.fftReset")}
          testID="function:fft:reset"
          disabled={off() || (f().scale >= 1 && f().offset <= 0)}
          onPress={() => act(core.session()?.fftZoomFit())}
        />
      </CardContent>
    </Card>
  );
}
