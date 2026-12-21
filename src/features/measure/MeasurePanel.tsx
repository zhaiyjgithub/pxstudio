// The Measure sidebar panel: the cursors (time, the distance between
// neighbours, jump, remove, clear) and the pulse at the measure point as
// numbers with units. Cursors and the measure point are the session's;
// this panel only calls its methods.
import { signal, Text, View } from "nsh";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
import {
  Button,
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
  IconButton,
  Input,
  ScrollArea,
  Select,
} from "../../ui";
import { activeCursor, addAtCentre, jumpTo } from "./cursors";
import { cursorDeltas, deltaText, formatAt, parseTime, pulseRows } from "./format";
import { createMeasureState } from "./state";
/** A cursor's time as a field: typing a time and pressing Enter moves the cursor; leaving the field puts the time back. */
function CursorTime(props: { core: Core; cursorKey: number; sample: number; rate: number; label: string }) {
  const draft = signal<string | null>(null);
  const shown = () => formatAt(props.sample, props.rate);
  const bad = () => {
    const d = draft();
    return d !== null && parseTime(d, props.rate, shown()) === null;
  };
  const commit = (text: string) => {
    const at = parseTime(text, props.rate, shown());
    if (at === null) return;
    // The last sample the capture has.
    const last = Math.max(0, (props.core.capture()?.samples ?? 1) - 1);
    draft.set(null);
    act(props.core.session()?.moveCursor(props.cursorKey, Math.min(last, at)));
  };
  return (
    <Input
      size="sm"
      class="flex-1 tabular-nums"
      accessibilityLabel={props.label}
      testID={`cursor-time:${props.cursorKey}`}
      value={draft() ?? shown()}
      invalid={bad()}
      onChange={({ value }) => draft.set(value)}
      onSubmit={({ value }) => commit(value)}
      onBlur={() => draft.set(null)}
    />
  );
}
export function MeasurePanel(props: { core: Core }) {
  const core = props.core;
  const state = createMeasureState(core);
  const chosen = signal<string | null>(null);
  const channels = () => core.traces().filter((t) => t.enabled && t.kind === "logic");
  // The chosen channel while it is still a logic channel that is on; else the first.
  const channel = () => {
    const list = channels();
    return list.find((t) => String(t.index) === chosen())?.index ?? list[0]?.index ?? null;
  };
  const nameOf = (index: number) => core.traces().find((t) => t.index === index)?.name ?? `Channel ${index}`;
  const deltas = () => cursorDeltas(state.cursors(), state.rate());
  const hasData = () => (core.capture()?.samples ?? 0) > 0;
  return (
    <ScrollArea class="flex-1">
      <View class="gap-4 p-3">
        <View class="gap-1">
          <View class="h-7 flex-row items-center gap-1">
            <Text class="flex-1 text-sm font-medium">Cursors</Text>
            <IconButton icon="plus" label="Add cursor" testID="measure:add" disabled={!hasData()} onPress={() => addAtCentre(core)} />
            <IconButton
              icon="trash-2"
              label="Clear cursors"
              testID="measure:clear"
              disabled={state.cursors().length === 0}
              onPress={() => act(core.session()?.clearCursors())}
            />
          </View>
          <If
            when={state.cursors().length > 0}
            else={<Text class="text-xs text-muted-foreground">No cursors. Add one here or right-click the waveform.</Text>}
          >
            <Each of={state.cursors()} key={(c) => c.key}>
              {(c, i) => (
                <View class="h-7 flex-row items-center gap-1" testID={`cursor:${c().key}`}>
                  <View class="size-2.5 rounded-full bg-cursor" />
                  <Text class="w-6 text-xs tabular-nums text-muted-foreground">{`C${i() + 1}`}</Text>
                  <CursorTime
                    core={core}
                    cursorKey={c().key}
                    sample={c().sample}
                    rate={state.rate()}
                    label={`Time of cursor ${i() + 1}`}
                  />
                  <IconButton
                    icon="locate-fixed"
                    label={`Jump to cursor ${i() + 1}`}
                    size="sm"
                    onPress={() => {
                      activeCursor.set(c().key);
                      jumpTo(core, c().sample);
                    }}
                  />
                  <IconButton
                    icon="ruler"
                    label={`Measure pulse at cursor ${i() + 1}`}
                    size="sm"
                    disabled={channel() === null}
                    onPress={() => {
                      const ch = channel();
                      if (ch !== null) act(core.session()?.setMeasurePoint(ch, c().sample));
                    }}
                  />
                  <IconButton
                    icon="x"
                    label={`Remove cursor ${i() + 1}`}
                    size="sm"
                    onPress={() => act(core.session()?.removeCursor(c().key))}
                  />
                </View>
              )}
            </Each>
          </If>
        </View>
        <If when={deltas().length > 0}>
          <View class="gap-1" testID="measure:deltas">
            <Text class="h-7 text-sm font-medium">Distance</Text>
            <Each of={deltas()} key={(d) => `${d.from}:${d.to}`}>
              {(d) => (
                <View class="h-7 flex-row items-center gap-2">
                  <Text class="w-14 text-xs tabular-nums text-muted-foreground">{`C${d().fromLabel} → C${d().toLabel}`}</Text>
                  <Text class="flex-1 text-sm tabular-nums">{`Δ ${deltaText(d()).time}`}</Text>
                  <Text class="text-xs tabular-nums text-muted-foreground">{deltaText(d()).frequency}</Text>
                </View>
              )}
            </Each>
          </View>
        </If>
        <View class="gap-2">
          <View class="h-7 flex-row items-center gap-1">
            <Text class="flex-1 text-sm font-medium">Pulse</Text>
            <If when={state.point()}>
              <Button
                label="Clear"
                size="sm"
                variant="ghost"
                testID="measure:clear-point"
                onPress={() => act(core.session()?.clearMeasurePoint())}
              />
            </If>
          </View>
          <Select
            accessibilityLabel="Measure channel"
            testID="measure:channel"
            class="w-full"
            placeholder="No logic channel is on"
            items={channels().map((t) => ({ value: String(t.index), title: t.name }))}
            value={channel() === null ? null : String(channel())}
            disabled={channels().length === 0}
            onValueChange={({ value }) => chosen.set(value)}
          />
          <If
            when={state.point()}
            else={
              <Text class="text-xs text-muted-foreground">
                Use a cursor's ruler button to measure the pulse under it on the channel above.
              </Text>
            }
          >
            {(p) => (
              <Card testID="measure:card" accessibilityLabel="Pulse measurement">
                <CardHeader>
                  <CardTitle title={nameOf(p().channel)} />
                  <CardDescription description={`At ${formatAt(p().sample, state.rate())}`} />
                </CardHeader>
                <CardContent>
                  <Each of={pulseRows(state.measurements())} key={(r) => r.kind}>
                    {(r) => (
                      <View class="h-7 flex-row items-center" testID={`measure:${r().kind}`}>
                        <Text class="flex-1 text-sm text-muted-foreground">{r().label}</Text>
                        <Text class="text-sm tabular-nums">{r().text}</Text>
                      </View>
                    )}
                  </Each>
                </CardContent>
              </Card>
            )}
          </If>
        </View>
      </View>
    </ScrollArea>
  );
}
