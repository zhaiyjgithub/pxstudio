// The Measure sidebar panel: the cursors (time, the distance between
// neighbours, jump, remove, clear) and the pulse at the measure point as
// numbers with units. Cursors and the measure point are the session's;
// this panel only calls its methods.
import { resource, signal, Text, untracked, View } from "nsh";
import { t } from "../../i18n";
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
  Switch,
} from "../../ui";
import { channelAxis } from "../../waveform/lanes";
import { addAtCentre, cursorRegion, jumpTo, selectCursor, selectYCursor, yPair } from "./cursors";
import {
  cursorDeltas,
  deltaSamplesText,
  deltaText,
  edgeRows,
  formatAt,
  formatVolts,
  none,
  pairRows,
  parseTime,
  parseVolts,
  pulseRows,
  yDeltas,
} from "./format";
import { createMeasureState, hasTrigger, hoverMeasureEnabled, setHoverMeasure, setTimeOrigin, timeOriginOf, type TimeOrigin } from "./state";
/** A cursor's time as a field: typing a time and pressing Enter moves the cursor; leaving the field puts the time back. */
function CursorTime(props: { core: Core; cursorKey: number; sample: number; rate: number; origin: number; label: string }) {
  const draft = signal<string | null>(null);
  const shown = () => formatAt(props.sample, props.rate, props.origin);
  const bad = () => {
    const d = draft();
    return d !== null && parseTime(d, props.rate, shown(), props.origin) === null;
  };
  const commit = (text: string) => {
    const at = parseTime(text, props.rate, shown(), props.origin);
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
/** A Y cursor's level as a field: typing a voltage and pressing Enter moves the cursor (kept inside its channel's range); leaving the field puts the level back. */
function YCursorLevel(props: { core: Core; cursorKey: number; volts: number; range: { min: number; max: number } | undefined; label: string }) {
  const draft = signal<string | null>(null);
  const shown = () => formatVolts(props.volts);
  const bad = () => {
    const d = draft();
    return d !== null && parseVolts(d, shown()) === null;
  };
  const commit = (text: string) => {
    const volts = parseVolts(text, shown());
    if (volts === null) return;
    const r = props.range;
    draft.set(null);
    act(props.core.session()?.moveYCursor(props.cursorKey, r ? Math.min(r.max, Math.max(r.min, volts)) : volts));
  };
  return (
    <Input
      size="sm"
      class="flex-1 tabular-nums"
      accessibilityLabel={props.label}
      testID={`ycursor-level:${props.cursorKey}`}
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
  const nameOf = (index: number) => core.traces().find((t) => t.index === index)?.name ?? t("measure.channel", { index });
  // The Edges card: its own channel, counted between the cursor pair the region helper picks.
  const edgeChosen = signal<string | null>(null);
  const edgeChannel = () => {
    const list = channels();
    return list.find((t) => String(t.index) === edgeChosen())?.index ?? list[0]?.index ?? null;
  };
  const region = () => cursorRegion(core);
  // Counted again when the channel, the cursors or the capture change; not while a capture runs.
  const edgeKey = () => {
    const r = region();
    const ch = edgeChannel();
    const c = core.capture();
    return r && ch !== null && core.session() && c?.state === "stopped" ? `${ch}:${r.start}:${r.end}:${c.samples}` : null;
  };
  const edges = resource(edgeKey, () => {
    const r = region();
    const ch = edgeChannel();
    return r && ch !== null ? untracked(() => core.session())?.countEdges(ch, r.start, r.end).catch(() => null) ?? null : null;
  });
  const deltas = () => cursorDeltas(state.cursors(), state.rate());
  // Y (voltage) cursors: for the enabled analog and oscilloscope channels.
  const analog = () => core.traces().filter((t) => t.enabled && t.kind !== "logic");
  const showY = () => analog().length > 0 || state.yCursors().length > 0;
  const rangeOf = (channel: number) => {
    const c = core.channelConfigs().find((x) => x.index === channel && x.enabled);
    return c ? channelAxis(c) : undefined;
  };
  // A new level starts at 0 V, or the middle of the range when 0 V is off it.
  const addY = () => {
    const first = analog().find((x) => rangeOf(x.index));
    const r = first ? rangeOf(first.index) : undefined;
    if (!first || !r) return;
    act(core.session()?.addYCursor(first.index, r.min <= 0 && r.max >= 0 ? 0 : (r.min + r.max) / 2).then((key) => selectYCursor(key)));
  };
  const yDelta = () => yDeltas(state.yCursors());
  const pair = () => yPair(core);
  const hasData = () => (core.capture()?.samples ?? 0) > 0;
  return (
    <ScrollArea class="flex-1">
      <View class="gap-4 p-3">
        <View class="gap-1">
          <View class="h-7 flex-row items-center gap-2">
            <Text class="flex-1 text-sm font-medium">{t("measure.timeOrigin")}</Text>
            <Select
              accessibilityLabel={t("measure.timeOrigin")}
              testID="measure:origin"
              class="w-36"
              items={[
                { value: "start", title: t("measure.originStart") },
                { value: "trigger", title: t("measure.originTrigger") },
              ]}
              value={timeOriginOf(core)}
              disabled={!hasTrigger(core)}
              onValueChange={({ value }) => setTimeOrigin(value as TimeOrigin)}
            />
          </View>
          <Text class="text-xs text-muted-foreground" testID="measure:origin-note">
            {!hasTrigger(core)
              ? t("measure.originNoTrigger")
              : timeOriginOf(core) === "trigger"
                ? t("measure.originFromTrigger")
                : t("measure.originFromStart")}
          </Text>
        </View>
        <View class="gap-1">
          <View class="h-7 flex-row items-center gap-1">
            <Text class="flex-1 text-sm font-medium">{t("measure.cursors")}</Text>
            <IconButton icon="plus" label={t("measure.addCursor")} testID="measure:add" disabled={!hasData()} onPress={() => addAtCentre(core)} />
            <IconButton
              icon="trash-2"
              label={t("measure.clearCursors")}
              testID="measure:clear"
              disabled={state.cursors().length === 0}
              onPress={() => act(core.session()?.clearCursors())}
            />
          </View>
          <If
            when={state.cursors().length > 0}
            else={<Text class="text-xs text-muted-foreground">{t("measure.noCursors")}</Text>}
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
                    origin={state.origin()}
                    label={t("measure.cursorTime", { n: i() + 1 })}
                  />
                  <IconButton
                    icon="locate-fixed"
                    label={t("measure.jumpTo", { n: i() + 1 })}
                    size="sm"
                    onPress={() => {
                      selectCursor(c().key);
                      jumpTo(core, c().sample);
                    }}
                  />
                  <IconButton
                    icon="ruler"
                    label={t("measure.pulseAt", { n: i() + 1 })}
                    size="sm"
                    disabled={channel() === null}
                    onPress={() => {
                      const ch = channel();
                      if (ch !== null) act(core.session()?.setMeasurePoint(ch, c().sample));
                    }}
                  />
                  <IconButton
                    icon="x"
                    label={t("measure.remove", { n: i() + 1 })}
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
            <Text class="h-7 text-sm font-medium">{t("measure.distance")}</Text>
            <Each of={deltas()} key={(d) => `${d.from}:${d.to}`}>
              {(d) => (
                <View class="h-7 flex-row items-center gap-2">
                  <Text class="w-14 text-xs tabular-nums text-muted-foreground">{`C${d().fromLabel} → C${d().toLabel}`}</Text>
                  <Text class="text-sm tabular-nums">{`Δ ${deltaText(d()).time}`}</Text>
                  <Text class="flex-1 text-xs tabular-nums text-muted-foreground" testID="measure:delta-samples">
                    {deltaSamplesText(d()) ?? ""}
                  </Text>
                  <Text class="text-xs tabular-nums text-muted-foreground">{deltaText(d()).frequency}</Text>
                </View>
              )}
            </Each>
          </View>
        </If>
        <If when={showY()}>
          <View class="gap-1" testID="measure:ycursors">
            <View class="h-7 flex-row items-center gap-1">
              <Text class="flex-1 text-sm font-medium">{t("measure.yCursors")}</Text>
              <IconButton
                icon="plus"
                label={t("measure.addYCursor")}
                testID="measure:add-y"
                disabled={!analog().some((x) => rangeOf(x.index))}
                onPress={addY}
              />
              <IconButton
                icon="trash-2"
                label={t("measure.clearYCursors")}
                testID="measure:clear-y"
                disabled={state.yCursors().length === 0}
                onPress={() => act(core.session()?.clearYCursors())}
              />
            </View>
            <If
              when={state.yCursors().length > 0}
              else={<Text class="text-xs text-muted-foreground">{t("measure.noYCursors")}</Text>}
            >
              <Each of={state.yCursors()} key={(c) => c.key}>
                {(c, i) => (
                  <View class="h-7 flex-row items-center gap-1" testID={`ycursor:${c().key}`}>
                    <View class="size-2.5 rounded-full bg-cursor" />
                    <Text class="w-6 text-xs tabular-nums text-muted-foreground">{`Y${i() + 1}`}</Text>
                    <Text class="w-12 shrink-0 truncate text-xs text-muted-foreground">{nameOf(c().channel)}</Text>
                    <YCursorLevel
                      core={core}
                      cursorKey={c().key}
                      volts={c().volts}
                      range={rangeOf(c().channel)}
                      label={t("measure.yCursorLevel", { n: i() + 1 })}
                    />
                    <IconButton
                      icon="x"
                      label={t("measure.removeY", { n: i() + 1 })}
                      size="sm"
                      onPress={() => act(core.session()?.removeYCursor(c().key))}
                    />
                  </View>
                )}
              </Each>
            </If>
          </View>
          <If when={yDelta().length > 0}>
            <View class="gap-1" testID="measure:y-deltas">
              <Text class="h-7 text-sm font-medium">{t("measure.voltageDistance")}</Text>
              <Each of={yDelta()} key={(d) => `${d.from}:${d.to}`}>
                {(d) => (
                  <View class="h-7 flex-row items-center gap-2">
                    <Text class="w-14 text-xs tabular-nums text-muted-foreground">{`Y${d().fromLabel} → Y${d().toLabel}`}</Text>
                    <Text class="flex-1 text-sm tabular-nums">{`Δ ${formatVolts(d().volts)}`}</Text>
                    <Text class="text-xs text-muted-foreground">{nameOf(d().channel)}</Text>
                  </View>
                )}
              </Each>
            </View>
          </If>
          <If when={pair()}>
            {(p) => (
              <Card testID="measure:pair-card" accessibilityLabel={t("measure.pair")}>
                <CardHeader>
                  <CardTitle title={nameOf(p().channel)} />
                  <CardDescription
                    description={t("measure.pairBetween", { low: p().low.label, high: p().high.label })}
                  />
                </CardHeader>
                <CardContent>
                  <Each of={pairRows(p().high.volts - p().low.volts, region(), state.rate())} key={(r) => r.kind}>
                    {(r) => (
                      <View class="h-7 flex-row items-center" testID={`measure:pair-${r().kind}`}>
                        <Text class="flex-1 text-sm text-muted-foreground">{r().label}</Text>
                        <Text class="text-sm tabular-nums">{r().text}</Text>
                      </View>
                    )}
                  </Each>
                </CardContent>
              </Card>
            )}
          </If>
        </If>
        <View class="h-7 flex-row items-center gap-2">
          <Text class="flex-1 text-sm">{t("measure.hover")}</Text>
          <Switch
            size="sm"
            testID="measure:hover"
            accessibilityLabel={t("measure.hover")}
            checked={hoverMeasureEnabled()}
            onCheckedChange={({ checked }) => setHoverMeasure(checked)}
          />
        </View>
        <View class="gap-2">
          <View class="h-7 flex-row items-center gap-1">
            <Text class="flex-1 text-sm font-medium">{t("measure.pulse")}</Text>
            <If when={state.point()}>
              <Button
                label={t("common.clear")}
                size="sm"
                variant="ghost"
                testID="measure:clear-point"
                onPress={() => act(core.session()?.clearMeasurePoint())}
              />
            </If>
          </View>
          <Select
            accessibilityLabel={t("measure.channelLabel")}
            testID="measure:channel"
            class="w-full"
            placeholder={t("measure.noLogicChannel")}
            items={channels().map((t) => ({ value: String(t.index), title: t.name }))}
            value={channel() === null ? null : String(channel())}
            disabled={channels().length === 0}
            onValueChange={({ value }) => chosen.set(value)}
          />
          <If
            when={state.point()}
            else={
              <Text class="text-xs text-muted-foreground">{t("measure.pulseHelp")}</Text>
            }
          >
            {(p) => (
              <Card testID="measure:card" accessibilityLabel={t("measure.pulseMeasurement")}>
                <CardHeader>
                  <CardTitle title={nameOf(p().channel)} />
                  <CardDescription description={t("measure.at", { time: formatAt(p().sample, state.rate(), state.origin()) })} />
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
        <View class="gap-2">
          <Text class="h-7 text-sm font-medium">{t("measure.edges")}</Text>
          <Select
            accessibilityLabel={t("measure.edgesChannel")}
            testID="measure:edges-channel"
            class="w-full"
            placeholder={t("measure.noLogicChannel")}
            items={channels().map((t) => ({ value: String(t.index), title: t.name }))}
            value={edgeChannel() === null ? null : String(edgeChannel())}
            disabled={channels().length === 0}
            onValueChange={({ value }) => edgeChosen.set(value)}
          />
          <If
            when={region()}
            else={<Text class="text-xs text-muted-foreground">{t("measure.edgesHelp")}</Text>}
          >
            {(r) => (
              <Card testID="measure:edges-card" accessibilityLabel={t("measure.edgesCount")}>
                <CardHeader>
                  <CardTitle title={edgeChannel() === null ? none : nameOf(edgeChannel()!)} />
                  <CardDescription
                    description={t("measure.edgesBetween", {
                      from: formatAt(r().start, state.rate(), state.origin()),
                      to: formatAt(r().end, state.rate(), state.origin()),
                    })}
                  />
                </CardHeader>
                <CardContent>
                  <Each of={edgeRows(edges() ?? null)} key={(row) => row.kind}>
                    {(row) => (
                      <View class="h-7 flex-row items-center" testID={`measure:edges-${row().kind}`}>
                        <Text class="flex-1 text-sm text-muted-foreground">{row().label}</Text>
                        <Text class="text-sm tabular-nums">{row().text}</Text>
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
