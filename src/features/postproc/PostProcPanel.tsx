// The Filter sidebar panel: glitch removal and invert per logic channel on
// the captured data. The settings and what is applied are the core's
// (`Session.glitchFilter`, `applyGlitchFilter`, `clearGlitchFilter`); the
// panel holds only the edits not applied yet. Data events do not touch them.
import { signal, Text, View } from "nsh";
import type { GlitchChannel } from "pxstudio-core";
import { act } from "../../store/act";
import { messageOf } from "../../store/act";
import type { Core } from "../../store/core";
import { Button, Empty, EmptyDescription, EmptyHeader, EmptyTitle, ScrollArea, Spinner, toast } from "../../ui";
import { ChannelRow } from "./ChannelRow";
import { canApply, draftRows, type Outcome, statusText } from "./state";
export function PostProcPanel(props: { core: Core }) {
  const core = props.core;
  // The edits and the settings they were made against: when the applied
  // settings change the edits stop counting (PXTOOL's `reload`), and a data
  // event, which leaves the settings alone, never touches them.
  const drafted = signal<{ key: string; edits: Record<number, Partial<GlitchChannel>> }>({ key: "", edits: {} });
  const applying = signal(false);
  const outcome = signal<Outcome>("none");
  const state = () => core.glitchFilter();
  const key = () => JSON.stringify(state()?.channels ?? []);
  const edits = () => (drafted().key === key() ? drafted().edits : {});
  const rows = () => draftRows(state(), edits());
  const names = () => new Map(core.traces().map((t) => [t.index, t.name] as const));
  const edit = (index: number, change: Partial<GlitchChannel>) =>
    drafted.set({ key: key(), edits: { ...edits(), [index]: { ...edits()[index], ...change } } });
  const busy = () => applying() || core.running();
  const apply = async () => {
    const session = core.session();
    if (!session) return;
    applying.set(true);
    outcome.set("none");
    try {
      const regions = await session.applyGlitchFilter(rows());
      if (regions === 0 && !state()?.applied) outcome.set("noGlitches");
    } catch (e) {
      toast.error(messageOf(e));
    } finally {
      applying.set(false);
    }
  };
  const clear = () => {
    outcome.set("none");
    act(core.session()?.clearGlitchFilter());
  };
  return (
    <View class="flex-1">
      <If
        when={rows().length > 0}
        else={
          <Empty>
            <EmptyHeader>
              <EmptyTitle title="No logic channels" />
              <EmptyDescription description="The glitch filter works on logic analyzer data." />
            </EmptyHeader>
          </Empty>
        }
      >
        <Text class="px-3 pt-3 text-xs text-muted-foreground">
          Invert flips a channel's level. Remove glitches flips runs no longer than the width back to the level around them. It changes the captured data until you clear it.
        </Text>
        <ScrollArea class="flex-1">
          <View class="px-3 pb-2" testID="postproc:rows">
            <Each of={rows()} key={(r) => r.index}>
              {(r) => (
                <ChannelRow
                  row={r()}
                  name={names().get(r().index) ?? `Channel ${r().index}`}
                  disabled={busy()}
                  onEdit={(change) => edit(r().index, change)}
                />
              )}
            </Each>
          </View>
        </ScrollArea>
        <View class="shrink-0 gap-2 border-t border-border p-3">
          <View class="h-5 flex-row items-center gap-2">
            <If when={applying()}>
              <Spinner />
            </If>
            <Text class="text-sm" testID="postproc:status">
              {statusText(state(), applying(), outcome())}
            </Text>
          </View>
          <View class="flex-row gap-2">
            <Button
              label="Apply"
              icon="check"
              testID="postproc:apply"
              disabled={!canApply(state(), rows(), busy())}
              onPress={() => void apply()}
            />
            <Button
              label="Clear"
              variant="outline"
              testID="postproc:clear"
              disabled={busy() || !state()?.applied}
              onPress={clear}
            />
          </View>
        </View>
      </If>
    </View>
  );
}
