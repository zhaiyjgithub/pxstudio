// The Search sidebar panel: a condition per logic channel (the Trigger
// panel's symbols), Previous / Next / Search All, and the matches in a
// table. Every match moves the waveform's view. The data, the view and the
// search are the core's (`Session.search`, `searchAll`, `setScaleOffset`);
// the panel holds only the pattern asked for and the last answer.
import { cleanup, Text, View } from "nsh";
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
import { createSearchState } from "./state";
import { registerStep } from "./steps";

/** The most matches Search All lists (PXTOOL's limit). */
const LIMIT = 10000;

interface Line {
  index: string;
  time: string;
  sample: string;
}

const columns: DataTableColumn[] = [
  { key: "index", title: "#", width: 64, align: "end" },
  { key: "time", title: "Time", width: 110, align: "end" },
  { key: "sample", title: "Sample", width: 110, align: "end", grow: 1 },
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
    if (core.sampleConfig()?.workMode !== "logic") return "Search works on logic analyzer data.";
    if (core.running()) return "Search is off while capturing.";
    if (!core.capture()?.haveData) return "Capture or open data to search it.";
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
      const from = answers().current ?? Math.max(0, Math.floor(core.viewState()?.offsetSamples ?? 0));
      const hit = await session.search(from, forward, pattern());
      if (hit === null) answer({ note: forward ? "No later match." : "No earlier match." });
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
    if (!a.listed) return "Search All lists every match.";
    if (a.hits.length === 0) return "No match.";
    return a.truncated ? `${a.hits.length} results, more exist` : `${a.hits.length} results`;
  };
  const off = () => reason() !== null || busy();

  return (
    <If
      when={core.device()}
      else={
        <Empty>
          <EmptyHeader>
            <EmptyTitle title="No device" />
            <EmptyDescription description="Open a device to search its data." />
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
              <Text class="flex-1 text-sm font-medium">Conditions</Text>
              <Text class="text-xs tabular-nums text-muted-foreground" testID="search:count">
                {count() === 0 ? "None set" : `${count()} set`}
              </Text>
              <Button
                label="Clear"
                size="sm"
                variant="ghost"
                testID="search:clear"
                disabled={count() === 0}
                onPress={() => change(anyPattern(channels()))}
              />
            </View>
            <If
              when={traces().length > 0}
              else={<Text class="text-xs text-muted-foreground">No logic channels are on.</Text>}
            >
              <Each of={traces()} key={(t) => t.index}>
                {(t) => (
                  <View class="h-7 flex-row items-center gap-2" testID={`search:channel:${t().index}`}>
                    {/* The channel's own color is user data (the trace model), not a theme token. */}
                    <View class="size-2.5 rounded-full" style={{ backgroundColor: t().color || undefined }} />
                    <Text class="w-6 text-xs tabular-nums text-muted-foreground">{String(t().index)}</Text>
                    <Text class="min-w-0 flex-1 text-sm line-clamp-1">{t().name}</Text>
                    <Select
                      size="sm"
                      class="w-32"
                      accessibilityLabel={`Search condition of channel ${t().index}`}
                      items={conditions}
                      value={conditionAt(pattern(), t().index)}
                      disabled={busy()}
                      onValueChange={({ value }) =>
                        value && change(withCondition(pattern(), t().index, value as Condition, channels()))
                      }
                    />
                  </View>
                )}
              </Each>
            </If>
            <Text class="text-xs text-muted-foreground">0 low · 1 high · R rising · F falling · C either edge</Text>
          </View>
          <View class="gap-2">
            <View class="flex-row gap-2">
              <Button
                label="Previous"
                icon="chevron-left"
                variant="outline"
                class="flex-1"
                testID="search:previous"
                disabled={off() || count() === 0}
                onPress={() => void step(false)}
              />
              <Button
                label="Next"
                icon="chevron-right"
                variant="outline"
                class="flex-1"
                testID="search:next"
                disabled={off() || count() === 0}
                onPress={() => void step(true)}
              />
            </View>
            <Button
              label={busy() ? "Searching…" : "Search all"}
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
                accessibilityLabel="Search results"
                class="flex-1"
                columns={columns}
                data={lines()}
                columnSelectable={false}
                emptyText="No results"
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
