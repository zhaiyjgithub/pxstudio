// MCP: PXTOOL runs an MCP server inside the app (HTTP on 127.0.0.1:10110) that
// AI tools use to control captures and decoders. The bridge to the core has no
// such server, so there is nothing to start, stop or show the status of: this
// reports "not available" with its reason, and offers what needs no server, the
// commands that connect a tool to it. The rest is a request to the core (DESIGN.md, MCP).
import { Clipboard, signal, type Accessor } from "nsh";
import { t } from "../../i18n";
/** PXTOOL's port. */
export const port = 10110;
export const address = `http://127.0.0.1:${port}`;
export type McpStatus =
  | { state: "unavailable"; reason: string }
  | { state: "stopped" }
  | { state: "running"; address: string };
export interface ConnectCommand {
  id: string;
  /** The tool the command is for. */
  tool: string;
  command: string;
}
/** PXTOOL's three connect commands, for the server named `pxtool` there and `pxstudio` here. */
export const connectCommands: ConnectCommand[] = [
  { id: "claude", tool: "Claude Code", command: `claude mcp add --transport http pxstudio ${address}` },
  { id: "codex", tool: "Codex", command: `codex mcp add --url ${address} pxstudio` },
  { id: "opencode", tool: "OpenCode", command: `opencode --mcp ${address}` },
];
/** What the server is doing; always unavailable until the core has a server. */
export const mcpStatus = (): McpStatus => ({
  state: "unavailable",
  get reason() {
    return t("mcp.reason");
  },
});
export interface Mcp {
  status: Accessor<McpStatus>;
  /** The command just copied, for a moment. */
  copied: Accessor<string | null>;
  /** Puts the command on the clipboard; resolves to whether it was written. */
  copy: (command: ConnectCommand) => Promise<boolean>;
}
/** How long "Copied" shows. */
export const copiedFor = 1500;
export function createMcp(): Mcp {
  const copied = signal<string | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;
  return {
    status: mcpStatus,
    copied,
    copy: async (c) => {
      const result = await Clipboard.writeText(c.command);
      if (result === "failed") return false;
      copied.set(c.id);
      if (timer) clearTimeout(timer);
      timer = setTimeout(() => copied.set(null), copiedFor);
      return true;
    },
  };
}
