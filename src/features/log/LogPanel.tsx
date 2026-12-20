// The bottom Log panel: what the core reported, newest last, narrowed by a
// level and a search, in a virtualized table.
import { View } from "nsh";
import { Button, DataTable, type DataTableColumn, Input, Select } from "../../ui";
import type { Core } from "../../store/core";
import { type LogLevel, logOf } from "./log";
interface Row {
  time: string;
  level: string;
  text: string;
}
const columns: DataTableColumn[] = [
  { key: "time", title: "Time", width: 90 },
  { key: "level", title: "Level", width: 90 },
  { key: "text", title: "Message", width: 480, grow: 1 },
];
const titles: Record<LogLevel, string> = { error: "Error", warning: "Warning", info: "Info" };
const items = [
  { value: "info", title: "All messages" },
  { value: "warning", title: "Warnings and errors" },
  { value: "error", title: "Errors only" },
];
export function LogPanel(props: { core: Core }) {
  const log = logOf(props.core);
  const rows = (): Row[] => log.shown().map((e) => ({ time: e.time, level: titles[e.level], text: e.text }));
  return (
    <View class="flex-1 gap-2 p-3">
      <View class="flex-row items-center gap-2">
        <Select
          accessibilityLabel="Log level"
          testID="log:level"
          class="w-48"
          items={items}
          value={log.level()}
          onValueChange={({ value }) => {
            if (value === "error" || value === "warning" || value === "info") log.setLevel(value);
          }}
        />
        <Input
          accessibilityLabel="Search log"
          testID="log:search"
          placeholder="Search log"
          class="flex-1"
          value={log.query()}
          onChange={({ value }) => log.setQuery(value)}
        />
        <Button
          variant="outline"
          icon="trash-2"
          label="Clear"
          accessibilityLabel="Clear log"
          disabled={log.entries().length === 0}
          onPress={log.clear}
        />
      </View>
      <DataTable<Row>
        accessibilityLabel="Log messages"
        class="flex-1"
        columns={columns}
        data={rows()}
        rowCount={rows().length}
        columnSelectable={false}
        emptyText={log.entries().length === 0 ? "No messages" : "No messages match"}
      />
    </View>
  );
}
