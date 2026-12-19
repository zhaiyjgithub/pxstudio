// "Save captured data?": asked once before a file replaces a hardware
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
          <AlertDialogTitle text="Save captured data?" />
          <AlertDialogDescription text="The last capture has not been saved. Opening a file replaces it." />
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel label="Cancel" />
          <AlertDialogAction label="Don't Save" variant="outline" onPress={() => files.answerUnsaved("discard")} />
          <AlertDialogAction label="Save…" onPress={() => files.answerUnsaved("save")} />
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
