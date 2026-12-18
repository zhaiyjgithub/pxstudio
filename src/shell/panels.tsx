// The panels of the dock: their ids, titles and where they start. The
// features fill `render`; a panel with none shows its placeholder until its
// feature lands (P5 order: capture options, trigger, measure, decoders,
// search, files, log).
import { type JSX } from "nsh";
import type { DockAreaLayout } from "../ui";
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from "../ui";
export type PanelPlacement = "center" | "right" | "bottom";
export interface PanelSpec {
  id: string;
  title: string;
  placement: PanelPlacement;
  /** The panel's content; the placeholder without it. */
  render?: () => JSX.Element;
}
export const panelSpecs: PanelSpec[] = [
  { id: "waveform", title: "Waveform", placement: "center" },
  { id: "device", title: "Device", placement: "right" },
  { id: "trigger", title: "Trigger", placement: "right" },
  { id: "measure", title: "Measure", placement: "right" },
  { id: "decoders", title: "Decoders", placement: "right" },
  { id: "search", title: "Search", placement: "right" },
  { id: "protocol", title: "Protocol", placement: "bottom" },
  { id: "log", title: "Log", placement: "bottom" },
];
export const panelIds = panelSpecs.map((p) => p.id);
export const titleOf = (id: string) => panelSpecs.find((p) => p.id === id)?.title ?? id;
const ids = (placement: PanelPlacement) => panelSpecs.filter((p) => p.placement === placement).map((p) => p.id);
/** The layout a first launch (and Reset Layout) shows: the waveform alone in the middle, the panels in a dock on the right, the lists in a closed dock below. */
export function defaultLayout(): DockAreaLayout {
  return {
    center: { type: "tabs", panels: ids("center") },
    right: { layout: { type: "tabs", panels: ids("right") }, size: 300, open: true },
    bottom: { layout: { type: "tabs", panels: ids("bottom") }, size: 220, open: false },
  };
}
export function Placeholder(props: { title: string }) {
  return (
    <Empty>
      <EmptyHeader>
        <EmptyTitle title={props.title} />
        <EmptyDescription description="Not available yet." />
      </EmptyHeader>
    </Empty>
  );
}
