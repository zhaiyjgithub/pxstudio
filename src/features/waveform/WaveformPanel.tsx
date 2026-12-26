// The waveform in the dock's center: the `Waveform` view over the session,
// its lane layout from the traces and decoders, and its context menu.
import { Menu } from "nsh/desktop";
import { effect, signal, untracked, View } from "nsh";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
import { t } from "../../i18n";
import { cursorRegion, selectCursor, selectYCursor, zoomRegion } from "../measure/cursors";
import { hoverMeasureEnabled, timeOriginOf } from "../measure/state";
import { markedAnnotation, revealLane } from "../decoder/selection";
import { searchHit } from "../search/state";
import { defaultLaneSizes, layoutLanes } from "../../waveform/lanes";
import { HANDLE, RowResizeHandle } from "../../waveform/RowResizeHandle";
import { channelHeights, rowHeights } from "../../waveform/rows";
import { headerColumnWidth, TraceHeaders } from "../../waveform/TraceHeaders";
import { type WaveContextMenu, Waveform } from "../../waveform/Waveform";
import { WaveScrollBar, wavePalette } from "../../ui";
import { EdgeNav, type EdgeNavPointer } from "./EdgeNav";
import { createPulseHover } from "./PulseHover";
export function WaveformPanel(props: { core: Core }) {
  const core = props.core;
  // The lanes' area (the ruler and the lanes, without the scroll bar below).
  const viewHeight = signal(0);
  // The whole panel: the spectrum takes 40% of it (160 points at least).
  const panelHeight = signal(0);
  const spectrumHeight = () => Math.max(160, Math.round(panelHeight() * 0.4));
  const scrollTop = signal(0);
  // The mouse over the waveform: the edge arrows follow the lane under it.
  const pointer = signal<EdgeNavPointer | null>(null);
  const lanes = () => {
    const traces = core.traces();
    const decoders = core.decoders();
    const fn = core.functions();
    const mathLane = !!fn?.math.enabled && !fn.xy.enabled;
    const heights = channelHeights(traces, decoders, rowHeights.choices(), viewHeight(), defaultLaneSizes, mathLane);
    return layoutLanes(traces, decoders, defaultLaneSizes, heights, fn, core.channelConfigs());
  };
  // The search hit to mark: it follows the Search panel at once (Clear, a new pattern).
  const marker = () => searchHit(core);
  const ruler = defaultLaneSizes.top;
  // The lanes' end, and how far they scroll: nothing while they fit.
  const laneEnd = () => lanes().reduce((end, l) => Math.max(end, l.y + l.height), ruler);
  const maxScrollY = () => Math.max(0, laneEnd() - viewHeight());
  const scrollY = () => Math.min(scrollTop(), maxScrollY());
  const scrollBy = (dy: number) => scrollTop.set(Math.min(maxScrollY(), Math.max(0, scrollY() + dy)));
  // The protocol list picked an annotation: scroll the lanes until its decode lane is in view.
  effect(() => {
    const want = revealLane();
    if (!want) return;
    untracked(() => {
      const lane = lanes().find((l) => l.kind === "decode" && l.decoder === want.decoder && l.row === want.row);
      if (!lane) return;
      const top = scrollY();
      if (lane.y < top + ruler) scrollTop.set(Math.max(0, Math.min(maxScrollY(), lane.y - ruler)));
      else if (lane.y + lane.height > top + viewHeight()) scrollTop.set(Math.min(maxScrollY(), lane.y + lane.height - viewHeight()));
    });
  });
  // The pulse under the mouse over a logic lane: arrows and a reading card (PXTOOL's hover measure).
  const hover = createPulseHover({
    core,
    session: () => core.session()!,
    lanes,
    scrollY,
    ruler,
    height: viewHeight,
    pointer,
  });
  // The horizontal bar: the capture at this zoom is `width * maxScale / scale`
  // pixels wide, the view `width` of it starting at `offset`.
  const hBar = () => {
    const v = core.viewState();
    if (!v || v.scale <= 0) return null;
    return { content: (v.width * v.maxScale) / v.scale, view: v.width, offset: v.offset, scale: v.scale };
  };
  const contextMenu = (e: WaveContextMenu) => {
    const s = core.session();
    if (!s) return;
    void Menu.popup(
      [
        { label: t("wave.addXCursor"), onSelect: () => void s.addCursor(e.sample) },
        // Only over an analog or oscilloscope lane that has a value axis: the pointer's y is a voltage there.
        e.channel !== null &&
          e.volts !== null && { label: t("wave.addYCursor"), onSelect: () => act(s.addYCursor(e.channel!, e.volts!).then((key) => selectYCursor(key))) },
        e.cursor !== null && { label: t("wave.removeXCursor"), onSelect: () => void s.removeCursor(e.cursor!) },
        e.yCursor !== null && { label: t("wave.removeYCursor"), onSelect: () => void s.removeYCursor(e.yCursor!) },
        !!core.viewState()?.measurePoint && { label: t("wave.clearMeasurePoint"), onSelect: () => act(s.clearMeasurePoint()) },
        { type: "separator" },
        { label: t("wave.zoomRegion"), disabled: cursorRegion(core) === null, onSelect: () => zoomRegion(core) },
        { label: t("wave.zoomFit"), onSelect: () => void s.zoomFit() },
      ],
      e.pagePosition,
    );
  };
  return (
    <View class="flex-1 bg-wave-bg" onLayout={(e) => panelHeight.set(e.bounds.size.height)}>
      <If when={core.session()}>
        {(s) => (
          <If
            when={core.functions()?.xy.enabled}
            else={
          <>
            <View class="flex-1 flex-row" onLayout={(e) => viewHeight.set(e.bounds.size.height)}>
              <TraceHeaders core={core} lanes={lanes()} heights={rowHeights} ruler={ruler} scrollY={scrollY()} />
              <Waveform
                class="flex-1"
                testID="waveform"
                session={s()}
                lanes={lanes()}
                palette={wavePalette()}
                scrollY={scrollY()}
                marker={marker()}
                timeOrigin={timeOriginOf(core)}
                onScrollY={scrollBy}
                onContextMenu={contextMenu}
                onCursorPick={(key) => selectCursor(key)}
                onYCursorPick={(key) => selectYCursor(key)}
                onPointer={(p) => pointer.set(p)}
                pulse={hover.pulse()}
                hoverMeasure={hoverMeasureEnabled() && !core.running() && !!core.capture()?.haveData}
                annMark={markedAnnotation()}
              >
                <EdgeNav core={core} session={s()} lanes={lanes()} scrollY={scrollY()} ruler={ruler} pointer={pointer()} />
                <hover.Card />
                <Each of={lanes().filter((l) => l.channel !== undefined && (l.kind === "logic" || l.kind === "analog" || l.kind === "dso"))} key={(l) => l.channel!}>
                  {(lane) => (
                    <RowResizeHandle
                      lane={lane()}
                      heights={rowHeights}
                      testID={`lane-resize:${lane().channel}`}
                      style={{ top: lane().y + lane().height - scrollY() - HANDLE / 2 }}
                    />
                  )}
                </Each>
              </Waveform>
              <View class="shrink-0">
                <View style={{ height: ruler }} />
                <WaveScrollBar
                  orientation="vertical"
                  label={t("wave.lanesScrollBar")}
                  testID="lanes-scroll"
                  class="flex-1"
                  contentSize={Math.max(1, laneEnd() - ruler)}
                  viewSize={Math.max(1, viewHeight() - ruler)}
                  offset={scrollY()}
                  onScroll={(y) => scrollTop.set(y)}
                />
              </View>
            </View>
            <View class="flex-row">
              <View class="shrink-0" style={{ width: headerColumnWidth(core, lanes()) }} />
              <If when={hBar()}>
                {(b) => (
                  <WaveScrollBar
                    orientation="horizontal"
                    label={t("wave.waveScrollBar")}
                    testID="wave-scroll"
                    class="flex-1"
                    contentSize={b().content}
                    viewSize={b().view}
                    offset={b().offset}
                    onScroll={(x) => act(s().setScaleOffset(b().scale, x))}
                  />
                )}
              </If>
              <View class="w-3 shrink-0" />
            </View>
            <If when={core.functions()?.fft.enabled}>
              <View style={{ height: spectrumHeight() }} class="shrink-0 border-t border-border">
                <Waveform
                  class="flex-1"
                  testID="spectrum"
                  accessibilityLabel={t("wave.spectrum")}
                  view="spectrum"
                  session={s()}
                  lanes={[]}
                  palette={wavePalette()}
                />
              </View>
            </If>
          </>
            }
          >
            <Waveform class="flex-1" testID="xy" accessibilityLabel={t("wave.xyPlot")} view="xy" session={s()} lanes={[]} palette={wavePalette()} />
          </If>
        )}
      </If>
    </View>
  );
}
