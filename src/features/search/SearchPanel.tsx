// The Search sidebar panel: a condition per logic channel (the Trigger
// panel's symbols), Previous / Next / Search All, and the matches in a
// table. Every match moves the waveform's view. The data, the view and the
// search are the core's (`Session.search`, `searchAll`, `setScaleOffset`);
// the panel holds only the pattern asked for and the last answer.
import { cleanup, Text, View } from "nsh";
import { t } from "../../i18n";
import type { Core } from "../../store/core";
import { messageOf } from "../../store/act";
import {
  Button,
  DataTable,
  type DataTableColumn,
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
  ScrollArea,
  Select,
  toast,
} from "../../ui";
import { formatSample } from "../decoder/spec";
import {
  anyPattern,
  type Condition,
  conditionAt,
  conditionCount,
  conditions,
  withCondition,
} from "../trigger/pattern";
import { jumpTo } from "./jump";
import { createSearchState, searchHit } from "./state";
import { registerStep } from "./steps";

/** The most matches Search All lists (PXTOOL's limit). */
const LIMIT = 10000;

interface Line {
  index: string;
  time: string;
  sample: string;
}

const columns = (): DataTableColumn[] => [
  { key: "index", title: "#", width: 64, align: "end" },
  { key: "time", title: t("search.time"), width: 110, align: "end" },
  { key: "sample", title: t("search.sample"), width: 110, align: "end", grow: 1 },
];

export function SearchPanel(props: { core: Core }) {
  const core = props.core;
  const traces = () => core.traces().filter((t) => t.kind === "logic" && t.enabled);
  /** The pattern's length: one symbol for each channel the device has. */
  const channels = () => core.traces().reduce((n, t) => (t.kind === "logic" ? Math.max(n, t.index + 1) : n), 0);
  const rate = () => core.capture()?.sampleRate ?? 0;
  const state = createSearchState(core);
  const { pattern, answers, answer, busy } = state;
  const count = () => conditionCount(pattern());

  // Why the controls are off, when they are.
  const reason = (): string | null => {
    if (core.sampleConfig()?.workMode !== "logic") return t("search.logicOnly");
    if (core.running()) return t("search.capturing");
    if (!core.capture()?.haveData) return t("search.noData");
    return null;
  };

  const run = async (work: () => Promise<void>) => {
    state.setBusy(true);
    try {
      await work();
    } catch (e) {
      toast.error(messageOf(e));
    } finally {
      state.setBusy(false);
    }
  };

  /** Shows the sample `hit` and remembers it as the search position. */
  const show = async (hit: number) => {
    const session = core.session();
    if (!session) return;
    answer({ current: hit, note: null });
    const to = jumpTo(hit, core.viewState(), rate());
    if (to) await session.setScaleOffset(to.scale, to.offset);
    else await session.showRegion(Math.max(0, hit - 500), hit + 500);
  };

  const step = (forward: boolean) =>
    run(async () => {
      const session = core.session();
      if (!session) return;
      // The marker, wherever it was put (here or by the waveform's edge arrows).
      const from = searchHit(core) ?? answers().current ?? Math.max(0, Math.floor(core.viewState()?.offsetSamples ?? 0));
      const hit = await session.search(from, forward, pattern());
      if (hit === null) answer({ note: forward ? t("search.noLater") : t("search.noEarlier") });
      else await show(hit);
    });

  // Find Next / Find Previous (menu, Mod+G) step as the buttons do, while a search can run.
  cleanup(
    registerStep((forward) => {
      if (reason() === null && count() > 0 && !busy()) void step(forward);
    }),
  );
  const all = () =>
    run(async () => {
      const session = core.session();
      if (!session) return;
      const result = await session.searchAll(pattern(), LIMIT);
      answer({ listed: true, hits: result.hits, truncated: result.truncated, current: null, note: null });
      if (result.hits.length > 0) await show(result.hits[0]!);
    });

  const change = (next: string) => {
    if (next === pattern()) return;
    state.setPattern(next);
  };

  const hits = () => answers().hits;
  const lines = (): Line[] =>
    hits().map((h, i) => ({ index: String(i + 1), time: formatSample(h, rate()), sample: String(h) }));
  const selected = () => {
    const at = answers().current;
    const i = at === null ? -1 : hits().indexOf(at);
    return i < 0 ? null : { row: i };
  };
  const summary = () => {
    const a = answers();
    if (!a.listed) return t("search.allHelp");
    if (a.hits.length === 0) return t("search.noMatch");
    return a.truncated ? t("search.resultsMore", { count: a.hits.length }) : t("search.results", { count: a.hits.length });
  };
  const off = () => reason() !== null || busy();

  return (
    <If
      when={core.device()}
      else={
        <Empty>
          <EmptyHeader>
            <EmptyTitle title={t("search.noDevice")} />
            <EmptyDescription description={t("search.openDevice")} />
          </EmptyHeader>
        </Empty>
      }
    >
      <ScrollArea class="flex-1">
        <View class="gap-4 p-3" testID="search:panel">
          <If when={reason()}>
            {(why) => (
              <Text class="text-xs text-muted-foreground" testID="search:locked">
                {why()}
              </Text>
            )}
          </If>
          <View class="gap-1">
            <View class="h-7 flex-row items-center gap-2">
              <Text class="flex-1 text-sm font-medium">{t("trigger.conditions")}</Text>
              <Text class="text-xs tabular-nums text-muted-foreground" testID="search:count">
                {count() === 0 ? t("search.noneSet") : t("trigger.countSet", { count: count() })}
              </Text>
              <Button
                label={t("common.clear")}
                size="sm"
                variant="ghost"
                testID="search:clear"
                disabled={count() === 0}
                onPress={() => change(anyPattern(channels()))}
              />
            </View>
            <If
              when={traces().length > 0}
              else={<Text class="text-xs text-muted-foreground">{t("search.noChannels")}</Text>}
            >
              <Each of={traces()} key={(ch) => ch.index}>
                {(ch) => (
                  <View class="h-7 flex-row items-center gap-2" testID={`search:channel:${ch().index}`}>
                    {/* The channel's own color is user data (the trace model), not a theme token. */}
                    <View class="size-2.5 rounded-full" style={{ backgroundColor: ch().color || undefined }} />
                    <Text class="w-6 text-xs tabular-nums text-muted-foreground">{String(ch().index)}</Text>
                    <Text class="min-w-0 flex-1 text-sm line-clamp-1">{ch().name}</Text>
                    <Select
                      size="sm"
                      class="w-32"
                      accessibilityLabel={t("search.conditionOf", { index: ch().index })}
                      items={conditions()}
                      value={conditionAt(pattern(), ch().index)}
                      disabled={busy()}
                      onValueChange={({ value }) =>
                        value && change(withCondition(pattern(), ch().index, value as Condition, channels()))
                      }
                    />
                  </View>
                )}
              </Each>
            </If>
            <Text class="text-xs text-muted-foreground">{t("search.legend")}</Text>
          </View>
          <View class="gap-2">
            <View class="flex-row gap-2">
              <Button
                label={t("search.previous")}
                icon="chevron-left"
                variant="outline"
                class="flex-1"
                testID="search:previous"
                disabled={off() || count() === 0}
                onPress={() => void step(false)}
              />
              <Button
                label={t("search.next")}
                icon="chevron-right"
                variant="outline"
                class="flex-1"
                testID="search:next"
                disabled={off() || count() === 0}
                onPress={() => void step(true)}
              />
            </View>
            <Button
              label={busy() ? t("search.searching") : t("search.all")}
              icon="search"
              testID="search:all"
              disabled={off() || count() === 0}
              onPress={() => void all()}
            />
            <If when={answers().note}>
              {(text) => (
                <Text class="text-xs text-muted-foreground" testID="search:note">
                  {text()}
                </Text>
              )}
            </If>
          </View>
          <View class="gap-1">
            <Text class="text-sm font-medium" testID="search:summary">
              {summary()}
            </Text>
            <View class="h-72" testID="search:results">
              <DataTable<Line>
                accessibilityLabel={t("search.resultsLabel")}
                class="flex-1"
                columns={columns()}
                data={lines()}
                columnSelectable={false}
                emptyText={t("search.noResults")}
                selection={selected()}
                onSelectionChange={({ selection }) => {
                  const hit = selection?.row == null ? undefined : hits()[selection.row];
                  if (hit !== undefined && hit !== answers().current) void run(() => show(hit));
                }}
              />
            </View>
          </View>
        </View>
      </ScrollArea>
    </If>
  );
}
