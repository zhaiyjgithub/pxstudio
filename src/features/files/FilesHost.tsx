// What the file commands show: the dialogs and the progress card. Mount it
// once in the shell, last in the window's root view (DESIGN.md, Files).
import type { Core } from "../../store/core";
import { DefaultConfigAlert } from "./DefaultConfigAlert";
import { filesOf } from "./files";
import { OpenDialog } from "./OpenDialog";
import { TaskCard } from "./TaskCard";
import { TransferDialog } from "./TransferDialog";
import { UnsavedAlert } from "./UnsavedAlert";

export function FilesHost(props: { core: Core }) {
  const files = filesOf(props.core);
  return (
    <>
      <OpenDialog files={files} />
      <TransferDialog core={props.core} files={files} kind="save" />
      <TransferDialog core={props.core} files={files} kind="export" />
      <UnsavedAlert files={files} />
      <DefaultConfigAlert files={files} />
      <TaskCard files={files} />
    </>
  );
}
