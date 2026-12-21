// The trace headers: a column beside the waveform with one row per lane, at
// the lane's y and height (both from `layoutLanes`, so they line up). A
// channel's row shows its trace color (a picker), its name (renamed with a
// double click or Enter) and, on oscilloscope and analog lanes, the V/div the
// device uses. A decode lane's row shows the decoder row's title. The row's
// context menu sets the lane's height. When the lanes are taller than the
// view the rows scroll with them (`scrollY`), under the fixed ruler space. Names and colors are the session's
// (`Session.setTrace`); the heights are view preferences (`rows.ts`).
import { signal, Text, View } from "nsh";
import { Menu } from "nsh/desktop";
import type { PressEvent } from "nsh";
import { act } from "../store/act";
import type { Core } from "../store/core";
import { formatVdiv } from "../features/dso/format";
import { t } from "../i18n";
import { ColorPicker, Input } from "../ui";
import type { WaveLane } from "./lanes";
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

export function TraceHeaders(props: TraceHeadersProps) {
  return (
    <View
      accessibilityLabel={t("wave.traceHeaders")}
      role="group"
      class={`w-40 shrink-0 border-e border-border bg-background ${props.class ?? ""}`}
    >
      <View style={{ height: props.ruler }} class="border-b border-border" />
      <View class="flex-1 overflow-hidden">
        <View style={{ marginTop: -(props.scrollY ?? 0) }}>
          <Each of={props.lanes} key={(l) => laneKey(l)}>
            {(lane) =>
              lane().kind === "decode" ? (
                <DecodeHeader lane={lane()} />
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
      <Text class="truncate min-w-0 flex-1 text-xs text-foreground">{props.lane.label}</Text>
      <If when={op()}>{(o) => <Text class="text-xs text-muted-foreground">{mathSymbols[o()]}</Text>}</If>
    </View>
  );
}

function DecodeHeader(props: { lane: WaveLane }) {
  return (
    <View
      style={{ height: props.lane.height }}
      accessibilityLabel={t("wave.traceHeader", { name: props.lane.label })}
      class="justify-center border-b border-border px-2"
    >
      <Text class="truncate text-xs text-muted-foreground">
        {props.lane.label}
      </Text>
    </View>
  );
}

function ChannelHeader(props: TraceHeadersProps & { lane: WaveLane }) {
  const editing = signal(false);
  const channel = () => props.lane.channel!;
  const name = () => props.lane.label;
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
    // A double click; Enter and Space report 0 clicks.
    if (e.clickCount === 2 || e.clickCount === 0) editing.set(true);
  };
  const menu = (e: { pagePosition: { x: number; y: number } }) => {
    const current = props.heights.choiceOf(channel());
    void Menu.popup(
      [
        { label: t("wave.rename"), onSelect: () => editing.set(true) },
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
        else if (e.key === "Enter" && !editing()) editing.set(true);
      }}
      onContextMenu={menu}
      class="flex-row items-center gap-2 border-b border-border px-2 outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50"
    >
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
    </View>
  );
}
