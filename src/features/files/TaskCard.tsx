// The write in flight: a card at the window's bottom left with its progress,
// then its outcome. It never blocks the window; a failure stays until it is
// dismissed, a success clears itself.
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
  Button,
  IconButton,
  Progress,
} from "../../ui";
import { keyOf, t } from "../../i18n";
import type { Files, Task } from "./files";
import { percent } from "./names";

export const titleOf = (task: Task): string => {
  const phase = task.state === "running" ? "running" : task.state === "done" ? "done" : "failed";
  return t(keyOf(`files.task.${task.kind}.${phase}`), { name: task.name });
};

export function TaskCard(props: { files: Files }) {
  const files = props.files;
  return (
    <If when={files.task()}>
      {(task) => (
        <Card
          testID="files:task"
          accessibilityLabel={t("files.progress")}
          class="absolute bottom-10 left-3 w-80 shadow-md"
        >
          <CardHeader
            action={
              <CardAction>
                <If
                  when={task().state === "running"}
                  else={<IconButton icon="x" label={t("files.dismiss")} size="sm" onPress={files.dismissTask} />}
                >
                  <Button label={t("common.cancel")} variant="outline" size="sm" testID="files:cancel" onPress={files.cancel} />
                </If>
              </CardAction>
            }
          >
            <CardTitle title={titleOf(task())} />
            <CardDescription
              description={task().state === "failed" ? (task().error ?? "") : task().state === "done" ? t("common.done") : `${percent(task().progress)}%`}
            />
          </CardHeader>
          <If when={task().state !== "failed"}>
            <CardContent>
              <Progress value={percent(task().progress)} accessibilityLabel={task().kind === "save" ? t("files.saveProgress") : t("files.exportProgress")} />
            </CardContent>
          </If>
        </Card>
      )}
    </If>
  );
}
