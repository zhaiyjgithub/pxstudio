// The sampling controls of the capture toolbar: the eye that shows or hides
// the trace headers' trigger settings (PXTOOL's leftmost button), then the
// device, work mode, sample rate, sample depth and how captures repeat, each
// with its caption on its left (PXTOOL's DEVICE, SAMPLE RATE, BUFFER, MODE).
// They are disabled while a capture runs (the core rejects changes then). In
// oscilloscope mode the time per division replaces the sample rate, which
// then follows it and is only shown; the time per division also changes
// while the scope runs. How captures repeat is a logic mode choice on a
// device (PXTOOL hides it otherwise); on the demo the core also sets the
// pattern from it (Single `protocol`, Repeat and Loop `random`), as PXTOOL.
import { signal, Text, View, type JSX } from "nsh";
import type { CollectMode, WorkMode } from "pxstudio-core";
import { IconToggle, Select, type SelectItem } from "../../ui";
import { headerOptions } from "../../waveform/headers";
import { guardOf } from "./guard";
import { t } from "../../i18n";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
import { formatRate } from "../../shell/format";
import { RepeatInterval } from "./RepeatInterval";
import { collectItems, depthItems, modeItems, rateItems, timebaseItems } from "./options";
/** A toolbar caption and the control it names, PXTOOL's `device_bar_label` look (Chinese is not transformed). */
function Captioned(props: { caption: string; id: string; children: JSX.Element }) {
  return (
    <View class="flex-row items-center gap-1.5">
      <Text class="shrink-0 text-xs uppercase text-muted-foreground" testID={`capture:caption:${props.id}`}>
        {props.caption}
      </Text>
      {props.children}
    </View>
  );
}
export function CaptureControls(props: { core: Core }) {
  const core = props.core;
  const locked = () => core.running() || core.session() === undefined;
  const dso = () => core.sampleConfig()?.workMode === "dso";
  const collectShown = () => core.sampleConfig()?.workMode === "logic" && !core.device()?.isFile;
  // The devices to switch to, and the open one when it is not among them (a file).
  const deviceItems = (): SelectItem[] => {
    const items = core.devices().map((d) => ({ value: d.id, title: d.name }));
    const current = core.device();
    return current && !items.some((i) => i.value === current.id) ? [...items, { value: current.id, title: current.name }] : items;
  };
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
    <View class="flex-row items-center gap-2">
      <IconToggle
        icon={headerOptions.triggersVisible() ? "eye" : "eye-off"}
        label={t("capture.triggersVisible")}
        pressed={headerOptions.triggersVisible()}
        testID="capture:triggers-visible"
        onPressedChange={(on) => headerOptions.setTriggersVisible(on)}
      />
      <Captioned caption={t("capture.caption.device")} id="device">
        <Select
          accessibilityLabel={t("capture.device")}
          testID="capture:device"
          class="w-fit min-w-28 max-w-56"
          items={deviceItems()}
          value={core.device()?.id ?? null}
          disabled={locked()}
          // Asks to save captured data first, as the title bar's device menu does.
          onValueChange={({ value }) => value && guardOf(core).requestDeviceSwitch(value)}
        />
      </Captioned>
      <If when={modes().length > 1}>
        <Captioned caption={t("capture.caption.workMode")} id="workMode">
          <Select
            accessibilityLabel={t("capture.workMode")}
            testID="capture:mode"
            class="w-32"
            items={modes()}
            value={core.sampleConfig()?.workMode}
            disabled={locked()}
            onValueChange={({ value }) => value && act(core.session()?.setWorkMode(value as WorkMode))}
          />
        </Captioned>
      </If>
      <If
        when={dso()}
        else={
          <Captioned caption={t("capture.caption.sampleRate")} id="sampleRate">
            <Select
              accessibilityLabel={t("capture.sampleRate")}
              testID="capture:rate"
              class="w-fit min-w-24"
              items={rateItems(core.sampleConfig())}
              value={core.sampleConfig() ? String(core.sampleConfig()?.sampleRate) : null}
              disabled={locked()}
              onValueChange={({ value }) => value && act(core.session()?.setSampleRate(Number(value)))}
            />
          </Captioned>
        }
      >
        <Captioned caption={t("capture.caption.timebase")} id="timebase">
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
        </Captioned>
      </If>
      <Captioned caption={t("capture.caption.buffer")} id="buffer">
        <Select
          accessibilityLabel={t("capture.sampleDepth")}
          testID="capture:depth"
          class="w-24"
          items={depthItems(core.sampleConfig())}
          value={core.sampleConfig() ? String(core.sampleConfig()?.sampleLimit) : null}
          disabled={locked()}
          onValueChange={({ value }) => value && act(core.session()?.setSampleLimit(Number(value)))}
        />
      </Captioned>
      <If when={collectShown()}>
        <Captioned caption={t("capture.caption.mode")} id="mode">
          <Select
            accessibilityLabel={t("capture.mode")}
            testID="capture:collect"
            class="w-24"
            items={collectItems()}
            value={core.sampleConfig()?.collectMode}
            disabled={locked()}
            onValueChange={({ value }) => value && chooseCollect(value as CollectMode)}
          />
        </Captioned>
      </If>
      <If when={collectShown() && (repeating() || asking())}>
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
