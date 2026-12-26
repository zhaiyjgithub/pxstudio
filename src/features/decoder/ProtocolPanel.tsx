// The Protocol panel (bottom dock): the chosen decoder's annotations in a
// virtualized table, paged from Rust. A selected row shows its samples in
// the waveform.
import { cleanup, effect, keymap, signal, Text, untracked, View } from "nsh";
import type { Annotation, AnnotationSearchResult, DecoderState } from "pxstudio-core";
import {
  DataTable,
  type DataTableColumn,
  type DataTableRef,
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
  IconButton,
  Input,
  Select,
} from "../../ui";
import { t } from "../../i18n";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
import { ProtocolExport } from "./ProtocolExport";
import { markSearchHit } from "../search/state";
import { annotationKeyword, listedDecoder, markedAnnotation, revealLane } from "./selection";
import { formatSample, formatTime, plain, total } from "./spec";
const ALL = "all";
/** The formats `DecoderState.format` takes, with the text each shows as. */
const formats = () => [
  { value: "hex", title: t("protocol.formatHex") },
  { value: "dec", title: t("protocol.formatDec") },
  { value: "oct", title: t("protocol.formatOct") },
  { value: "bin", title: t("protocol.formatBin") },
  { value: "ascii", title: t("protocol.formatAscii") },
];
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
  // What changes the list's text or size without changing its source: the number format and the decode range.
  const stamp = () => {
    const d = decoder();
    return `${d?.format ?? ""}:${d?.range?.start ?? ""}:${d?.range?.end ?? ""}`;
  };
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
          // All rows read in time; one row as the decoder wrote it.
          order: row() === ALL ? "time" : "row",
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
    stamp();
    untracked(() => void load());
  });
  // ---- keyword search ----
  const found = signal<AnnotationSearchResult | null>(null);
  const at = signal(-1);
  let searching = 0;
  // The matches of the keyword in what the list shows; again as annotations arrive (once decoding is done).
  effect(() => {
    const keyword = annotationKeyword();
    // Primitives only: the decoder's state is a new object at every update, and a search is not run for those.
    const instanceId = decoder()?.instanceId;
    const running = decoder()?.running ?? false;
    key();
    count();
    stamp();
    const rowNow = row();
    if (!keyword || instanceId === undefined) {
      untracked(() => {
        found.set(null);
        at.set(-1);
      });
      return;
    }
    if (running) return;
    untracked(() => {
      const session = core.session();
      if (!session) return;
      const ticket = ++searching;
      void session
        .searchAnnotations({ instanceId, keyword, row: rowNow === ALL ? null : Number(rowNow) })
        .then((result) => {
          if (ticket !== searching) return;
          found.set(result);
          at.set(-1);
        })
        .catch(() => {
          if (ticket === searching) found.set(null);
        });
    });
  });
  // The list shows another decoder: the keyword goes.
  let shown: string | undefined;
  effect(() => {
    const id = decoder()?.instanceId;
    if (shown !== undefined && id !== shown)
      untracked(() => {
        annotationKeyword.set("");
        markedAnnotation.set(null);
      });
    shown = id;
  });
  let table: DataTableRef | undefined;
  const matchCount = () => found()?.count ?? 0;
  // The match n steps on from the current one, wrapping round; it is selected in the list and shown in the waveform.
  const step = (by: 1 | -1) => {
    const result = found();
    if (!result || result.items.length === 0) return;
    const n = result.items.length;
    const next = at() < 0 ? (by === 1 ? 0 : n - 1) : (at() + by + n) % n;
    at.set(next);
    table?.select({ row: result.positions[next] });
    showAnnotation(result.items[next]);
  };
  let unbind: (() => void) | undefined;
  const release = () => {
    unbind?.();
    unbind = undefined;
  };
  // While the search field has the focus, Enter goes to the next match and Shift+Enter to the previous one.
  const hold = () => {
    release();
    unbind = keymap.bind({ enter: () => step(1), "shift+enter": () => step(-1) }, { when: "always", overFocused: true });
  };
  cleanup(release);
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
  const showAnnotation = (a: Annotation) => {
    const id = decoder()?.instanceId;
    markedAnnotation.set(id ? { decoder: id, start: a.start, end: a.end } : null);
    // PXTOOL draws a dashed line at the annotation's start; the lane scrolls into view when it is out of sight.
    markSearchHit(core, a.start);
    if (id) revealLane.set({ decoder: id, row: a.row, n: (revealLane()?.n ?? 0) + 1 });
    const pad = Math.max((a.end - a.start) * 0.25, 4);
    act(core.session()?.showRegion(Math.max(0, a.start - pad), a.end + pad));
  };
  // PXTOOL's nav: select the first annotation at or after the view's left edge, without moving the view
  // (`select` does not call `onSelectionChange`, so `show` does not run).
  const locate = async () => {
    const d = decoder();
    const session = core.session();
    const view = core.viewState();
    if (!d || !session || !view) return;
    const left = Math.floor(view.offsetSamples);
    const index =
      left <= 0
        ? 0
        : (
            await session.annotations({
              instanceId: d.instanceId,
              row: row() === ALL ? null : Number(row()),
              start: 0,
              end: left - 1,
              limit: 1,
              order: row() === ALL ? "time" : "row",
            })
          ).total;
    table?.select({ row: Math.min(index, count() - 1) });
  };
  // Loads the page around the rows in view when the one held is for another list or misses them. The table
  // reports them from inside its own reactive run; a signal read there, with the window closed right after,
  // leaves a JS object alive when the engine is freed (nsh 0.10 aborts in JS_FreeRuntime), so this runs after.
  const follow = (range: { start: number; end: number }) => {
    const p = page();
    if (p.key !== key() || range.start < p.start || range.end > p.start + p.items.length) void load();
  };
  const show = (index: number) => {
    const p = page();
    const a = p.items[index - p.start];
    if (a) showAnnotation(a);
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
              <If when={d().numeric}>
                <Select
                  accessibilityLabel={t("protocol.format")}
                  testID="protocol:format"
                  class="w-32"
                  items={formats()}
                  value={d().format}
                  onValueChange={({ value }) =>
                    value && act(core.session()?.setAnnotationFormat(d().instanceId, value))
                  }
                />
              </If>
              <View
                class="w-60 flex-row items-center gap-1"
                testID="protocol:search"
                onFocusIn={hold}
                onFocusOut={release}
              >
                <Input
                  class="min-w-0 flex-1"
                  accessibilityLabel={t("protocol.search")}
                  placeholder={t("protocol.searchPlaceholder")}
                  testID="protocol:search-field"
                  value={annotationKeyword()}
                  onChange={({ value }) => annotationKeyword.set(value)}
                />
                <Text class="w-16 text-right text-xs tabular-nums text-muted-foreground" testID="protocol:matches">
                  {annotationKeyword() === ""
                    ? ""
                    : matchCount() === 0
                      ? t("protocol.searchNone")
                      : t(found()?.truncated ? "protocol.searchPositionMore" : "protocol.searchPosition", {
                          current: at() + 1,
                          count: matchCount(),
                        })}
                </Text>
                <IconButton
                  icon="chevron-up"
                  label={t("protocol.searchPrevious")}
                  testID="protocol:search-previous"
                  size="sm"
                  disabled={matchCount() === 0}
                  onPress={() => step(-1)}
                />
                <IconButton
                  icon="chevron-down"
                  label={t("protocol.searchNext")}
                  testID="protocol:search-next"
                  size="sm"
                  disabled={matchCount() === 0}
                  onPress={() => step(1)}
                />
              </View>
              <IconButton
                icon="locate-fixed"
                label={t("protocol.locate")}
                testID="protocol:locate"
                size="sm"
                disabled={count() === 0 || d().running || !core.viewState()}
                onPress={() => act(locate())}
              />
              <Text class="flex-1 text-right text-xs tabular-nums text-muted-foreground" testID="protocol:count">
                {d().running ? t("protocol.countDecoding", { count: count() }) : t("protocol.count", { count: count() })}
              </Text>
              <ProtocolExport core={core} decoder={d()} preferredRow={row() === ALL ? null : Number(row())} />
            </View>
            <View class="flex-1 px-3 pb-3">
              <DataTable<Line>
                ref={(r) => (table = r)}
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
                  queueMicrotask(() => follow(range));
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
