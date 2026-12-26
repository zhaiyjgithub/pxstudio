// The Import dialog: the options of the format being imported, asked for after
// the file is picked (PXTOOL's "Import <format>" options dialog), and the
// reason when an import fails. A format without options shows it only on a failure.
import { Text, View } from "nsh";
import { Button, Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, FieldDescription, FieldError, ScrollArea, Spinner } from "../../ui";
import { t } from "../../i18n";
import { OptionField } from "../files/ExportOptionsFields";
import { formatTitle } from "./formats";
import { type ImportController, isNumberText } from "./import";

export function ImportDialog(props: { controller: ImportController }) {
  const c = props.controller;
  const job = () => c.job();
  return (
    <Dialog
      open={c.visible()}
      onOpenChange={({ open }) => {
        if (!open) c.cancel();
      }}
    >
      <DialogContent>
        <DialogHeader>
          <DialogTitle text={t("import.title", { format: job() ? formatTitle(job()!.format) : "" })} />
          <DialogDescription text={t("import.description", { name: job()?.name ?? "" })} />
        </DialogHeader>
        <If when={job()?.detected === true}>
          <FieldDescription label={t("import.detectedCsv")} />
        </If>
        <If when={(job()?.format.options.length ?? 0) > 0}>
          <ScrollArea class="max-h-96" testID="import:options">
            <View class="gap-3 pe-3">
              <Each of={job()?.format.options ?? []} key={(o) => o.id}>
                {(o) => (
                  <OptionField
                    option={o()}
                    values={c.values()}
                    onChange={c.setOption}
                    testPrefix="import:option"
                    error={isNumberText(o()) ? c.fieldErrors()[o().id] : null}
                  />
                )}
              </Each>
            </View>
          </ScrollArea>
        </If>
        <If when={c.error()}>
          {(message) => (
            <View testID="import:error">
              <FieldError errors={[message()]} />
            </View>
          )}
        </If>
        <DialogFooter>
          <If when={c.busy()}>
            <View class="flex-row items-center gap-2" accessibilityLabel={t("import.importing")}>
              <Spinner />
              <Text class="text-sm text-muted-foreground">{t("import.importing")}</Text>
            </View>
          </If>
          <Button variant="outline" label={t("common.cancel")} disabled={c.busy()} onPress={c.cancel} />
          <Button
            label={t("import.import")}
            icon="file-up"
            disabled={c.busy() || Object.keys(c.fieldErrors()).length > 0}
            onPress={() => void c.submit()}
          />
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
