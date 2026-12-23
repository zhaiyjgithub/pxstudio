// The edge arrows over the waveform (PXTOOL's `EdgeNavButton`,
// `pv/view/viewport.cpp` `update_edge_nav_buttons` / `navigate_to_edge`):
// while the mouse is over a logic lane of a stopped capture, a "previous
// edge" arrow at the waveform's left and a "next edge" arrow at its right,
// level with the lane. A press moves the search marker to that channel's
// previous or next edge (either direction of change) and scrolls the view
// when the edge is outside or near its sides.
//
// A step starts from the search marker when there is one. Without one, Next
// finds the first edge from the view's left side and Previous the last one
// before its right side (PXTOOL looked past the sides instead, so in a fitted
// view both arrows were off until a search). The marker is the Search panel's
// hit, so the panel's Previous and Next carry on from an edge found here and
// the other way round.
import { computed, resource, View } from "nsh";
import type { Session, ViewState } from "pxstudio-core";
import { t } from "../../i18n";
import type { Core } from "../../store/core";
import { act } from "../../store/act";
import { IconButton } from "../../ui";
import type { WaveLane } from "../../waveform/lanes";
import { markSearchHit, searchHit } from "../search/state";

/** The arrows' size (24 points, as PXTOOL's) and their inset from the waveform's sides. */
const SIZE = 24;
const INSET = 6;
/** An edge this close to a side (a part of the width) scrolls the view, as in PXTOOL. */
const MARGIN = 0.1;

export interface EdgeNavPointer {
  x: number;
  y: number;
  dragging: boolean;
}

/** The pattern that finds either edge on `channel` alone. */
export const edgePattern = (channel: number) => `${"X".repeat(channel)}C`;

/** Where a step starts: strictly after `next` going forward, strictly before `prev` going back. */
export function edgeStarts(view: ViewState, marker: number | null): { prev: number; next: number } {
  if (marker !== null) return { prev: marker, next: marker };
  // `search` excludes where it starts: one sample out, so an edge right at a side counts.
  const left = Math.floor(view.offsetSamples) - 1;
  const right = Math.ceil(view.offsetSamples + view.width * view.samplesPerPixel) + 1;
  return { prev: Math.max(0, right), next: Math.max(0, left) };
}

/** The view's new left edge (pixels) to show `hit`, or `null` when it is well inside the view.
 * Going forward the edge lands a quarter in, going back three quarters in (PXTOOL's). */
export function edgeScroll(view: ViewState, hit: number, forward: boolean): number | null {
  const spp = view.samplesPerPixel;
  if (!(spp > 0) || !(view.width > 0)) return null;
  const x = (hit - view.offsetSamples) / spp;
  if (x >= view.width * MARGIN && x <= view.width * (1 - MARGIN)) return null;
  return Math.round(hit / spp - view.width * (forward ? 0.25 : 0.75));
}

export function EdgeNav(props: {
  core: Core;
  session: Session;
  lanes: WaveLane[];
  scrollY: number;
  /** The ruler's height: a lane scrolled under it has no arrows. */
  ruler: number;
  pointer: EdgeNavPointer | null;
}) {
  const core = props.core;
  const ready = () =>
    core.sampleConfig()?.workMode === "logic" && !core.running() && !!core.capture()?.haveData;

  // The logic lane under the pointer, where it is on screen.
  const lane = () => {
    const p = props.pointer;
    if (!p || !ready()) return null;
    for (const l of props.lanes) {
      if (l.kind !== "logic" || l.channel === undefined) continue;
      const top = l.y - props.scrollY;
      if (p.y >= top && p.y < top + l.height) {
        const y = Math.round(top + (l.height - SIZE) / 2);
        return y < props.ruler ? null : { channel: l.channel, y };
      }
    }
    return null;
  };

  // What to ask the core: the channel and where each step starts. A drag
  // keeps the last answer (the view moves every frame then).
  const query = computed((previous: string | null | undefined): string | null => {
    const l = lane();
    const view = core.viewState();
    if (!l || !view) return null;
    if (props.pointer?.dragging) return previous ?? null;
    const s = edgeStarts(view, searchHit(core));
    return `${l.channel}:${s.prev}:${s.next}`;
  });
  const found = resource(query, async (key) => {
    const [channel, prev, next] = key.split(":").map(Number) as [number, number, number];
    const pattern = edgePattern(channel);
    try {
      const [before, after] = await Promise.all([
        props.session.search(prev, false, pattern),
        props.session.search(next, true, pattern),
      ]);
      return { key, prev: before !== null, next: after !== null };
    } catch {
      return { key, prev: false, next: false };
    }
  });
  // An answer for another query is not shown as this one's.
  const has = (forward: boolean) => {
    const f = found();
    if (!f || f.key !== query()) return false;
    return forward ? f.next : f.prev;
  };

  const step = (channel: number, forward: boolean) =>
    act(
      (async () => {
        const view = core.viewState();
        if (!view) return;
        const s = edgeStarts(view, searchHit(core));
        const hit = await props.session.search(forward ? s.next : s.prev, forward, edgePattern(channel));
        if (hit === null) return;
        markSearchHit(core, hit);
        const now = core.viewState() ?? view;
        const offset = edgeScroll(now, hit, forward);
        if (offset !== null) await props.session.setScaleOffset(now.scale, offset);
      })(),
    );

  return (
    <If when={lane()}>
      {(l) => (
        <>
          <View style={{ position: "absolute", left: INSET, top: l().y }}>
            <IconButton
              icon="chevron-left"
              variant="outline"
              size="sm"
              label={t("wave.previousEdge", { channel: l().channel })}
              testID="edge-nav:previous"
              disabled={!has(false)}
              onPress={() => step(l().channel, false)}
            />
          </View>
          <View style={{ position: "absolute", right: INSET, top: l().y }}>
            <IconButton
              icon="chevron-right"
              variant="outline"
              size="sm"
              label={t("wave.nextEdge", { channel: l().channel })}
              testID="edge-nav:next"
              disabled={!has(true)}
              onPress={() => step(l().channel, true)}
            />
          </View>
        </>
      )}
    </If>
  );
}
