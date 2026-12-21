// The protocol list export: an "Export" popover in the Protocol panel's
// header with the decoder's rows to write and the file type; Export asks
// for the file in the system's save dialog and writes it on the files
// feature's progress card (`Files.writeExternal`, `Session.exportProtocol`).
import { cleanup, signal, Text, View } from "nsh";
import type { DecoderState, ProtocolExportFormat } from "pxstudio-core";
import { Button, Checkbox, DropdownMenuTrigger, Icon, Popover, PopoverContent, Select } from "../../ui";
import { t } from "../../i18n";
import type { Core } from "../../store/core";
import { filesOf } from "../files/files";
import { stamp } from "../files/names";
import { registerExportOpen } from "./exportRequest";
import { plain } from "./spec";
const formats = (): { value: ProtocolExportFormat; title: string; extension: string; name: string }[] => [
  { value: "csv", title: t("protocol.csvTitle"), extension: "csv", name: t("protocol.csvName") },
  { value: "txt", title: t("protocol.txtTitle"), extension: "txt", name: t("protocol.txtName") },
];
/** The rows to start with: `preferred` when it has annotations, else every row that has. */
export function defaultRows(decoder: DecoderState, preferred: number | null): number[] {
  const withData = decoder.rows.filter((r) => r.count > 0).map((r) => r.index);
  return preferred !== null && withData.includes(preferred) ? [preferred] : withData;
}
/** PXTOOL's name: `decoder-<yyMMdd-hhmmss>` of the capture. */
export const protocolFileName = (at: Date, extension: string) => `decoder-${stamp(at)}.${extension}`;
export function ProtocolExport(props: { core: Core; decoder: DecoderState; preferredRow: number | null }) {
  const core = props.core;
  const files = filesOf(core);
  const open = signal(false);
  // "Export Protocol List…" in the File menu opens the popover while it can be used.
  cleanup(registerExportOpen(() => !off() && open.set(true)));
  const chosen = signal<{ id: string; rows: number[] } | null>(null);
  const format = signal<ProtocolExportFormat>("csv");
  const rows = () => {
    const c = chosen();
    return c && c.id === props.decoder.instanceId ? c.rows : defaultRows(props.decoder, props.preferredRow);
  };
  const listed = () => props.decoder.rows.filter((r) => r.count > 0);
  const off = () => props.decoder.running || listed().length === 0 || files.busy();
  const why = () =>
    props.decoder.running ? t("protocol.stillDecoding") : listed().length === 0 ? t("protocol.noData") : t("protocol.fileBusy");
  const toggle = (index: number, on: boolean) => {
    const now = rows();
    const next = on ? [...now, index] : now.filter((r) => r !== index);
    chosen.set({ id: props.decoder.instanceId, rows: listed().map((r) => r.index).filter((r) => next.includes(r)) });
  };
  const run = () => {
    const session = core.session();
    if (!session) return;
    const f = formats().find((x) => x.value === format())!;
    const instanceId = props.decoder.instanceId;
    const list = rows();
    open.set(false);
    void files.writeExternal({
      title: t("protocol.exportTitle"),
      name: protocolFileName(files.capturedAt(), f.extension),
      filter: { name: f.name, extension: f.extension },
      dir: "protocol",
      run: (path, onProgress) => session.exportProtocol({ path, instanceId, rows: list, format: f.value }, onProgress),
    });
  };
  return (
    <If
      when={!off()}
      else={
        <Button
          label={t("protocol.export")}
          icon="download"
          variant="outline"
          size="sm"
          disabled
          accessibilityLabel={t("protocol.exportWhy", { reason: why() })}
          testID="protocol:export"
        />
      }
    >
      <Popover
        open={open()}
        onOpenChange={({ open: o }) => open.set(o)}
        align="end"
        trigger={
          <DropdownMenuTrigger
            variant="outline"
            size="sm"
            accessibilityLabel={t("protocol.exportList")}
            testID="protocol:export"
            role="button"
            class="h-7 px-2.5"
          >
            <Icon name="download" size="sm" />
            <Text class="text-sm">{t("protocol.export")}</Text>
          </DropdownMenuTrigger>
        }
      >
        <PopoverContent class="w-80 gap-3">
          <Text class="text-sm font-medium">{t("protocol.exportList")}</Text>
          <View class="gap-1" testID="protocol:export-rows">
            <Each of={listed()} key={(r) => r.index}>
              {(r) => (
                <View class="h-7 flex-row items-center gap-2">
                  <Checkbox
                    accessibilityLabel={t("protocol.exportRow", { name: plain(r().title) })}
                    checked={rows().includes(r().index)}
                    onCheckedChange={({ checked }) => toggle(r().index, checked)}
                  />
                  <Text class="min-w-0 flex-1 text-sm">{plain(r().title)}</Text>
                  <Text class="text-xs tabular-nums text-muted-foreground">{String(r().count)}</Text>
                </View>
              )}
            </Each>
          </View>
          <Select
            accessibilityLabel={t("protocol.exportFormat")}
            testID="protocol:export-format"
            class="w-full"
            items={formats().map((f) => ({ value: f.value, title: f.title }))}
            value={format()}
            onValueChange={({ value }) => value && format.set(value as ProtocolExportFormat)}
          />
          <View class="flex-row justify-end gap-2">
            <Button label={t("common.cancel")} variant="outline" size="sm" onPress={() => open.set(false)} />
            <Button
              label={t("protocol.exportEllipsis")}
              icon="download"
              size="sm"
              testID="protocol:export-run"
              disabled={rows().length === 0}
              onPress={run}
            />
          </View>
        </PopoverContent>
      </Popover>
    </If>
  );
}
