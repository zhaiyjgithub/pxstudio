// The Save and Export dialogs, one component: where the file goes and, for
// an export, in which format. The destination is typed or picked in the
// system's save dialog (Browse); the write itself shows as a progress card,
// not here, so the window stays usable while it runs.
import {
  Button,
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  Field,
  FieldDescription,
  FieldError,
  FieldLabel,
  Input,
  Select,
} from "../../ui";
import { View } from "nsh";
import type { Core } from "../../store/core";
import { ExportOptionsFields } from "./ExportOptionsFields";
import { t } from "../../i18n";
import type { Files } from "./files";

export function TransferDialog(props: { core: Core; files: Files; kind: "save" | "export" }) {
  const files = props.files;
  const save = props.kind === "save";
  const draft = files.draft;
  return (
    <Dialog
      open={files.dialog()?.type === props.kind}
      onOpenChange={({ open }) => {
        if (!open) files.closeDialog();
      }}
    >
      <DialogContent>
        <DialogHeader>
          <DialogTitle text={save ? t("files.saveTitle") : t("files.exportTitle")} />
          <DialogDescription
            text={
              save
                ? t("files.saveDescription")
                : t("files.exportDescription")
            }
          />
        </DialogHeader>
        <If when={!save}>
          <Field>
            <FieldLabel label={t("files.format")} />
            <Select
              accessibilityLabel={t("files.exportFormat")}
              testID="files:format"
              class="w-full"
              items={files.formats().map((f) => ({ value: f.id, title: `${f.description} (${f.extensions.join(", ")})` }))}
              value={draft().formatId}
              onValueChange={({ value }) => value && files.setFormat(value)}
            />
          </Field>
        </If>
        <If when={!save}>
          <ExportOptionsFields core={props.core} files={files} format={files.formats().find((f) => f.id === draft().formatId)} />
        </If>
        <Field invalid={draft().error !== null}>
          <FieldLabel label={t("files.saveTo")} />
          <View class="flex-row items-center gap-2">
            <Input
              class="flex-1"
              accessibilityLabel={t("files.destination")}
              testID="files:path"
              value={draft().path}
              invalid={draft().error !== null}
              onChange={({ value }) => files.setPath(value)}
              onSubmit={() => void files.submit()}
            />
            <Button variant="outline" icon="folder-open" label={t("files.browse")} onPress={() => void files.browse()} />
          </View>
          <If when={draft().error}>{(message) => <FieldError errors={[message()]} />}</If>
          <If when={draft().error === null}>
            <FieldDescription label={t("files.browseHelp")} />
          </If>
        </Field>
        <DialogFooter>
          <Button variant="outline" label={t("common.cancel")} onPress={files.closeDialog} />
          <Button
            label={draft().replace && draft().error !== null ? t("files.replace") : save ? t("files.save") : t("files.export")}
            icon={save ? "save" : "download"}
            disabled={draft().path.trim() === "" || (!save && (draft().formatId === "" || files.exportError() !== null))}
            onPress={() => void files.submit()}
          />
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
