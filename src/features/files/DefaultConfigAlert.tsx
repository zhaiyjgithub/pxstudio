// "Reset to defaults?": asked before Default replaces the session's decoders,
// channels and trigger (PXTOOL's Default loaded the profile without asking).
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

export function DefaultConfigAlert(props: { files: Files }) {
  const files = props.files;
  return (
    <AlertDialog
      open={files.dialog()?.type === "defaultConfig"}
      onOpenChange={({ open }) => {
        if (!open && files.dialog()?.type === "defaultConfig") files.closeDialog();
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle text={t("files.defaultTitle")} />
          <AlertDialogDescription text={t("files.defaultDescription")} />
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel label={t("common.cancel")} />
          <AlertDialogAction label={t("files.defaultAction")} onPress={() => void files.answerDefault(true)} />
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
