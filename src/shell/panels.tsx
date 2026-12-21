// The app's panels: their ids, titles and where they live. The waveform is
// the dock's center; the lists (protocol, log) are tabs of the dock's
// bottom; the rest are sidebar panels, one shown at a time and chosen from
// the activity bar. The features fill `render`; a panel with none shows its
// placeholder until its feature lands.
import { type JSX } from "nsh";
import { keyOf, t } from "../i18n";
import type { Core } from "../store/core";
import { QuitGuard } from "../features/capture/QuitGuard";
import { DevicePanel } from "../features/capture/DevicePanel";
import { DecodersPanel } from "../features/decoder/DecodersPanel";
import { ProtocolPanel } from "../features/decoder/ProtocolPanel";
import { ScopePanel } from "../features/dso/ScopePanel";
import { FunctionPanel } from "../features/math/FunctionPanel";
import { LogPanel } from "../features/log/LogPanel";
import { MeasurePanel } from "../features/measure/MeasurePanel";
import { McpPanel } from "../features/mcp/McpPanel";
import { PostProcPanel } from "../features/postproc/PostProcPanel";
import { SearchPanel } from "../features/search/SearchPanel";
import { TriggerPanel } from "../features/trigger/TriggerPanel";
import { WaveformPanel } from "../features/waveform/WaveformPanel";
import type { DockAreaLayout, IconName } from "../ui";
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from "../ui";
export type PanelPlacement = "center" | "sidebar" | "bottom";
export interface PanelSpec {
  id: string;
  title: string;
  placement: PanelPlacement;
  /** Sidebar panels: the activity bar's icon. */
  icon?: IconName;
  /** The panel's content; the placeholder without it. */
  render?: (core: Core) => JSX.Element;
}
// The title is the text `panel.<id>`: it follows the language.
const spec = (s: Omit<PanelSpec, "title">): PanelSpec =>
  Object.defineProperty({ ...s }, "title", { get: () => t(keyOf(`panel.${s.id}`)), enumerable: true }) as PanelSpec;
export const panelSpecs: PanelSpec[] = [
  spec({
    id: "waveform",
    placement: "center",
    render: (core) => (
      // The quit and device-switch question has no host of its own yet (DESIGN.md, UI polish: pending).
      <>
        <WaveformPanel core={core} />
        <QuitGuard core={core} />
      </>
    ),
  }),
  spec({ id: "device", placement: "sidebar", icon: "cpu", render: (core) => <DevicePanel core={core} /> }),
  spec({ id: "trigger", placement: "sidebar", icon: "flag-triangle-right", render: (core) => <TriggerPanel core={core} /> }),
  spec({ id: "measure", placement: "sidebar", icon: "ruler", render: (core) => <MeasurePanel core={core} /> }),
  spec({ id: "decoders", placement: "sidebar", icon: "binary", render: (core) => <DecodersPanel core={core} /> }),
  spec({ id: "search", placement: "sidebar", icon: "search", render: (core) => <SearchPanel core={core} /> }),
  spec({ id: "scope", placement: "sidebar", icon: "activity", render: (core) => <ScopePanel core={core} /> }),
  spec({ id: "mcp", placement: "sidebar", icon: "plug", render: () => <McpPanel /> }),
  spec({ id: "postproc", placement: "sidebar", icon: "funnel", render: (core) => <PostProcPanel core={core} /> }),
  spec({ id: "function", placement: "sidebar", icon: "audio-waveform", render: (core) => <FunctionPanel core={core} /> }),
  spec({ id: "protocol", placement: "bottom", render: (core) => <ProtocolPanel core={core} /> }),
  spec({ id: "log", placement: "bottom", render: (core) => <LogPanel core={core} /> }),
];
export const specOf = (id: string) => panelSpecs.find((p) => p.id === id);
export const titleOf = (id: string) => specOf(id)?.title ?? id;
const ids = (placement: PanelPlacement) => panelSpecs.filter((p) => p.placement === placement).map((p) => p.id);
/** The sidebar's panels, in the activity bar's order. */
export const sidebarSpecs = panelSpecs.filter((p) => p.placement === "sidebar");
/** The dock's panels: the waveform and the lists. */
export const dockPanelIds = [...ids("center"), ...ids("bottom")];
/** The sidebar's width at first, in points, and its range. */
export const sidebarWidth = { initial: 320, min: 240, max: 560 } as const;
/** The dock a first launch (and Reset Layout) shows: the waveform, and the lists in a closed dock below. */
export function defaultLayout(): DockAreaLayout {
  return {
    center: { type: "tabs", panels: ids("center") },
    bottom: { layout: { type: "tabs", panels: ids("bottom") }, size: 220, open: false },
  };
}
export function Placeholder(props: { title: string }) {
  return (
    <Empty>
      <EmptyHeader>
        <EmptyTitle title={props.title} />
        <EmptyDescription description={t("panel.unavailable")} />
      </EmptyHeader>
    </Empty>
  );
}
