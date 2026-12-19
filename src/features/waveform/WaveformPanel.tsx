// The waveform in the dock's center: the `Waveform` view over the session,
// its lane layout from the traces and decoders, and its context menu.
import { Menu } from "nsh/desktop";
import { View } from "nsh";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
import { channelAt } from "../measure/format";
import { layoutLanes } from "../../waveform/lanes";
import { type WaveContextMenu, Waveform } from "../../waveform/Waveform";
import { wavePalette } from "../../ui";
export function WaveformPanel(props: { core: Core }) {
  const core = props.core;
  const lanes = () => layoutLanes(core.traces(), core.decoders());
  const contextMenu = (e: WaveContextMenu) => {
    const s = core.session();
    if (!s) return;
    const channel = channelAt(e.y, lanes());
    void Menu.popup(
      [
        { label: "Add Cursor Here", onSelect: () => void s.addCursor(e.sample) },
        e.cursor !== null && { label: "Remove Cursor", onSelect: () => void s.removeCursor(e.cursor!) },
        channel !== null && { label: "Measure Pulse Here", onSelect: () => act(s.setMeasurePoint(channel, e.sample)) },
        !!core.viewState()?.measurePoint && { label: "Clear Measure Point", onSelect: () => act(s.clearMeasurePoint()) },
        { type: "separator" },
        { label: "Zoom to Fit", onSelect: () => void s.zoomFit() },
      ],
      e.pagePosition,
    );
  };
  return (
    <View class="flex-1 bg-wave-bg">
      <If when={core.session()}>
        {(s) => (
          <Waveform
            class="flex-1"
            testID="waveform"
            session={s()}
            lanes={lanes()}
            palette={wavePalette()}
            onContextMenu={contextMenu}
          />
        )}
      </If>
    </View>
  );
}
