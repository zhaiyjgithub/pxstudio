// The trace headers: a column beside the waveform with one row per lane, at
// the lane's y and height (both from `layoutLanes`, so they line up). A
// channel's row shows its trace color (a picker), its name (renamed with a
// double click or Enter), on oscilloscope and analog lanes the V/div the
// device uses, on logic lanes PXTOOL's five trigger toggles (rising, high,
// falling, low, either edge), and at its end a badge with the channel index
// (PXTOOL's label). A decoder's first row shows its color, name, channels
// and a `D` badge; its other rows show their titles. The row's context menu
// sets the lane's height. With the trigger settings hidden (the toolbar's
// eye) the column collapses to the badges. When the lanes are taller than the
// view the rows scroll with them (`scrollY`), under the fixed ruler space.
// Names and colors are the session's (`Session.setTrace`), the trigger is the
// session's simple trigger (`Session.setLogicTrigger`, the Trigger panel's
// too); the heights and the eye are view preferences (`rows.ts`, `headers.ts`).
import { resource, signal, Text, View } from "nsh";
import { Menu } from "nsh/desktop";
import type { PressEvent } from "nsh";
import { type DecoderInfo, Decoders, type DecoderState } from "pxstudio-core";
import { act } from "../store/act";
import type { Core } from "../store/core";
import { formatVdiv } from "../features/dso/format";
import { clampPosition, type Condition, conditionAt, withCondition } from "../features/trigger/pattern";
import { t } from "../i18n";
import { ColorPicker, hint, IconToggle, type IconName, Input } from "../ui";
import { headerOptions, traceHeaderWidth } from "./headers";
import type { WaveLane } from "./lanes";
import { RowResizeHandle } from "./RowResizeHandle";
import { heightChoices, heightLabel, type RowHeights } from "./rows";

export interface TraceHeadersProps {
  core: Core;
  lanes: WaveLane[];
  heights: RowHeights;
  /** The ruler's height: the space above the first row. */
  ruler: number;
  /** How far the rows are scrolled up, in points: the renderer's `scrollY`. */
  scrollY?: number;
  class?: string;
}

/** Whether the headers show trigger toggles: the device is in logic mode and a logic lane is shown. */
export function showsTriggerToggles(core: Core, lanes: readonly WaveLane[]): boolean {
  return !!core.trigger()?.capabilities.logic && lanes.some((l) => l.kind === "logic");
}

/** The header column's width for these lanes, in points. */
export const headerColumnWidth = (core: Core, lanes: readonly WaveLane[]) => traceHeaderWidth(showsTriggerToggles(core, lanes));

export function TraceHeaders(props: TraceHeadersProps) {
  // The decoders' own channel order, for the channel list of a decoder's header (PXTOOL lists them so).
  const infos = resource(async () => Decoders.list());
  // Each decoder's first row, by lane key.
  const firstRows = () => {
    const seen = new Set<string>();
    const out = new Set<string>();
    for (const l of props.lanes) {
      if (l.kind === "decode" && l.decoder !== undefined && !seen.has(l.decoder)) {
        seen.add(l.decoder);
        out.add(laneKey(l));
      }
    }
    return out;
  };
  return (
    <View
      accessibilityLabel={t("wave.traceHeaders")}
      role="group"
      testID="trace-headers"
      style={{ width: headerColumnWidth(props.core, props.lanes) }}
      class={`shrink-0 border-e border-border bg-background ${props.class ?? ""}`}
    >
      <View style={{ height: props.ruler }} class="border-b border-border" />
      <View class="flex-1 overflow-hidden">
        <View style={{ marginTop: -(props.scrollY ?? 0) }}>
          <Each of={props.lanes} key={(l) => laneKey(l)}>
            {(lane) =>
              lane().kind === "decode" ? (
                <DecodeHeader core={props.core} lane={lane()} first={firstRows().has(laneKey(lane()))} infos={infos() ?? []} />
              ) : lane().kind === "math" ? (
                <MathHeader core={props.core} lane={lane()} />
              ) : (
                <ChannelHeader {...props} lane={lane()} />
              )
            }
          </Each>
        </View>
      </View>
    </View>
  );
}

const laneKey = (l: WaveLane) => (l.kind === "decode" ? `${l.decoder}:${l.row}` : l.kind === "math" ? "math" : `ch${l.channel}`);

/** The math operations' symbols. */
export const mathSymbols = { add: "+", sub: "−", mul: "×", div: "÷" } as const;

// The decoder colors as classes (static strings, so the build's class check sees them), by decoder order.
const decodeSwatch = ["bg-decode-1", "bg-decode-2", "bg-decode-3", "bg-decode-4", "bg-decode-5", "bg-decode-6", "bg-decode-7", "bg-decode-8"];

const decodeBorder = [
  "border-decode-1",
  "border-decode-2",
  "border-decode-3",
  "border-decode-4",
  "border-decode-5",
  "border-decode-6",
  "border-decode-7",
  "border-decode-8",
];

const decodeClass = (classes: string[], index: number) => classes[((index % classes.length) + classes.length) % classes.length];

/**
 * PXTOOL's label at a trace's right (`Trace::paint_label`): the channel index, `D` for a decoder, `M` for math,
 * outlined in the trace's color. The trace color is user data (the trace model), not a theme token.
 */
function TraceBadge(props: { text: string; color?: string; colorClass?: string; testID?: string }) {
  return (
    <View
      testID={props.testID}
      style={props.color ? { borderColor: props.color } : undefined}
      class={`h-5 min-w-5 shrink-0 items-center justify-center rounded-sm border px-1 ${props.colorClass ?? (props.color ? "" : "border-border")}`}
    >
      <Text class="text-xs font-medium tabular-nums text-foreground">{props.text}</Text>
    </View>
  );
}

/** The math lane's header: its name and the operation, with nothing to edit (the Function panel sets them). */
function MathHeader(props: { core: Core; lane: WaveLane }) {
  const op = () => props.core.functions()?.math.op;
  return (
    <View
      style={{ height: props.lane.height }}
      accessibilityLabel={t("wave.traceHeader", { name: props.lane.label })}
      testID="trace-header:math"
      class="flex-row items-center gap-2 border-b border-border px-2"
    >
      <If when={headerOptions.triggersVisible()}>
        <Text class="truncate min-w-0 flex-1 text-xs text-foreground">{props.lane.label}</Text>
        <If when={op()}>{(o) => <Text class="text-xs text-muted-foreground">{mathSymbols[o()]}</Text>}</If>
      </If>
      <TraceBadge text="M" />
    </View>
  );
}

/**
 * A decoder's channels as PXTOOL's header lists them (`DecodeTrace::paint_type_options`): through its channels in
 * order, a run of consecutive indexes becomes `high-low` and others are put in front with a comma, so `[1, 0]` reads
 * `0,1` and `[0, 1, 2]` reads `2-0`.
 */
export function channelList(indexes: readonly number[]): string {
  if (indexes.length === 0) return "";
  let last = indexes[0];
  let text = String(last);
  for (const i of indexes.slice(1)) {
    const dash = text.indexOf("-");
    if (i === last + 1 && dash < 3 && dash > 0) text = text.split(String(last)).join(String(i));
    else if (i === last + 1) text = `${i}-${text}`;
    else text = `${i},${text}`;
    last = i;
  }
  return text;
}

/** The channel indexes a decoder runs with, in the decoder's own channel order (`info`), else by channel id. */
export function decoderChannels(d: Pick<DecoderState, "channels">, info?: Pick<DecoderInfo, "channels">): number[] {
  const ids = info ? info.channels.map((c) => c.id).filter((id) => id in d.channels) : Object.keys(d.channels);
  return ids.map((id) => d.channels[id]);
}

function DecodeHeader(props: { core: Core; lane: WaveLane; first: boolean; infos: DecoderInfo[] }) {
  const index = () => props.core.decoders().findIndex((d) => d.instanceId === props.lane.decoder);
  const decoder = () => props.core.decoders()[index()] as DecoderState | undefined;
  const channels = () => {
    const d = decoder();
    return d ? channelList(decoderChannels(d, props.infos.find((i) => i.id === d.decoderId))) : "";
  };
  const visible = () => headerOptions.triggersVisible();
  return (
    <If
      when={props.first ? decoder() : undefined}
      else={
        <View
          style={{ height: props.lane.height }}
          accessibilityLabel={t("wave.traceHeader", { name: props.lane.label })}
          class="justify-center border-b border-border px-2"
        >
          <If when={visible()}>
            <Text class="truncate text-xs text-muted-foreground">{props.lane.label}</Text>
          </If>
        </View>
      }
    >
      {(d) => (
        <View
          style={{ height: props.lane.height }}
          accessibilityLabel={t("wave.traceHeader", { name: d().name })}
          testID={`trace-header:decoder:${d().instanceId}`}
          tooltip={hint(props.lane.label)}
          class="flex-row items-center gap-2 border-b border-border px-2"
        >
          <If when={visible()}>
            <View class={`size-4 shrink-0 rounded-sm ${decodeClass(decodeSwatch, index())}`} />
            <Text class="truncate min-w-0 flex-1 text-xs text-foreground">{d().name}</Text>
            <Text class="shrink-0 text-xs tabular-nums text-muted-foreground" testID={`trace-header:decoder:${d().instanceId}:channels`}>
              {channels()}
            </Text>
          </If>
          <TraceBadge text="D" colorClass={decodeClass(decodeBorder, index())} testID={`trace-header:decoder:${d().instanceId}:badge`} />
        </View>
      )}
    </If>
  );
}

/** PXTOOL's trigger squares in their order (`LogicSignal::paint_type_options`), with their conditions and glyphs. */
export const triggerToggles = (): { condition: Condition; icon: IconName; title: string }[] => [
  { condition: "R", icon: "arrow-up", title: t("trigger.rising") },
  { condition: "1", icon: "arrow-up-to-line", title: t("trigger.high") },
  { condition: "F", icon: "arrow-down", title: t("trigger.falling") },
  { condition: "0", icon: "arrow-down-to-line", title: t("trigger.low") },
  { condition: "C", icon: "arrow-up-down", title: t("trigger.either") },
];

/**
 * A logic channel's trigger toggles. As PXTOOL's `LogicSignal::mouse_press`: a press sets the channel's condition,
 * a press on the set one clears it. The condition is the simple trigger's (the Trigger panel shows the same one);
 * the trigger type the panel has chosen stays. Not while a capture runs (`Header::mousePressEvent`).
 */
function TriggerToggles(props: { core: Core; channel: number; name: string }) {
  const state = () => props.core.trigger();
  const caps = () => state()?.capabilities;
  const shown = () => !!caps()?.logic && props.channel < (caps()?.channels ?? 0);
  const locked = () => !caps()?.editable || props.core.running();
  const current = () => conditionAt(state()?.logic.simple ?? "", props.channel);
  const press = (condition: Condition) => {
    const s = state();
    const session = props.core.session();
    if (!s || !session) return;
    const n = s.capabilities.channels;
    const next = current() === condition ? "X" : condition;
    act(
      session.setLogicTrigger({
        ...s.logic,
        enabled: true,
        simple: withCondition(s.logic.simple, props.channel, next, n),
        // A stored position above what the device allows now is capped, as the Trigger panel does.
        position: clampPosition(s.logic.position, s.capabilities.minPosition, s.capabilities.maxPosition),
      }),
    );
  };
  return (
    <If when={shown()}>
      <View
        role="group"
        accessibilityLabel={t("wave.triggerOf", { name: props.name })}
        testID={`trace-header:${props.channel}:trigger`}
        class="shrink-0 flex-row items-center"
      >
        <Each of={triggerToggles()} key={(c) => c.condition}>
          {(c) => (
            <IconToggle
              icon={c().icon}
              label={t("wave.triggerCondition", { condition: c().title, name: props.name })}
              tone="primary"
              size="sm"
              pressed={current() === c().condition}
              disabled={locked()}
              testID={`trace-header:${props.channel}:trigger:${c().condition}`}
              onPressedChange={() => press(c().condition)}
            />
          )}
        </Each>
      </View>
    </If>
  );
}

function ChannelHeader(props: TraceHeadersProps & { lane: WaveLane }) {
  const editing = signal(false);
  const channel = () => props.lane.channel!;
  const name = () => props.lane.label;
  const visible = () => headerOptions.triggersVisible();
  const config = () => props.core.channelConfigs().find((c) => c.index === channel());
  const apply = (patch: { name?: string; color?: string }) => {
    const s = props.core.session();
    if (s) act(s.setTrace(channel(), patch));
  };
  const commit = (value: string) => {
    editing.set(false);
    const next = value.trim();
    if (next && next !== name()) apply({ name: next });
  };
  const press = (e: PressEvent) => {
    // A double click; Enter and Space report 0 clicks. The name is hidden in the collapsed column.
    if (visible() && (e.clickCount === 2 || e.clickCount === 0)) editing.set(true);
  };
  const menu = (e: { pagePosition: { x: number; y: number } }) => {
    const current = props.heights.choiceOf(channel());
    void Menu.popup(
      [
        { label: t("wave.rename"), disabled: !visible(), onSelect: () => editing.set(true) },
        { type: "separator" },
        {
          label: t("wave.height"),
          submenu: heightChoices.map((c) => ({
            label: heightLabel(c),
            checked: current === c,
            onSelect: () => props.heights.set(channel(), c),
          })),
        },
        { label: t("wave.resetHeight"), onSelect: () => props.heights.reset(channel()) },
        { label: t("wave.resetAllHeights"), onSelect: () => props.heights.resetAll() },
      ],
      e.pagePosition,
    );
  };
  return (
    <View
      style={{ height: props.lane.height }}
      role="button"
      focusable
      accessibilityLabel={t("wave.traceHeader", { name: name() })}
      testID={`trace-header:${channel()}`}
      onPress={press}
      onKeyDown={(e) => {
        if (e.key === "Escape" && editing()) editing.set(false);
        else if (e.key === "Enter" && !editing() && visible()) editing.set(true);
      }}
      onContextMenu={menu}
      class="flex-row items-center gap-2 border-b border-border px-2 outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50"
    >
      <If when={visible()}>
        <ColorPicker
          label={t("wave.colorOf", { name: name() })}
          value={props.lane.color ?? ""}
          onChange={(color) => apply({ color })}
        />
        <If
          when={editing()}
          else={
            <Text class="truncate min-w-0 flex-1 text-xs text-foreground">
              {name()}
            </Text>
          }
        >
          <Input
            size="sm"
            class="min-w-0 flex-1"
            accessibilityLabel={t("wave.nameOf", { name: name() })}
            defaultValue={name()}
            inputRef={(node) => node.focus()}
            onSubmit={(e) => commit(e.value)}
            onBlur={() => editing.set(false)}
          />
        </If>
        <If when={config()}>
          {(c) => (
            <Text class="truncate text-xs text-muted-foreground">
              {t("wave.perDiv", { value: formatVdiv(c().vdivMv) })}
            </Text>
          )}
        </If>
        <If when={props.lane.kind === "logic"}>
          <TriggerToggles core={props.core} channel={channel()} name={name()} />
        </If>
      </If>
      <TraceBadge text={String(channel())} color={props.lane.color} testID={`trace-header:${channel()}:badge`} />
      <RowResizeHandle lane={props.lane} heights={props.heights} testID={`trace-header:${channel()}:resize`} style={{ bottom: -4 }} />
    </View>
  );
}
