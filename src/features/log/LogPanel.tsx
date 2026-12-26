// The bottom Log panel: what the core reported, newest last, narrowed by a
// level and a search, in a virtualized table.
import { Text, View } from "nsh";
import { Button, Checkbox, DataTable, type DataTableColumn, IconButton, Input, Label, Select } from "../../ui";
import type { Core } from "../../store/core";
import { t } from "../../i18n";
import { LogFileOptions } from "./LogFileOptions";
import { type LogLevel, levels, logOf } from "./log";
interface Row {
  time: string;
  level: string;
  source: string;
  text: string;
}
const columns = (): DataTableColumn[] => [
  { key: "time", title: t("log.time"), width: 110 },
  { key: "level", title: t("log.level"), width: 80 },
  { key: "source", title: t("log.source"), width: 130 },
  { key: "text", title: t("log.message"), width: 480, grow: 1 },
];
const titles = (): Record<LogLevel, string> => ({
  error: t("log.error"),
  warning: t("log.warning"),
  info: t("log.info"),
  debug: t("log.debug"),
  detail: t("log.detail"),
});
const items = () => [
  { value: "detail", title: t("log.all") },
  { value: "debug", title: t("log.debugUp") },
  { value: "info", title: t("log.infoUp") },
  { value: "warning", title: t("log.warnings") },
  { value: "error", title: t("log.errors") },
];
export function LogPanel(props: { core: Core }) {
  const log = logOf(props.core);
  const rows = (): Row[] => log.shown().map((e) => ({ time: e.time, level: titles()[e.level], source: e.origin, text: e.text }));
  // Only a search has matches; without one every row is shown and none is "a match".
  const matches = () => (log.query().trim() === "" ? 0 : log.shown().length);
  const position = () => (matches() === 0 ? "" : t("log.position", { current: log.current() + 1, total: matches() }));
  return (
    <View class="flex-1 gap-2 p-3">
      <View class="flex-row items-center gap-2">
        <Select
          accessibilityLabel={t("log.levelLabel")}
          testID="log:level"
          class="w-48"
          items={items()}
          value={log.level()}
          onValueChange={({ value }) => {
            const next = levels.find((l) => l === value);
            if (next) log.setLevel(next);
          }}
        />
        <Input
          accessibilityLabel={t("log.search")}
          testID="log:search"
          placeholder={t("log.search")}
          class="flex-1"
          value={log.query()}
          onChange={({ value }) => log.setQuery(value)}
          onSubmit={() => log.next()}
        />
        <View class="h-7 flex-row items-center gap-2">
          <Checkbox
            accessibilityLabel={t("log.exact")}
            testID="log:exact"
            checked={log.exact()}
            onCheckedChange={({ checked }) => log.setExact(checked)}
          />
          <Label text={t("log.exact")} onPress={() => log.setExact(!log.exact())} />
        </View>
        <IconButton
          icon="chevron-up"
          label={t("log.prev")}
          testID="log:prev"
          disabled={matches() === 0}
          onPress={log.prev}
        />
        <IconButton
          icon="chevron-down"
          label={t("log.next")}
          testID="log:next"
          disabled={matches() === 0}
          onPress={log.next}
        />
        <Text class="w-16 text-sm text-muted-foreground tabular-nums" testID="log:position">
          {position()}
        </Text>
        <LogFileOptions log={log} />
        <Button
          variant="outline"
          icon="trash-2"
          label={t("common.clear")}
          accessibilityLabel={t("log.clear")}
          disabled={log.entries().length === 0}
          onPress={log.clear}
        />
      </View>
      <DataTable<Row>
        accessibilityLabel={t("log.messages")}
        class="flex-1"
        columns={columns()}
        data={rows()}
        rowCount={rows().length}
        columnSelectable={false}
        selection={log.current() >= 0 ? { row: log.current() } : null}
        onSelectionChange={({ selection }) => log.select(selection?.row ?? -1)}
        emptyText={log.entries().length === 0 ? t("log.empty") : t("log.noMatch")}
      />
    </View>
  );
}
