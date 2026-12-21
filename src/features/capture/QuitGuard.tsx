// "Save captured data?" for a quit or a device switch. Mount it once in the
// shell: it also listens for the quit request (DESIGN.md, Files).
import { cleanup } from "nsh";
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
import type { Core } from "../../store/core";
import { guardOf, listenForQuit, type GuardDeps } from "./guard";

export function QuitGuard(props: { core: Core; deps?: GuardDeps }) {
  const guard = guardOf(props.core, props.deps);
  cleanup(listenForQuit(guard));
  return (
    <AlertDialog
      open={guard.pending() !== null}
      onOpenChange={({ open }) => {
        if (!open) guard.cancel();
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle text={t("files.unsavedTitle")} />
          <AlertDialogDescription
            text={guard.pending()?.kind === "device" ? t("files.unsavedSwitchDescription") : t("files.unsavedQuitDescription")}
          />
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel label={t("common.cancel")} />
          <AlertDialogAction label={t("files.dontSave")} variant="outline" onPress={() => guard.answer("discard")} />
          <AlertDialogAction label={t("files.saveEllipsis")} onPress={() => guard.answer("save")} />
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
