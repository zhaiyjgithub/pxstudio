// `DataTable`: nsh/base's DataTable (virtualized both ways, rows served a
// page at a time through `rowCount`, `dataStart` and `onVisibleRowsChange`)
// drawn as nsh-shadcn's Table: hairline rows, a muted hover, a muted
// selection, 28pt rows and tabular numerals.
import { split, Text, View } from "nsh";
import { DataTable as BaseDataTable, type DataTableClasses, type DataTableProps as BaseProps } from "nsh/base";
import { t } from "../i18n";
import { rowHeight } from "./density";

export type {
  DataTableCell,
  DataTableColumn,
  DataTableRange,
  DataTableRef,
  DataTableSelection,
  DataTableSort,
} from "nsh/base";

export interface DataTableProps<T = any>
  extends Omit<BaseProps<T>, "classes" | "styles" | "rowHeight" | "headerHeight" | "fontSize" | "fontFamily" | "class" | "style" | "empty" | "accessibilityLabel"> {
  /** What screen readers call the table. */
  accessibilityLabel: string;
  /** What the table says when it has no rows. */
  emptyText?: string;
  /** Layout only: its size in its parent (`flex-1`). */
  class?: string;
}

export const dataTableClasses: DataTableClasses = {
  root: "rounded-md border border-border bg-background",
  header: "border-b border-border bg-background",
  groupCell: "px-2 text-xs text-muted-foreground",
  headerCell: "px-2 text-sm font-medium text-foreground",
  headerContent: "gap-1",
  headerCellDragging: "bg-muted opacity-80",
  headerCellSelected: "bg-muted",
  sortIndicator: "rounded-sm hover:bg-accent",
  sortAscending: "text-muted-foreground opacity-50 selected:text-foreground selected:opacity-100",
  sortDescending: "text-muted-foreground opacity-50 selected:text-foreground selected:opacity-100",
  resizeHandle: "bg-transparent group-hover:bg-ring",
  moveIndicator: "bg-ring",
  row: "border-b border-border transition-colors duration-120 motion-reduce:transition-none",
  rowHover: "bg-muted/50",
  rowSelected: "bg-muted",
  rowActive: "bg-accent",
  cell: "px-2 text-sm text-foreground tabular-nums",
  cellSelected: "bg-primary/10",
  cellActive: "bg-accent",
  cellColumnSelected: "bg-muted/50",
  rowHeader: "px-2 text-xs text-muted-foreground tabular-nums",
  rowHeaderHighlighted: "bg-muted text-foreground",
  fixedEdge: "bg-border",
  selectionFill: "bg-primary/10",
  selectionOutline: "border border-ring",
  empty: "items-center justify-center p-6",
};

export function DataTable<T = any>(props: DataTableProps<T>) {
  const [own, rest] = split(props, ["emptyText", "class"]);
  return (
    <BaseDataTable<T>
      rowHeight={rowHeight}
      fontSize={14}
      classes={dataTableClasses}
      empty={
        <View class="items-center gap-1">
          <Text class="text-sm text-muted-foreground">{own.emptyText ?? t("ui.noRows")}</Text>
        </View>
      }
      class={own.class}
      {...rest}
    />
  );
}
