// The hover pulse measure (PXTOOL `Viewport::measure` / `paintMeasure`):
// while the mouse rests over a logic lane of a stopped capture, the pulse
// under it is measured (`Session.pulseAt`). The renderer draws arrows along
// the lane's middle from the edge before the pointer to the next edge and on
// to the one after, and a card beside the pointer reads the width, period,
// frequency and duty.
//
// PXTOOL drew the card on the canvas in light blue with orange text; here it
// is a popover-styled card from the theme tokens (DESIGN.md). It takes no
// pointer input, so the waveform under it keeps its wheel, drag and menu.
import { computed, type JSX, resource, Text, View } from "nsh";
import type { Measurement, MeasurementKind, Pulse, Session } from "pxstudio-core";
import { t } from "../../i18n";
import type { Core } from "../../store/core";
import type { WaveLane } from "../../waveform/lanes";
import type { WavePulse } from "../../waveform/Waveform";
import { pulseRows } from "../measure/format";
import { hoverMeasureEnabled } from "../measure/state";
import type { EdgeNavPointer } from "./EdgeNav";

/** How far the card sits from the pointer, and its size for keeping it inside the waveform (points). */
const GAP = 12;
const CARD_WIDTH = 176;
const CARD_HEIGHT = 92;

/** The pulse's four readings as the Measure panel's rows. */
export function pulseMeasurements(p: Pulse): Measurement[] {
  const m = (kind: MeasurementKind, value: number, unit: string, valid: boolean): Measurement => ({ kind, value, unit, valid });
  return [
    m("width", p.width, "s", true),
    m("period", p.period, "s", p.periodValid),
    m("frequency", p.frequency, "Hz", p.periodValid),
    m("duty", p.duty, "%", p.periodValid),
  ];
}

/** Where the card goes: right of and below the pointer, flipped to the other side where it would leave the view. */
export function cardPosition(x: number, y: number, width: number, height: number): { left: number; top: number } {
  const left = x + GAP + CARD_WIDTH > width ? Math.max(0, x - GAP - CARD_WIDTH) : x + GAP;
  const top = y + GAP + CARD_HEIGHT > height ? Math.max(0, y - GAP - CARD_HEIGHT) : y + GAP;
  return { left, top };
}

export interface PulseHover {
  /** What the renderer draws (`Waveform`'s `pulse`). */
  pulse: () => WavePulse | null;
  /** The card over the waveform. */
  Card: () => JSX.Element;
}

export function createPulseHover(props: {
  core: Core;
  session: () => Session;
  lanes: () => WaveLane[];
  scrollY: () => number;
  /** The ruler's height: a lane scrolled under it is not measured. */
  ruler: number;
  /** The lanes' area height (points). */
  height: () => number;
  pointer: () => EdgeNavPointer | null;
}): PulseHover {
  const core = props.core;
  const ready = () =>
    hoverMeasureEnabled() && core.sampleConfig()?.workMode === "logic" && !core.running() && !!core.capture()?.haveData;

  // The logic lane and the sample under the pointer; none while dragging.
  const query = computed((): string | null => {
    const p = props.pointer();
    const view = core.viewState();
    if (!p || p.dragging || !view || !ready() || p.y < props.ruler) return null;
    for (const l of props.lanes()) {
      if (l.kind !== "logic" || l.channel === undefined) continue;
      const top = l.y - props.scrollY();
      if (p.y >= top && p.y < top + l.height) {
        const sample = Math.floor(view.offsetSamples + p.x * view.samplesPerPixel);
        return sample < 0 ? null : `${l.channel}:${sample}:${l.y + l.height / 2}`;
      }
    }
    return null;
  });
  const measured = resource(query, async (key) => {
    const [channel, sample, y] = key.split(":").map(Number) as [number, number, number];
    try {
      const pulse = await props.session().pulseAt(channel, sample);
      return { key, channel, y, pulse };
    } catch {
      return null;
    }
  });
  // An answer for an older query is not shown as this one's.
  const current = () => {
    const m = measured();
    return m && m.key === query() && m.pulse.valid ? m : null;
  };

  const pulse = (): WavePulse | null => {
    const m = current();
    if (!m) return null;
    return { y: m.y, start: m.pulse.start, mid: m.pulse.mid, end: m.pulse.periodValid ? m.pulse.end : undefined };
  };

  const Card = () => (
    <If when={current()}>
      {(m) => {
        const at = () => {
          const p = props.pointer();
          return cardPosition(p?.x ?? 0, p?.y ?? 0, core.viewState()?.width ?? 0, props.height());
        };
        return (
          <View
            testID="pulse-card"
            accessibilityLabel={t("wave.pulse", { channel: m().channel })}
            style={{ position: "absolute", left: at().left, top: at().top, width: CARD_WIDTH }}
            class="pointer-events-none gap-0.5 rounded-md border border-border bg-popover px-3 py-2 shadow-md"
          >
            <Each of={pulseRows(pulseMeasurements(m().pulse))} key={(r) => r.kind}>
              {(r) => (
                <View class="flex-row items-center justify-between gap-3">
                  <Text class="text-xs text-muted-foreground">{r().label}</Text>
                  <Text testID={`pulse-card:${r().kind}`} class="text-xs tabular-nums text-popover-foreground">
                    {r().text}
                  </Text>
                </View>
              )}
            </Each>
          </View>
        );
      }}
    </If>
  );

  return { pulse, Card };
}
