// The sampling controls of the capture toolbar: work mode, sample rate,
// sample depth and how captures repeat. They are disabled while a capture
// runs (the core rejects changes then).
import { View } from "nsh";
import type { CollectMode, WorkMode } from "pxstudio-core";
import { Select } from "../../ui";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
import { collectItems, depthItems, modeItems, rateItems } from "./options";
export function CaptureControls(props: { core: Core }) {
  const core = props.core;
  const locked = () => core.running() || core.session() === undefined;
  const modes = () => modeItems(core.sampleConfig());
  return (
    <View class="flex-row items-center gap-1">
      <If when={modes().length > 1}>
        <Select
          accessibilityLabel="Work mode"
          testID="capture:mode"
          class="w-36"
          items={modes()}
          value={core.sampleConfig()?.workMode}
          disabled={locked()}
          onValueChange={({ value }) => value && act(core.session()?.setWorkMode(value as WorkMode))}
        />
      </If>
      <Select
        accessibilityLabel="Sample rate"
        testID="capture:rate"
        class="w-24"
        items={rateItems(core.sampleConfig())}
        value={core.sampleConfig() ? String(core.sampleConfig()?.sampleRate) : null}
        disabled={locked()}
        onValueChange={({ value }) => value && act(core.session()?.setSampleRate(Number(value)))}
      />
      <Select
        accessibilityLabel="Sample depth"
        testID="capture:depth"
        class="w-24"
        items={depthItems(core.sampleConfig()?.sampleLimit ?? 0)}
        value={core.sampleConfig() ? String(core.sampleConfig()?.sampleLimit) : null}
        disabled={locked()}
        onValueChange={({ value }) => value && act(core.session()?.setSampleLimit(Number(value)))}
      />
      <Select
        accessibilityLabel="Capture mode"
        testID="capture:collect"
        class="w-24"
        items={collectItems}
        value={core.sampleConfig()?.collectMode}
        disabled={locked()}
        onValueChange={({ value }) => value && act(core.session()?.setCollectMode(value as CollectMode))}
      />
    </View>
  );
}
