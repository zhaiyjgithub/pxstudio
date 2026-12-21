// The Protocol panel (bottom dock): the chosen decoder's annotations in a
// virtualized table, paged from Rust. A selected row shows its samples in
// the waveform.
import { effect, signal, Text, untracked, View } from "nsh";
import type { Annotation, DecoderState } from "pxstudio-core";
import {
  DataTable,
  type DataTableColumn,
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
  Select,
} from "../../ui";
import { t } from "../../i18n";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
import { ProtocolExport } from "./ProtocolExport";
import { listedDecoder } from "./selection";
import { formatSample, formatTime, plain, total } from "./spec";
const ALL = "all";
/** Rows fetched around the visible ones, and how many more than visible. */
const PAGE = 200;
const LEAD = 50;
interface Line {
  start: string;
  length: string;
  row: string;
  text: string;
}
const columns = (): DataTableColumn[] => [
  { key: "start", title: t("protocol.start"), width: 110, align: "end" },
  { key: "length", title: t("protocol.length"), width: 90, align: "end" },
  { key: "row", title: t("protocol.row"), width: 120 },
  { key: "text", title: t("protocol.annotation"), width: 320, grow: 1 },
];
interface Page {
  key: string;
  start: number;
  items: Annotation[];
}
export function ProtocolPanel(props: { core: Core }) {
  const core = props.core;
  const decoder = (): DecoderState | undefined =>
    core.decoders().find((d) => d.instanceId === listedDecoder()) ?? core.decoders()[0];
  // The annotation row shown: the user's choice for this decoder, else the first row that has annotations.
  const choice = signal<{ id: string; row: string } | null>(null);
  const row = (): string => {
    const d = decoder();
    if (!d) return ALL;
    const c = choice();
    if (c && c.id === d.instanceId && (c.row === ALL || d.rows.some((r) => String(r.index) === c.row))) return c.row;
    const first = d.rows.find((r) => r.count > 0);
    return first ? String(first.index) : ALL;
  };
  const count = () => {
    const d = decoder();
    if (!d) return 0;
    return row() === ALL ? total(d.rows) : (d.rows.find((r) => String(r.index) === row())?.count ?? 0);
  };
  const key = () => `${decoder()?.instanceId ?? ""}:${row()}`;
  const page = signal<Page>({ key: "", start: 0, items: [] });
  const visible = { start: 0, end: 30 };
  let loading = false;
  let again = false;
  const load = async () => {
    const d = decoder();
    const session = core.session();
    if (!d || !session) return;
    if (loading) {
      again = true;
      return;
    }
    loading = true;
    try {
      do {
        again = false;
        const wanted = key();
        const first = Math.max(0, visible.start - LEAD);
        const result = await session.annotations({
          instanceId: d.instanceId,
          row: row() === ALL ? null : Number(row()),
          offset: first,
          limit: PAGE,
        });
        if (wanted === key()) page.set({ key: wanted, start: first, items: result.items });
      } while (again);
    } catch {
      // The decoder went away between the request and the answer; the next state change reloads.
    } finally {
      loading = false;
    }
  };
  // Reload when the list's source or its size changes (annotations arrive while decoding).
  effect(() => {
    key();
    count();
    untracked(() => void load());
  });
  const rate = () => core.capture()?.sampleRate ?? 0;
  const lines = (): Line[] => {
    const d = decoder();
    const p = page();
    if (!d || p.key !== key()) return [];
    return p.items.map((a) => ({
      start: formatSample(a.start, rate()),
      length: rate() > 0 ? formatTime((a.end - a.start) / rate()) : String(a.end - a.start),
      row: plain(d.rows.find((r) => r.index === a.row)?.title ?? String(a.row)),
      text: a.texts[0] ?? "",
    }));
  };
  const show = (index: number) => {
    const p = page();
    const a = p.items[index - p.start];
    if (!a) return;
    const pad = Math.max((a.end - a.start) * 0.25, 4);
    act(core.session()?.showRegion(Math.max(0, a.start - pad), a.end + pad));
  };
  return (
    <View class="flex-1 bg-background" testID="protocol-list">
      <If
        when={decoder()}
        else={
          <Empty>
            <EmptyHeader>
              <EmptyTitle title={t("decoder.none")} />
              <EmptyDescription description={t("protocol.noneHelp")} />
            </EmptyHeader>
          </Empty>
        }
      >
        {(d) => (
          <View class="flex-1">
            <View class="shrink-0 flex-row items-center gap-2 px-3 py-2">
              <If
                when={core.decoders().length > 1}
                else={<Text class="text-sm font-medium">{plain(d().name)}</Text>}
              >
                <Select
                  accessibilityLabel={t("protocol.decoder")}
                  testID="protocol:decoder"
                  class="w-48"
                  items={core.decoders().map((x) => ({ value: x.instanceId, title: plain(x.name) }))}
                  value={d().instanceId}
                  onValueChange={({ value }) => value && listedDecoder.set(value)}
                />
              </If>
              <Select
                accessibilityLabel={t("protocol.annotationRow")}
                testID="protocol:row"
                class="w-56"
                items={[
                  { value: ALL, title: t("protocol.allRows") },
                  ...d().rows.map((r) => ({ value: String(r.index), title: `${plain(r.title)} (${r.count})` })),
                ]}
                value={row()}
                onValueChange={({ value }) => value && choice.set({ id: d().instanceId, row: value })}
              />
              <Text class="flex-1 text-right text-xs tabular-nums text-muted-foreground" testID="protocol:count">
                {d().running ? t("protocol.countDecoding", { count: count() }) : t("protocol.count", { count: count() })}
              </Text>
              <ProtocolExport core={core} decoder={d()} preferredRow={row() === ALL ? null : Number(row())} />
            </View>
            <View class="flex-1 px-3 pb-3">
              <DataTable<Line>
                accessibilityLabel={t("protocol.annotations")}
                class="flex-1"
                columns={columns()}
                data={lines()}
                dataStart={page().start}
                rowCount={count()}
                columnSelectable={false}
                emptyText={d().missingChannels ? t("protocol.missingChannel") : t("protocol.noAnnotations")}
                onVisibleRowsChange={({ range }) => {
                  visible.start = range.start;
                  visible.end = range.end;
                  const p = page();
                  if (p.key !== key() || range.start < p.start || range.end > p.start + p.items.length) void load();
                }}
                onSelectionChange={({ selection }) => {
                  if (selection?.row != null) show(selection.row);
                }}
              />
            </View>
          </View>
        )}
      </If>
    </View>
  );
}
