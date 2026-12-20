// The Trigger sidebar panel: the logic analyzer's trigger in logic mode, the
// oscilloscope's in DSO mode, and where the trigger of a running capture is.
// The trigger lives in Rust (`Session.trigger()`); the panel only calls
// `setLogicTrigger` / `setDsoTrigger`.
import { Text, View } from "nsh";
import type { TriggerPhase } from "pxstudio-core";
import type { Core } from "../../store/core";
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle, ScrollArea } from "../../ui";
import { DsoTriggerForm } from "./DsoTriggerForm";
import { LogicTriggerForm } from "./LogicTriggerForm";

/** What the trigger of a running capture is doing, in a few words; `null` while there is nothing to say. */
export function phaseLabel(phase: TriggerPhase | undefined): string | null {
  switch (phase) {
    case "waiting":
      return "Waiting for trigger";
    case "triggered":
      return "Triggered";
    case "auto":
      return "Auto";
    default:
      return null;
  }
}

export function TriggerPanel(props: { core: Core }) {
  const core = props.core;
  const state = () => core.trigger();
  const caps = () => state()?.capabilities;
  const phase = () => phaseLabel(core.capture()?.triggerPhase);
  // Why the controls are locked, when they are.
  const logicLock = () => {
    if (!caps()?.editable) return "The trigger saved with this file, read-only.";
    if (core.running()) return "The trigger is locked while capturing.";
    return null;
  };
  const dsoLock = () => {
    if (!caps()?.editable) return "The trigger saved with this file, read-only.";
    if (core.running() && core.capture()?.instant) return "The trigger is locked during a single capture.";
    return null;
  };
  const lock = () => (caps()?.dso ? dsoLock() : logicLock());
  return (
    <If
      when={caps()?.present && (caps()?.logic || caps()?.dso) ? state() : undefined}
      else={
        <Empty>
          <EmptyHeader>
            <EmptyTitle title="No trigger" />
            <EmptyDescription
              description={
                caps()?.present
                  ? "The trigger works in logic analyzer and oscilloscope modes."
                  : "Open a device to set its trigger."
              }
            />
          </EmptyHeader>
        </Empty>
      }
    >
      {(s) => (
        <ScrollArea class="flex-1">
          <View class="gap-4 p-3" testID="trigger:panel">
            <If when={phase()}>
              {(label) => (
                <View class="flex-row items-center gap-1.5" testID="trigger:phase">
                  <View
                    class={
                      core.capture()?.triggerPhase === "waiting"
                        ? "size-2 rounded-full bg-trigger animate-pulse motion-reduce:animate-none"
                        : "size-2 rounded-full bg-trigger"
                    }
                  />
                  <Text class="text-sm">{label()}</Text>
                </View>
              )}
            </If>
            <If when={lock()}>
              {(reason) => (
                <Text class="text-xs text-muted-foreground" testID="trigger:locked">
                  {reason()}
                </Text>
              )}
            </If>
            <If
              when={s().capabilities.dso}
              else={<LogicTriggerForm core={core} trigger={s().logic} caps={s().capabilities} locked={logicLock() !== null} />}
            >
              <DsoTriggerForm core={core} trigger={s().dso} locked={dsoLock() !== null} />
            </If>
          </View>
        </ScrollArea>
      )}
    </If>
  );
}
