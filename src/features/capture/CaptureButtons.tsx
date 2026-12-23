// The capture toolbar's run buttons: Start/Stop and Instant (PXTOOL's
// `_run_stop_button` and `_instant_button`), over the `capture.toggle` and
// `capture.instant` commands, so the menu, the keys and the buttons do the
// same. They show where the capture is:
// - Start is the primary action while idle.
// - While a capture starts it shows a spinner and "Starting…", and it can still stop the capture.
// - While the capture records it is a destructive Stop. While it stops it shows a spinner and is disabled.
// - Instant is the secondary action ("Single" in oscilloscope mode) and is left out in analog mode, as PXTOOL does.
//   Its own capture turns it into the Stop, and Start waits, disabled, until that capture ends.
import { View } from "nsh";
import { t } from "../../i18n";
import type { Core } from "../../store/core";
import type { Command } from "../../shell/commands";
import { shortcutLabel } from "../../shell/commands";
import { Button, type ButtonVariant, type IconName } from "../../ui";

interface Look {
  label: string;
  variant: ButtonVariant;
  icon: IconName;
  busy: boolean;
  /** Disabled whatever the command says. */
  off: boolean;
}

/** What a run button shows for the capture state while its own capture runs. */
function running(state: string | undefined): Look {
  if (state === "starting") return { label: t("capture.button.starting"), variant: "destructive", icon: "square", busy: true, off: false };
  if (state === "stopping") return { label: t("capture.button.stopping"), variant: "destructive", icon: "square", busy: true, off: true };
  return { label: t("capture.button.stop"), variant: "destructive", icon: "square", busy: false, off: false };
}

export function CaptureButtons(props: { core: Core; toggle: Command; instant: Command }) {
  const core = props.core;
  const state = () => core.capture()?.state;
  const instantRun = () => core.running() && core.capture()?.instant === true;
  const start = (): Look & { name: string } => {
    if (instantRun())
      return { label: t("capture.button.start"), name: t("command.capture.toggle.start"), variant: "default", icon: "play", busy: false, off: true };
    if (core.running()) return { ...running(state()), name: props.toggle.label };
    return { label: t("capture.button.start"), name: props.toggle.label, variant: "default", icon: "play", busy: false, off: false };
  };
  const instant = (): Look => {
    if (instantRun()) return running(state());
    const dso = core.sampleConfig()?.workMode === "dso";
    return { label: dso ? t("capture.button.single") : t("capture.button.instant"), variant: "secondary", icon: "step-forward", busy: false, off: false };
  };
  return (
    <View class="flex-row items-center gap-1.5">
      <Button
        label={start().label}
        accessibilityLabel={start().name}
        variant={start().variant}
        icon={start().icon}
        busy={start().busy}
        hint={start().name}
        shortcut={shortcutLabel(props.toggle.shortcut)}
        disabled={start().off || !(props.toggle.enabled?.() ?? true)}
        testID="capture:start"
        onPress={props.toggle.run}
      />
      <If when={core.sampleConfig()?.workMode !== "analog"}>
        <Button
          label={instant().label}
          accessibilityLabel={props.instant.label}
          variant={instant().variant}
          icon={instant().icon}
          busy={instant().busy}
          hint={props.instant.label}
          shortcut={shortcutLabel(props.instant.shortcut)}
          disabled={instant().off || !(props.instant.enabled?.() ?? true)}
          testID="capture:instant"
          onPress={props.instant.run}
        />
      </If>
    </View>
  );
}
