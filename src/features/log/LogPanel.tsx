// The bottom Log panel: what the core reported, newest last, narrowed by a
// level and a search, in a virtualized table.
import { View } from "nsh";
import { Button, DataTable, type DataTableColumn, Input, Select } from "../../ui";
import type { Core } from "../../store/core";
import { t } from "../../i18n";
import { type LogLevel, logOf } from "./log";
interface Row {
  time: string;
  level: string;
  text: string;
}
const columns = (): DataTableColumn[] => [
  { key: "time", title: t("log.time"), width: 90 },
  { key: "level", title: t("log.level"), width: 90 },
  { key: "text", title: t("log.message"), width: 480, grow: 1 },
];
const titles = (): Record<LogLevel, string> => ({ error: t("log.error"), warning: t("log.warning"), info: t("log.info") });
const items = () => [
  { value: "info", title: t("log.all") },
  { value: "warning", title: t("log.warnings") },
  { value: "error", title: t("log.errors") },
];
export function LogPanel(props: { core: Core }) {
  const log = logOf(props.core);
  const rows = (): Row[] => log.shown().map((e) => ({ time: e.time, level: titles()[e.level], text: e.text }));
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
            if (value === "error" || value === "warning" || value === "info") log.setLevel(value);
          }}
        />
        <Input
          accessibilityLabel={t("log.search")}
          testID="log:search"
          placeholder={t("log.search")}
          class="flex-1"
          value={log.query()}
          onChange={({ value }) => log.setQuery(value)}
        />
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
        emptyText={log.entries().length === 0 ? t("log.empty") : t("log.noMatch")}
      />
    </View>
  );
}
