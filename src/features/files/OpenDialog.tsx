// The Open dialog: the path of a `.dsl` file, typed, taken from the recent
// files, or picked with the system's open dialog (`Browse…`, `App.pickOpenPath`).
import { View } from "nsh";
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
} from "../../ui";
import type { Files } from "./files";
import { baseName, labelsOf } from "./names";

export function OpenDialog(props: { files: Files }) {
  const files = props.files;
  return (
    <Dialog
      open={files.dialog()?.type === "open"}
      onOpenChange={({ open }) => {
        if (!open) files.closeDialog();
      }}
    >
      <DialogContent>
        <DialogHeader>
          <DialogTitle text="Open File" />
          <DialogDescription text="Opens a PXStudio data file (.dsl) with its decoders." />
        </DialogHeader>
        <Field invalid={files.openError() !== null}>
          <FieldLabel label="File path" />
          <View class="flex-row items-center gap-2">
            <Input
              class="flex-1"
              accessibilityLabel="File path"
              testID="files:open-path"
              placeholder="/path/to/capture.dsl"
              value={files.openText()}
              invalid={files.openError() !== null}
              onChange={({ value }) => files.setOpenText(value)}
              onSubmit={() => void files.submitOpen()}
            />
            <Button variant="outline" icon="folder-open" label="Browse…" onPress={() => void files.browseOpen()} />
          </View>
          <If when={files.openError()}>
            {(message) => <FieldError errors={[message()]} />}
          </If>
        </Field>
        <If when={files.recent().length > 0}>
          <View class="gap-1" accessibilityLabel="Recent files" role="list">
            <FieldDescription label="Recent files" />
            <Each of={files.recent().slice(0, 5)}>
              {(path, i) => (
                <Button
                  variant="ghost"
                  size="sm"
                  icon="file-up"
                  class="justify-start"
                  label={labelsOf(files.recent().slice(0, 5))[i()] ?? baseName(path())}
                  accessibilityLabel={`Use ${path()}`}
                  onPress={() => files.setOpenText(path())}
                />
              )}
            </Each>
          </View>
        </If>
        <DialogFooter>
          <Button variant="outline" label="Cancel" onPress={files.closeDialog} />
          <Button
            label="Open"
            icon="folder-open"
            disabled={files.opening() || files.openText().trim() === ""}
            onPress={() => void files.submitOpen()}
          />
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
