// The sampling controls of the capture toolbar: work mode, sample rate,
// sample depth and how captures repeat. They are disabled while a capture
// runs (the core rejects changes then). In oscilloscope mode the time per
// division replaces the sample rate, which then follows it and is only shown;
// the time per division also changes while the scope runs.
import { signal, Text, View } from "nsh";
import type { CollectMode, WorkMode } from "pxstudio-core";
import { Select } from "../../ui";
import { t } from "../../i18n";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
import { formatRate } from "../../shell/format";
import { RepeatInterval } from "./RepeatInterval";
import { collectItems, depthItems, modeItems, rateItems, timebaseItems } from "./options";
export function CaptureControls(props: { core: Core }) {
  const core = props.core;
  const locked = () => core.running() || core.session() === undefined;
  const dso = () => core.sampleConfig()?.workMode === "dso";
  const modes = () => modeItems(core.sampleConfig());
  // Choosing Repeat on a device with a free interval asks for it first
  // (PXTOOL's Interval dialog); the mode is set on OK.
  const asking = signal(false);
  const editing = signal(false);
  const repeating = () => {
    const c = core.sampleConfig();
    return c?.collectMode === "repeat" && !c.repeatFixed;
  };
  const chooseCollect = (mode: CollectMode) => {
    const c = core.sampleConfig();
    if (mode === "repeat" && c && !c.repeatFixed && c.collectMode !== "repeat") asking.set(true);
    else act(core.session()?.setCollectMode(mode));
  };
  const applyInterval = (seconds: number) => {
    const wasAsking = asking();
    asking.set(false);
    editing.set(false);
    const session = core.session();
    if (!session) return;
    act(
      session
        .setRepeatInterval(seconds)
        .then(() => (wasAsking ? session.setCollectMode("repeat") : undefined)),
    );
  };
  return (
    <View class="flex-row items-center gap-1">
      <If when={modes().length > 1}>
        <Select
          accessibilityLabel={t("capture.workMode")}
          testID="capture:mode"
          class="w-36"
          items={modes()}
          value={core.sampleConfig()?.workMode}
          disabled={locked()}
          onValueChange={({ value }) => value && act(core.session()?.setWorkMode(value as WorkMode))}
        />
      </If>
      <If
        when={dso()}
        else={
        <Select
          accessibilityLabel={t("capture.sampleRate")}
          testID="capture:rate"
          class="w-24"
          items={rateItems(core.sampleConfig())}
          value={core.sampleConfig() ? String(core.sampleConfig()?.sampleRate) : null}
          disabled={locked()}
          onValueChange={({ value }) => value && act(core.session()?.setSampleRate(Number(value)))}
        />
        }
      >
        <Select
          accessibilityLabel={t("capture.timePerDivision")}
          testID="capture:timebase"
          class="w-28"
          items={timebaseItems(core.sampleConfig())}
          value={core.sampleConfig() ? String(core.sampleConfig()?.timebaseNs) : null}
          disabled={core.session() === undefined || (core.running() && core.capture()?.instant === true)}
          onValueChange={({ value }) => value && act(core.session()?.setTimebase(Number(value)))}
        />
        <Text class="w-20 text-xs tabular-nums text-muted-foreground" testID="capture:rate-text">
          {formatRate(core.sampleConfig()?.sampleRate ?? 0)}
        </Text>
      </If>
      <Select
        accessibilityLabel={t("capture.sampleDepth")}
        testID="capture:depth"
        class="w-24"
        items={depthItems(core.sampleConfig())}
        value={core.sampleConfig() ? String(core.sampleConfig()?.sampleLimit) : null}
        disabled={locked()}
        onValueChange={({ value }) => value && act(core.session()?.setSampleLimit(Number(value)))}
      />
      <Select
        accessibilityLabel={t("capture.mode")}
        testID="capture:collect"
        class="w-24"
        items={collectItems()}
        value={core.sampleConfig()?.collectMode}
        disabled={locked()}
        onValueChange={({ value }) => value && chooseCollect(value as CollectMode)}
      />
      <If when={repeating() || asking()}>
        <RepeatInterval
          open={asking() || editing()}
          value={core.sampleConfig()?.repeatInterval ?? 1}
          onOpenChange={(open) => {
            if (open && locked()) return;
            if (!open) asking.set(false);
            editing.set(open);
          }}
          onApply={applyInterval}
        />
      </If>
    </View>
  );
}
