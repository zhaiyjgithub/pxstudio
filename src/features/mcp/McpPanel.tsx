// The MCP sidebar panel (PXTOOL's "MCP Server" tab): the server's status and
// switch, and the commands that connect an AI tool to it. The core has no
// server yet, so the status says so and the controls that need one are off,
// each with its reason; the commands can be copied now.
import { Scroll, Text, View } from "nsh";
import {
  Alert,
  AlertDescription,
  AlertTitle,
  Badge,
  Button,
  Field,
  FieldDescription,
  FieldLabel,
  Separator,
  Switch,
  toast,
} from "../../ui";
import { t } from "../../i18n";
import { address, connectCommands, createMcp } from "./mcp";
export function McpPanel() {
  const mcp = createMcp();
  const unavailable = () => mcp.status().state === "unavailable";
  const reason = () => {
    const s = mcp.status();
    return s.state === "unavailable" ? s.reason : "";
  };
  return (
    <Scroll class="flex-1" contentClass="gap-4 p-3">
      <View class="flex-row items-center gap-2">
        <Text class="flex-1 text-sm font-medium">{t("mcp.status")}</Text>
        <Badge
          label={unavailable() ? t("mcp.unavailable") : mcp.status().state === "running" ? t("mcp.running") : t("mcp.stopped")}
          variant="secondary"
        />
      </View>
      <If when={unavailable()}>
        <Alert icon="info">
          <AlertTitle title={t("mcp.notInCore")} />
          <AlertDescription description={reason()} />
        </Alert>
      </If>
      <Field>
        <View class="flex-row items-center gap-2">
          <View class="flex-1">
            <FieldLabel label={t("mcp.enable")} />
          </View>
          <Switch checked={false} disabled={unavailable()} accessibilityLabel={t("mcp.enable")} />
        </View>
        <FieldDescription label={t("mcp.serves", { address })} />
      </Field>
      <View class="flex-row gap-2">
        <Button variant="outline" icon="rotate-cw" label={t("mcp.restart")} disabled={unavailable()} accessibilityLabel={t("mcp.restartLabel")} />
        <Button variant="outline" icon="plug" label={t("mcp.console")} disabled={unavailable()} accessibilityLabel={t("mcp.consoleLabel")} />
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
    </Scroll>
  );
}
