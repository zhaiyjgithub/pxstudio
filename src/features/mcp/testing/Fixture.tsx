// The MCP panel alone in a window, for its tests: a stand-in for the core's
// server that a test can move between running, stopped and "port in use"
// (the real one binds a port the test cannot make taken), with calls the test
// adds. Start, Stop and Restart each take a moment, so the busy state shows.
// Not part of the app.
import { mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import type { McpCall, McpStatus } from "pxstudio-core";
import { loadLanguage } from "../../../i18n/language";
import { Button, Toaster } from "../../../ui";
import { McpPanel } from "../McpPanel";
import type { McpSource } from "../mcp";

const running: McpStatus = { running: true, address: "http://127.0.0.1:10110", reasonCode: "", reason: "" };
const stopped: McpStatus = { running: false, address: "", reasonCode: "", reason: "" };
const taken: McpStatus = {
  running: false,
  address: "",
  reasonCode: "portInUse",
  reason: "127.0.0.1:10110: Address already in use (os error 48)",
};
const wait = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

function Fixture() {
  void loadLanguage();
  const status = signal<McpStatus | undefined>(running);
  const calls = signal<McpCall[]>([]);
  const log = signal<string[]>([]);
  // What a start does next: it works, or the port is taken.
  const portTaken = signal(false);
  const note = (what: string) => log.set([...log(), what]);
  const source: McpSource = {
    status,
    calls,
    start: async () => {
      note("start");
      await wait(400);
      if (portTaken()) {
        status.set(taken);
        throw Object.assign(new Error("portInUse"), { code: "invalidState" });
      }
      status.set(running);
    },
    stop: async () => {
      note("stop");
      await wait(400);
      status.set(stopped);
    },
    restart: async () => {
      note("restart");
      await wait(400);
      status.set(portTaken() ? taken : running);
    },
  };
  const addCall = (tool: string, ok: boolean, errorCode: string) =>
    calls.set([{ time: Date.UTC(2026, 0, 2, 3, 4, 5) + calls().length * 1000, tool, ok, errorCode, ms: 12.4, args: "" }, ...calls()]);
  return (
    <View class="flex-1 bg-background text-foreground">
      <View class="flex-row flex-wrap gap-2 p-2">
        <Button label="Take the port" variant="outline" size="sm" onPress={() => portTaken.set(true)} />
        <Button label="Free the port" variant="outline" size="sm" onPress={() => portTaken.set(false)} />
        <Button label="Port taken now" variant="outline" size="sm" onPress={() => status.set(taken)} />
        <Button label="Core not ready" variant="outline" size="sm" onPress={() => status.set(undefined)} />
        <Button label="Add ok call" variant="outline" size="sm" onPress={() => addCall("get_devices", true, "")} />
        <Button label="Add failed call" variant="outline" size="sm" onPress={() => addCall("start_capture", false, "missingDevice")} />
      </View>
      <Text class="px-2 text-xs">{`Calls to the server: ${log().join(",")}`}</Text>
      <McpPanel source={source} />
      <Toaster />
    </View>
  );
}

mount(() => <Window id="main">{Fixture}</Window>);
