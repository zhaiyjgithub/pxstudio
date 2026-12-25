// The MCP sidebar panel (PXTOOL's "MCP Server" tab): whether the server runs
// and where, or why it does not; Start, Stop and Restart; the commands that
// connect an AI tool; and the calls it has served lately. The motion
// inventory and what was redesigned are in NOTES.md.
import { Scroll, Text, View } from "nsh";
import {
  Alert,
  AlertDescription,
  AlertTitle,
  Button,
  DataTable,
  type DataTableColumn,
  FieldDescription,
  motionClass,
  Separator,
  toast,
} from "../../ui";
import { t } from "../../i18n";
import { clock, connectCommands, createMcp, type McpAction, type McpSource, port } from "./mcp";

interface Row {
  time: string;
  tool: string;
  result: string;
  ms: string;
}

const columns = (): DataTableColumn[] => [
  { key: "time", title: t("mcp.colTime"), width: 72 },
  { key: "tool", title: t("mcp.colTool"), width: 120, grow: 1 },
  { key: "result", title: t("mcp.colResult"), width: 110 },
  { key: "ms", title: t("mcp.colMs"), width: 56 },
];

export function McpPanel(props: { source?: McpSource }) {
  const mcp = createMcp(props.source);
  const view = () => mcp.view();
  const running = () => view().state === "running";
  const unavailable = () => view().state === "unavailable";
  const served = () => {
    const v = view();
    return v.state === "running" ? v.address : "";
  };
  const failure = () => {
    const v = view();
    return v.state === "failed" ? v : null;
  };
  const title = () => {
    switch (view().state) {
      case "running":
        return t("mcp.running");
      case "unavailable":
        return t("mcp.unavailable");
      default:
        return t("mcp.stopped");
    }
  };
  // Static class strings, so the build's class check sees them.
  const dot = () => {
    switch (view().state) {
      case "running":
        return "bg-success";
      case "failed":
        return "bg-destructive";
      default:
        return "bg-muted-foreground";
    }
  };
  const rows = (): Row[] =>
    mcp.calls().map((c) => ({
      time: clock(c.time),
      tool: c.tool,
      result: c.ok ? t("mcp.ok") : c.errorCode,
      ms: String(Math.round(c.ms)),
    }));
  // The button for an action: busy while it runs, off while another does or the core has not reported.
  const action = (a: McpAction, label: string, accessibilityLabel: string, icon: "play" | "square" | "rotate-cw", enabled: boolean) => (
    <Button
      variant="outline"
      icon={icon}
      label={label}
      accessibilityLabel={accessibilityLabel}
      busy={mcp.busy() === a}
      disabled={unavailable() || !enabled || (mcp.busy() !== null && mcp.busy() !== a)}
      onPress={() => void mcp.run(a)}
    />
  );
  return (
    <Scroll class="flex-1" contentClass="gap-4 p-3">
      <View class="gap-1">
        <View class="flex-row items-center gap-2">
          <View class={`size-2 rounded-full ${dot()} ${motionClass.wash}`} />
          <Text class="flex-1 text-sm font-medium">{title()}</Text>
        </View>
        <If when={running()}>
          <View selectable>
            <Text class="text-xs text-muted-foreground">{t("mcp.serves", { address: served() })}</Text>
          </View>
        </If>
        <If when={view().state === "stopped"}>
          <FieldDescription label={t("mcp.stoppedHelp")} />
        </If>
        <If when={unavailable()}>
          <FieldDescription label={t("mcp.reason")} />
        </If>
      </View>
      <If when={failure() !== null}>
        <Alert variant="destructive" icon="circle-alert">
          <AlertTitle title={failure()?.code === "portInUse" ? t("mcp.portInUse", { port }) : t("mcp.bindFailed")} />
          <AlertDescription
            description={`${failure()?.code === "portInUse" ? t("mcp.portInUseHelp") : t("mcp.bindFailedHelp")} ${t("mcp.details", { reason: failure()?.reason ?? "" })}`}
          />
        </Alert>
      </If>
      <View class="flex-row gap-2">
        {action("start", t("mcp.start"), t("mcp.startLabel"), "play", !running())}
        {action("stop", t("mcp.stop"), t("mcp.stopLabel"), "square", running())}
        {action("restart", t("mcp.restart"), t("mcp.restartLabel"), "rotate-cw", true)}
      </View>
      <Separator />
      <View class="gap-3">
        <Text class="text-sm font-medium">{t("mcp.connect")}</Text>
        <FieldDescription label={t("mcp.connectHelp")} />
        <Each of={connectCommands} key={(c) => c.id}>
          {(c) => (
            <View class="gap-1">
              <View class="flex-row items-center gap-2">
                <Text class="flex-1 text-sm">{c().tool}</Text>
                <Button
                  variant="outline"
                  size="sm"
                  icon={mcp.copied() === c().id ? "check" : "copy"}
                  label={mcp.copied() === c().id ? t("mcp.copied") : t("common.copy")}
                  accessibilityLabel={t("mcp.copyCommand", { tool: c().tool })}
                  onPress={() => void mcp.copy(c()).then((ok) => ok || toast.error(t("mcp.copyFailed")))}
                />
              </View>
              <View selectable>
                <Text class="text-xs text-muted-foreground">{c().command}</Text>
              </View>
            </View>
          )}
        </Each>
      </View>
      <Separator />
      <View class="gap-2">
        <Text class="text-sm font-medium">{t("mcp.calls")}</Text>
        <View class="h-64">
          <DataTable<Row>
            accessibilityLabel={t("mcp.callsLabel")}
            class="flex-1"
            columns={columns()}
            data={rows()}
            rowCount={rows().length}
            columnSelectable={false}
            emptyText={t("mcp.callsEmpty")}
          />
        </View>
      </View>
    </Scroll>
  );
}
