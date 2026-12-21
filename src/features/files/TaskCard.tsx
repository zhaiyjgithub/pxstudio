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
import type { Files, Task } from "./files";
import { percent } from "./names";

export const titleOf = (t: Task): string => {
  const verb = t.kind === "save" ? ["Saving", "Saved", "Could not save"] : ["Exporting", "Exported", "Could not export"];
  return `${verb[t.state === "running" ? 0 : t.state === "done" ? 1 : 2]} ${t.name}`;
};

export function TaskCard(props: { files: Files }) {
  const files = props.files;
  return (
    <If when={files.task()}>
      {(task) => (
        <Card
          testID="files:task"
          accessibilityLabel="File progress"
          class="absolute bottom-10 left-3 w-80 shadow-md"
        >
          <CardHeader
            action={
              <CardAction>
                <If
                  when={task().state === "running"}
                  else={<IconButton icon="x" label="Dismiss" size="sm" onPress={files.dismissTask} />}
                >
                  <Button label="Cancel" variant="outline" size="sm" testID="files:cancel" onPress={files.cancel} />
                </If>
              </CardAction>
            }
          >
            <CardTitle title={titleOf(task())} />
            <CardDescription
              description={task().state === "failed" ? (task().error ?? "") : task().state === "done" ? "Done" : `${percent(task().progress)}%`}
            />
          </CardHeader>
          <If when={task().state !== "failed"}>
            <CardContent>
              <Progress value={percent(task().progress)} accessibilityLabel={`${task().kind === "save" ? "Save" : "Export"} progress`} />
            </CardContent>
          </If>
        </Card>
      )}
    </If>
  );
}
