// The waveform in the dock's center: the `Waveform` view over the session,
// its lane layout from the traces and decoders, and its context menu.
import { Menu } from "nsh/desktop";
import { signal, View } from "nsh";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
import { activeCursor } from "../measure/cursors";
import { defaultLaneSizes, layoutLanes } from "../../waveform/lanes";
import { channelHeights, rowHeights } from "../../waveform/rows";
import { TraceHeaders } from "../../waveform/TraceHeaders";
import { type WaveContextMenu, Waveform } from "../../waveform/Waveform";
import { wavePalette } from "../../ui";
export function WaveformPanel(props: { core: Core }) {
  const core = props.core;
  const viewHeight = signal(0);
  const lanes = () => {
    const traces = core.traces();
    const decoders = core.decoders();
    const heights = channelHeights(traces, decoders, rowHeights.choices(), viewHeight());
    return layoutLanes(traces, decoders, defaultLaneSizes, heights);
  };
  const contextMenu = (e: WaveContextMenu) => {
    const s = core.session();
    if (!s) return;
    void Menu.popup(
      [
        { label: "Add Cursor Here", onSelect: () => void s.addCursor(e.sample) },
        e.cursor !== null && { label: "Remove Cursor", onSelect: () => void s.removeCursor(e.cursor!) },
        !!core.viewState()?.measurePoint && { label: "Clear Measure Point", onSelect: () => act(s.clearMeasurePoint()) },
        { type: "separator" },
        { label: "Zoom to Fit", onSelect: () => void s.zoomFit() },
      ],
      e.pagePosition,
    );
  };
  return (
    <View class="flex-1 bg-wave-bg" onLayout={(e) => viewHeight.set(e.bounds.size.height)}>
      <If when={core.session()}>
        {(s) => (
          <View class="flex-1 flex-row">
            <TraceHeaders core={core} lanes={lanes()} heights={rowHeights} ruler={defaultLaneSizes.top} />
            <Waveform
              class="flex-1"
              testID="waveform"
              session={s()}
              lanes={lanes()}
              palette={wavePalette()}
              onContextMenu={contextMenu}
              onCursorPick={(key) => activeCursor.set(key)}
            />
          </View>
        )}
      </If>
    </View>
  );
}
