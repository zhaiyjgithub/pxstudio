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
        <Text class="flex-1 text-sm font-medium">Status</Text>
        <Badge
          label={unavailable() ? "Not available" : mcp.status().state === "running" ? "Running" : "Stopped"}
          variant="secondary"
        />
      </View>
      <If when={unavailable()}>
        <Alert icon="info">
          <AlertTitle title="The server is not in the core yet" />
          <AlertDescription description={reason()} />
        </Alert>
      </If>
      <Field>
        <View class="flex-row items-center gap-2">
          <View class="flex-1">
            <FieldLabel label="Enable MCP server" />
          </View>
          <Switch checked={false} disabled={unavailable()} accessibilityLabel="Enable MCP server" />
        </View>
        <FieldDescription label={`Serves ${address} for AI tools on this computer.`} />
      </Field>
      <View class="flex-row gap-2">
        <Button variant="outline" icon="rotate-cw" label="Restart" disabled={unavailable()} accessibilityLabel="Restart MCP server" />
        <Button variant="outline" icon="plug" label="Open Web Console" disabled={unavailable()} accessibilityLabel="Open MCP web console" />
      </View>
      <Separator />
      <View class="gap-3">
        <Text class="text-sm font-medium">Connect an AI tool</Text>
        <FieldDescription label="Run one of these in a terminal once the server is on." />
        <Each of={connectCommands} key={(c) => c.id}>
          {(c) => (
            <View class="gap-1">
              <View class="flex-row items-center gap-2">
                <Text class="flex-1 text-sm">{c().tool}</Text>
                <Button
                  variant="outline"
                  size="sm"
                  icon={mcp.copied() === c().id ? "check" : "copy"}
                  label={mcp.copied() === c().id ? "Copied" : "Copy"}
                  accessibilityLabel={`Copy ${c().tool} command`}
                  onPress={() => void mcp.copy(c()).then((ok) => ok || toast.error("The command could not be copied."))}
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
