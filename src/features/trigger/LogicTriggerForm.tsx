// The logic analyzer's trigger: the position, then Simple (one condition
// per channel), Advanced (stages) or Serial. Every change goes to the core
// at once (`Session.setLogicTrigger`); the form shows what the core holds.
import { signal, Text, View } from "nsh";
import type { LogicTrigger, SerialTrigger, TriggerCapabilities, TriggerMode, TriggerStage } from "pxstudio-core";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
import {
  Button,
  Checkbox,
  Field,
  FieldLabel,
  IconButton,
  Label,
  NumberInput,
  Select,
  Slider,
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
} from "../../ui";
import { PatternField, PatternLegend } from "./PatternField";
import { anyPattern, clampPosition, type Condition, conditionAt, conditionCount, conditions, withCondition } from "./pattern";

const logicItems = [
  { value: "and", title: "And" },
  { value: "or", title: "Or" },
];

export function LogicTriggerForm(props: { core: Core; trigger: LogicTrigger; caps: TriggerCapabilities; locked: boolean }) {
  const core = props.core;
  const n = () => props.caps.channels;
  // A change asked for: the trigger as it is, with the change, waiting for a capture.
  const apply = (patch: Partial<LogicTrigger>) =>
    act(
      core.session()?.setLogicTrigger({
        ...props.trigger,
        enabled: true,
        ...patch,
        // A stored position above what the device allows now (a deeper capture) is capped, as PXTOOL does.
        position: clampPosition(patch.position ?? props.trigger.position, props.caps.minPosition, props.caps.maxPosition),
      }),
    );
  const setMode = (mode: TriggerMode) => {
    if (mode === props.trigger.mode) return;
    const stages = props.trigger.stages.length > 0 ? props.trigger.stages : [newStage(n())];
    apply({ mode, stages });
  };
  return (
    <View class="gap-4">
      <PositionField
        value={props.trigger.position}
        min={props.caps.minPosition}
        max={props.caps.maxPosition}
        disabled={props.locked || props.caps.stream}
        testID="trigger:position"
        onValue={(position) => apply({ position })}
      />
      <If when={props.caps.stream}>
        <Text class="text-xs text-muted-foreground" testID="trigger:stream">
          Stream mode: the trigger position is fixed and only the simple trigger works.
        </Text>
      </If>
      <Tabs value={props.trigger.mode} onValueChange={({ value }) => setMode(value as TriggerMode)} class="gap-3">
        <TabsList accessibilityLabel="Trigger type" class="w-full">
          <TabsTrigger value="simple" label="Simple" disabled={props.locked} class="flex-1" />
          <TabsTrigger value="advanced" label="Advanced" disabled={props.locked || !props.caps.advanced} class="flex-1" />
          <TabsTrigger value="serial" label="Serial" disabled={props.locked || !props.caps.advanced} class="flex-1" />
        </TabsList>
        <If when={!props.caps.advanced && !props.caps.stream}>
          <Text class="text-xs text-muted-foreground">This device has the simple trigger only.</Text>
        </If>
        <TabsContent value="simple">
          <SimpleForm
            core={core}
            pattern={props.trigger.simple}
            channels={n()}
            locked={props.locked}
            onPattern={(simple) => apply({ simple })}
          />
        </TabsContent>
        <TabsContent value="advanced">
          <StagesForm
            stages={props.trigger.stages}
            channels={n()}
            max={props.caps.maxStages}
            locked={props.locked}
            onStages={(stages) => apply({ stages })}
          />
        </TabsContent>
        <TabsContent value="serial">
          <SerialForm
            core={core}
            serial={props.trigger.serial}
            channels={n()}
            locked={props.locked}
            onSerial={(serial) => apply({ serial })}
          />
        </TabsContent>
      </Tabs>
    </View>
  );
}

/** The trigger position: a slider and a number, in percent of the capture before the trigger. */
export function PositionField(props: {
  value: number;
  min: number;
  max: number;
  disabled: boolean;
  testID: string;
  onValue: (value: number) => void;
}) {
  // While the thumb is dragged it shows the drag; the core gets the value where the drag ends.
  const dragging = signal<number | null>(null);
  const clamp = (v: number) => clampPosition(v, props.min, props.max);
  const shown = () => dragging() ?? clamp(props.value);
  return (
    <Field disabled={props.disabled}>
      <View class="flex-row items-center gap-2">
        <FieldLabel label="Position before the trigger" class="flex-1" />
        <NumberInput
          accessibilityLabel="Trigger position"
          testID={`${props.testID}:value`}
          class="w-28"
          size="sm"
          unit="%"
          min={props.min}
          max={props.max}
          value={shown()}
          disabled={props.disabled}
          onChange={({ value }) => {
            if (value !== null && clamp(value) !== clamp(props.value)) props.onValue(clamp(value));
          }}
        />
      </View>
      <Slider
        accessibilityLabel="Trigger position slider"
        testID={`${props.testID}:slider`}
        min={props.min}
        max={props.max}
        value={[shown()]}
        disabled={props.disabled || props.min === props.max}
        onValueChange={({ value }) => dragging.set(value[0] ?? null)}
        onValueCommit={({ value }) => {
          dragging.set(null);
          const v = value[0];
          if (v !== undefined && clamp(v) !== clamp(props.value)) props.onValue(clamp(v));
        }}
      />
    </Field>
  );
}

function SimpleForm(props: {
  core: Core;
  pattern: string;
  channels: number;
  locked: boolean;
  onPattern: (pattern: string) => void;
}) {
  const traces = () => props.core.traces().filter((t) => t.kind === "logic" && t.index < props.channels);
  const count = () => conditionCount(props.pattern);
  return (
    <View class="gap-1">
      <View class="h-7 flex-row items-center gap-2">
        <Text class="shrink-0 text-sm font-medium">Conditions</Text>
        {/* The count gives way to the title in a narrow sidebar: it shortens to one line. */}
        <Text class="min-w-0 flex-1 text-end text-xs tabular-nums text-muted-foreground line-clamp-1" testID="trigger:count">
          {count() === 0 ? "None: captures start at once" : `${count()} set`}
        </Text>
        <Button
          label="Clear"
          size="sm"
          variant="ghost"
          testID="trigger:clear"
          disabled={props.locked || count() === 0}
          onPress={() => props.onPattern(anyPattern(props.channels))}
        />
      </View>
      <Each of={traces()} key={(t) => t.index}>
        {(t) => (
          <View class="h-7 flex-row items-center gap-2" testID={`trigger:channel:${t().index}`}>
            {/* The channel's own color is user data (the trace model), not a theme token. */}
            <View class="size-2.5 rounded-full" style={{ backgroundColor: t().color || undefined }} />
            <Text class="w-6 text-xs tabular-nums text-muted-foreground">{String(t().index)}</Text>
            <Text class="min-w-0 flex-1 text-sm line-clamp-1">{t().name}</Text>
            <Select
              size="sm"
              class="w-32"
              accessibilityLabel={`Trigger condition of channel ${t().index}`}
              items={conditions}
              value={conditionAt(props.pattern, t().index)}
              disabled={props.locked}
              onValueChange={({ value }) =>
                value && props.onPattern(withCondition(props.pattern, t().index, value as Condition, props.channels))
              }
            />
          </View>
        )}
      </Each>
    </View>
  );
}

function newStage(n: number): TriggerStage {
  return {
    value0: anyPattern(n),
    value1: anyPattern(n),
    inv0: false,
    inv1: false,
    logic: "and",
    contiguous: false,
    count: 1,
  };
}

function StagesForm(props: {
  stages: TriggerStage[];
  channels: number;
  max: number;
  locked: boolean;
  onStages: (stages: TriggerStage[]) => void;
}) {
  const change = (index: number, patch: Partial<TriggerStage>) =>
    props.onStages(props.stages.map((s, i) => (i === index ? { ...s, ...patch } : s)));
  return (
    <View class="gap-3">
      <View class="h-7 flex-row items-center gap-2">
        <Text class="flex-1 text-sm font-medium">Stages</Text>
        <Text class="text-xs tabular-nums text-muted-foreground">{`${props.stages.length} of ${props.max}`}</Text>
        <IconButton
          icon="plus"
          label="Add stage"
          size="sm"
          testID="trigger:add-stage"
          disabled={props.locked || props.stages.length >= props.max}
          onPress={() => props.onStages([...props.stages, newStage(props.channels)])}
        />
      </View>
      <Text class="text-xs text-muted-foreground">Each stage waits for its patterns, then the next stage starts.</Text>
      <Each of={props.stages.map((s, i) => ({ s, i }))} key={(e) => e.i}>
        {(e) => {
          const label = () => `Stage ${e().i + 1}`;
          return (
            <View class="gap-2 rounded-md border border-border p-2" testID={`trigger:stage:${e().i}`} accessibilityLabel={label()}>
              <View class="h-7 flex-row items-center gap-1">
                <Text class="flex-1 text-sm font-medium">{label()}</Text>
                <IconButton
                  icon="trash-2"
                  label={`Remove ${label().toLowerCase()}`}
                  size="sm"
                  disabled={props.locked || props.stages.length <= 1}
                  onPress={() => props.onStages(props.stages.filter((_, i) => i !== e().i))}
                />
              </View>
              <PatternField
                label={`${label()} pattern A`}
                pattern={e().s.value0}
                channels={props.channels}
                disabled={props.locked}
                onPattern={(value0) => change(e().i, { value0 })}
              />
              <CheckRow
                label={`${label()} pattern A must not match`}
                text="Not A"
                checked={e().s.inv0}
                disabled={props.locked}
                onChecked={(inv0) => change(e().i, { inv0 })}
              />
              <View class="flex-row items-center gap-2">
                <Text class="flex-1 text-sm">Combine A and B with</Text>
                <Select
                  size="sm"
                  class="w-24"
                  accessibilityLabel={`${label()} combination`}
                  items={logicItems}
                  value={e().s.logic}
                  disabled={props.locked}
                  onValueChange={({ value }) => value && change(e().i, { logic: value as TriggerStage["logic"] })}
                />
              </View>
              <PatternField
                label={`${label()} pattern B`}
                pattern={e().s.value1}
                channels={props.channels}
                disabled={props.locked}
                onPattern={(value1) => change(e().i, { value1 })}
              />
              <CheckRow
                label={`${label()} pattern B must not match`}
                text="Not B"
                checked={e().s.inv1}
                disabled={props.locked}
                onChecked={(inv1) => change(e().i, { inv1 })}
              />
              <View class="flex-row items-center gap-2">
                <Text class="flex-1 text-sm">Matches before it passes</Text>
                <NumberInput
                  accessibilityLabel={`${label()} count`}
                  class="w-28"
                  size="sm"
                  min={1}
                  max={2147483647}
                  value={e().s.count}
                  disabled={props.locked}
                  onChange={({ value }) => {
                    if (value !== null && value >= 1 && Math.round(value) !== e().s.count)
                      change(e().i, { count: Math.round(value) });
                  }}
                />
              </View>
              <CheckRow
                label={`${label()} contiguous`}
                text="Matches follow each other directly"
                checked={e().s.contiguous}
                disabled={props.locked}
                onChecked={(contiguous) => change(e().i, { contiguous })}
              />
            </View>
          );
        }}
      </Each>
      <PatternLegend />
    </View>
  );
}

function CheckRow(props: {
  label: string;
  text: string;
  checked: boolean;
  disabled: boolean;
  onChecked: (checked: boolean) => void;
}) {
  return (
    <View class="h-7 flex-row items-center gap-2">
      <Checkbox
        accessibilityLabel={props.label}
        checked={props.checked}
        disabled={props.disabled}
        onCheckedChange={({ checked }) => props.onChecked(checked)}
      />
      <Label
        text={props.text}
        disabled={props.disabled}
        onPress={() => {
          if (!props.disabled) props.onChecked(!props.checked);
        }}
      />
    </View>
  );
}

function SerialForm(props: {
  core: Core;
  serial: SerialTrigger;
  channels: number;
  locked: boolean;
  onSerial: (serial: SerialTrigger) => void;
}) {
  const set = (patch: Partial<SerialTrigger>) => props.onSerial({ ...props.serial, ...patch });
  const channelItems = () =>
    props.core
      .traces()
      .filter((t) => t.kind === "logic" && t.index < props.channels)
      .map((t) => ({ value: String(t.index), title: `${t.index} ${t.name}` }));
  return (
    <View class="gap-3">
      <Text class="text-xs text-muted-foreground">
        After the start flag, a data bit is read at each clock flag until the stop flag; the trigger fires when the bits
        match the data value.
      </Text>
      <PatternField
        label="Start flag"
        pattern={props.serial.start}
        channels={props.channels}
        disabled={props.locked}
        onPattern={(start) => set({ start })}
      />
      <PatternField
        label="Stop flag"
        pattern={props.serial.stop}
        channels={props.channels}
        disabled={props.locked}
        onPattern={(stop) => set({ stop })}
      />
      <PatternField
        label="Clock flag"
        pattern={props.serial.clock}
        channels={props.channels}
        disabled={props.locked}
        onPattern={(clock) => set({ clock })}
      />
      <Field disabled={props.locked}>
        <FieldLabel label="Data channel" />
        <Select
          accessibilityLabel="Data channel"
          class="w-full"
          items={channelItems()}
          value={String(props.serial.dataChannel)}
          disabled={props.locked}
          onValueChange={({ value }) => value && set({ dataChannel: Number(value) })}
        />
      </Field>
      <PatternField
        label="Data value"
        pattern={props.serial.data}
        channels={props.channels}
        disabled={props.locked}
        onPattern={(data) => set({ data })}
      />
      <View class="flex-row items-center gap-2">
        <Text class="flex-1 text-sm">Data bits</Text>
        <NumberInput
          accessibilityLabel="Data bits"
          class="w-28"
          size="sm"
          min={1}
          max={16}
          value={props.serial.bits}
          disabled={props.locked}
          onChange={({ value }) => {
            if (value !== null && value >= 1 && value <= 16 && Math.round(value) !== props.serial.bits)
              set({ bits: Math.round(value) });
          }}
        />
      </View>
      <PatternLegend />
    </View>
  );
}
