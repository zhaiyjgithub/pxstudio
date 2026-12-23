// ProtocolPanel alone in a window, over a stand-in core: two decoders with six annotations each, the first with
// numeric ones (so it has a number format), and every call the panel makes written out as text. Not part of the app.
import { mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import type { Annotation, AnnotationQuery, AnnotationSearchQuery, DecoderState } from "pxstudio-core";
import type { Core } from "../../../store/core";
import { ProtocolPanel } from "../ProtocolPanel";
const state = (instanceId: string, name: string, numeric: boolean): DecoderState => ({
  instanceId,
  decoderId: "fake",
  name,
  running: false,
  progress: 1,
  error: null,
  outOfMemory: false,
  missingChannels: false,
  channels: {},
  options: {},
  rows: [
    { index: 0, title: "data", count: 4 },
    { index: 1, title: "frames", count: 2 },
  ],
  stack: [],
  shown: true,
  lanes: [
    { index: 0, layer: 0, title: "data", shown: true, count: 4 },
    { index: 1, layer: 0, title: "frames", shown: true, count: 2 },
  ],
  range: null,
  format: "hex",
  numeric,
});
const decoders = signal<DecoderState[]>([state("a", "Alpha", true), state("b", "Beta", false)]);
const calls = signal<string[]>([]);
const record = (line: string) => calls.set([...calls(), line]);
const number = (format: string, value: number) =>
  format === "bin" ? value.toString(2).padStart(8, "0") : format === "dec" ? String(value) : value.toString(16).toUpperCase();
// In time order: rows 0 and 1 interleave.
const all = (format: string): Annotation[] => [
  { row: 0, start: 100, end: 200, annClass: 0, texts: [`Data ${number(format, 0x41)}`] },
  { row: 1, start: 150, end: 450, annClass: 1, texts: ["Frame one"] },
  { row: 0, start: 300, end: 400, annClass: 0, texts: [`Data ${number(format, 0x42)}`] },
  { row: 0, start: 500, end: 600, annClass: 0, texts: ["Stop"] },
  { row: 1, start: 550, end: 800, annClass: 1, texts: ["Frame two"] },
  { row: 0, start: 700, end: 750, annClass: 0, texts: [`Data ${number(format, 0x43)}`] },
];
const formatOf = (id: string) => decoders().find((d) => d.instanceId === id)?.format ?? "hex";
const session = {
  annotations: async (q: AnnotationQuery) => {
    record(`annotations ${q.instanceId} row=${q.row ?? "all"} order=${q.order ?? "default"}`);
    const everything = all(formatOf(q.instanceId));
    const rows = q.row === null || q.row === undefined ? everything : everything.filter((a) => a.row === q.row);
    return { total: rows.length, items: rows.slice(q.offset ?? 0, (q.offset ?? 0) + (q.limit ?? 1000)) };
  },
  searchAnnotations: async (q: AnnotationSearchQuery) => {
    record(`search ${q.instanceId} "${q.keyword}" row=${q.row ?? "all"}`);
    const everything = all(formatOf(q.instanceId));
    const rows = q.row === null || q.row === undefined ? everything : everything.filter((a) => a.row === q.row);
    const hits = rows.map((a, position) => ({ a, position })).filter(({ a }) => a.texts.some((t) => t.toLowerCase().includes(q.keyword.toLowerCase())));
    return { count: hits.length, items: hits.map((h) => h.a), positions: hits.map((h) => h.position), truncated: false };
  },
  setAnnotationFormat: async (id: string, format: string) => {
    record(`format ${id} ${format}`);
    decoders.set(decoders().map((d) => (d.instanceId === id ? { ...d, format } : d)));
  },
  showRegion: async (start: number, end: number) => {
    record(`show ${Math.round(start)}-${Math.round(end)}`);
  },
};
const core = {
  decoders: () => decoders(),
  session: () => session,
  capture: () => undefined,
  viewState: () => undefined,
  activeSessionId: () => undefined,
  sessions: () => [],
  device: () => null,
  running: () => false,
} as unknown as Core;
function Fixture() {
  return (
    <View class="flex-1 bg-background text-foreground">
      <ProtocolPanel core={core} />
      <Text class="shrink-0 px-3 py-1 text-xs text-foreground">{`Calls: ${calls().join(" | ")}`}</Text>
    </View>
  );
}
mount(() => <Window id="main">{Fixture}</Window>);
