// The log options: what the core writes to its log file and whether it does.
// A popover on the Log panel's toolbar, because the options act on the log
// the panel shows. A change applies at once (no OK): the core takes it and
// the controls read the core's answer back.
import { signal, Text, View } from "nsh";
import { Button, Checkbox, DropdownMenuTrigger, Icon, Label, Popover, PopoverContent, Select } from "../../ui";
import { t } from "../../i18n";
import { fileLevels, type Log } from "./log";

const levelTitles = () => [t("log.fileLevel0"), t("log.fileLevel1"), t("log.fileLevel2"), t("log.fileLevel3"), t("log.fileLevel4"), t("log.fileLevel5")];

export function LogFileOptions(props: { log: Log }) {
  const { log } = props;
  const open = signal(false);
  const items = () => fileLevels.map((l) => ({ value: String(l), title: levelTitles()[l] }));
  const file = () => log.file();
  const exists = () => file()?.fileExists === true;
  return (
    <Popover
      open={open()}
      onOpenChange={({ open: o }) => {
        if (o) log.refreshFile();
        open.set(o);
      }}
      align="end"
      trigger={
        <DropdownMenuTrigger
          variant="outline"
          size="sm"
          accessibilityLabel={t("log.options")}
          testID="log:options"
          role="button"
          class="h-7 px-2.5"
        >
          <Icon name="sliders-horizontal" size="sm" />
          <Text class="text-sm">{t("log.options")}</Text>
        </DropdownMenuTrigger>
      }
    >
      <PopoverContent class="w-80 gap-3">
        <Text class="text-sm font-medium">{t("log.fileTitle")}</Text>
        <View class="gap-1">
          <Label text={t("log.fileLevel")} />
          <Select
            accessibilityLabel={t("log.fileLevel")}
            testID="log:file-level"
            items={items()}
            value={String(file()?.level ?? 3)}
            onValueChange={({ value }) => {
              const level = Number(value);
              if (value !== null && Number.isInteger(level)) log.setFile({ level });
            }}
          />
        </View>
        <View class="h-7 flex-row items-center gap-2">
          <Checkbox
            accessibilityLabel={t("log.save")}
            testID="log:save"
            checked={file()?.saveToFile ?? false}
            onCheckedChange={({ checked }) => log.setFile({ saveToFile: checked })}
          />
          <Label text={t("log.save")} onPress={() => log.setFile({ saveToFile: !(file()?.saveToFile ?? false) })} />
        </View>
        <View class="h-7 flex-row items-center gap-2">
          <Checkbox
            accessibilityLabel={t("log.append")}
            testID="log:append"
            checked={file()?.append ?? false}
            onCheckedChange={({ checked }) => log.setFile({ append: checked })}
          />
          <Label text={t("log.append")} onPress={() => log.setFile({ append: !(file()?.append ?? false) })} />
        </View>
        <Text class="text-xs text-muted-foreground">{t("log.appendHelp")}</Text>
        <View class="gap-1">
          <Text class="text-xs text-muted-foreground" testID="log:path">
            {file()?.path ?? ""}
          </Text>
          <Text class="text-xs text-muted-foreground tabular-nums" testID="log:file-state">
            {exists() ? t("log.fileSize", { size: file()?.fileSize ?? 0 }) : t("log.fileMissing")}
          </Text>
        </View>
        <View class="flex-row justify-end gap-2">
          <Button
            variant="outline"
            size="sm"
            icon="folder-open"
            label={t("log.openFile")}
            testID="log:open-file"
            disabled={!exists()}
            onPress={log.openFile}
          />
          <Button
            variant="outline"
            size="sm"
            icon="trash-2"
            label={t("log.clearFile")}
            testID="log:clear-file"
            disabled={!exists()}
            onPress={log.clearFile}
          />
        </View>
      </PopoverContent>
    </Popover>
  );
}
