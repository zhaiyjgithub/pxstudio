// "Save captured data?": asked before a session closes with a hardware
// capture nothing has saved (PXTOOL's `confirm_to_store_data`).
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "../../ui";
import { t } from "../../i18n";
import type { Files } from "./files";

export function UnsavedAlert(props: { files: Files }) {
  const files = props.files;
  return (
    <AlertDialog
      open={files.dialog()?.type === "unsaved"}
      onOpenChange={({ open }) => {
        if (!open && files.dialog()?.type === "unsaved") files.closeDialog();
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle text={t("files.unsavedTitle")} />
          <AlertDialogDescription text={t("files.unsavedDescription")} />
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel label={t("common.cancel")} />
          <AlertDialogAction label={t("files.dontSave")} variant="outline" onPress={() => files.answerUnsaved("discard")} />
          <AlertDialogAction label={t("files.saveEllipsis")} onPress={() => files.answerUnsaved("save")} />
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
