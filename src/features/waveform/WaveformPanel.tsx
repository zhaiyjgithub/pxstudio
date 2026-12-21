// The waveform in the dock's center: the `Waveform` view over the session,
// its lane layout from the traces and decoders, and its context menu.
import { Menu } from "nsh/desktop";
import { signal, View } from "nsh";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
import { t } from "../../i18n";
import { activeCursor, cursorRegion, zoomRegion } from "../measure/cursors";
import { createSearchState } from "../search/state";
import { defaultLaneSizes, layoutLanes } from "../../waveform/lanes";
import { channelHeights, rowHeights } from "../../waveform/rows";
import { TraceHeaders } from "../../waveform/TraceHeaders";
import { type WaveContextMenu, Waveform } from "../../waveform/Waveform";
import { WaveScrollBar, wavePalette } from "../../ui";
export function WaveformPanel(props: { core: Core }) {
  const core = props.core;
  // The lanes' area (the ruler and the lanes, without the scroll bar below).
  const viewHeight = signal(0);
  // The whole panel: the spectrum takes 40% of it (160 points at least).
  const panelHeight = signal(0);
  const spectrumHeight = () => Math.max(160, Math.round(panelHeight() * 0.4));
  const scrollTop = signal(0);
  const lanes = () => {
    const traces = core.traces();
    const decoders = core.decoders();
    const fn = core.functions();
    const mathLane = !!fn?.math.enabled && !fn.xy.enabled;
    const heights = channelHeights(traces, decoders, rowHeights.choices(), viewHeight(), defaultLaneSizes, mathLane);
    return layoutLanes(traces, decoders, defaultLaneSizes, heights, fn, core.channelConfigs());
  };
  const search = createSearchState(core);
  // The search hit to mark. The Search panel's own state is not reactive to
  // others (DESIGN.md, UI polish), so this reads `kept` anew when a search ends or the
  // device and capture change.
  const marker = () => {
    search.busy();
    return createSearchState(core).answers().current;
  };
  const ruler = defaultLaneSizes.top;
  // The lanes' end, and how far they scroll: nothing while they fit.
  const laneEnd = () => lanes().reduce((end, l) => Math.max(end, l.y + l.height), ruler);
  const maxScrollY = () => Math.max(0, laneEnd() - viewHeight());
  const scrollY = () => Math.min(scrollTop(), maxScrollY());
  const scrollBy = (dy: number) => scrollTop.set(Math.min(maxScrollY(), Math.max(0, scrollY() + dy)));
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
        { label: t("wave.addCursorHere"), onSelect: () => void s.addCursor(e.sample) },
        e.cursor !== null && { label: t("wave.removeCursor"), onSelect: () => void s.removeCursor(e.cursor!) },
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
                onScrollY={scrollBy}
                onContextMenu={contextMenu}
                onCursorPick={(key) => activeCursor.set(key)}
              />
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
              <View class="w-40 shrink-0" />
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
