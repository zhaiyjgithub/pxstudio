// MCP: the server inside the core (HTTP on 127.0.0.1:10110, the same port as
// PXTOOL) that AI tools use to control captures and decoders. This reads its
// state and recent calls from the core's `Mcp` module, starts, stops and
// restarts it, and offers the commands that connect a tool to it. The panel
// takes its source as a parameter so a test can stand a server in that is
// running, stopped or cannot start (a port that is taken cannot be arranged
// from here).
import { Clipboard, resource, signal, type Accessor } from "nsh";
import { Mcp, type McpCall, type McpStatus } from "pxstudio-core";
import { messageOf } from "../../store/act";
import { t } from "../../i18n";
import { toast } from "../../ui";

/** PXTOOL's port. */
export const port = 10110;
export const address = `http://127.0.0.1:${port}`;

/** What the panel shows: `unavailable` until the core has reported. */
export type McpView =
  | { state: "unavailable" }
  | { state: "stopped" }
  /** It did not start: `code` is `portInUse` or `bindFailed`; `reason` is the system's text. */
  | { state: "failed"; code: "portInUse" | "bindFailed"; reason: string }
  | { state: "running"; address: string };

/** The view of the core's status. */
export function viewOf(status: McpStatus | undefined): McpView {
  if (!status) return { state: "unavailable" };
  if (status.running) return { state: "running", address: status.address };
  if (status.reasonCode === "portInUse" || status.reasonCode === "bindFailed") {
    return { state: "failed", code: status.reasonCode, reason: status.reason };
  }
  return { state: "stopped" };
}

/** Where the panel gets the server from: the core's `Mcp` module, or a stand-in. */
export interface McpSource {
  /** `undefined` until the core has reported. */
  status: Accessor<McpStatus | undefined>;
  /** The recent calls, newest first. */
  calls: Accessor<McpCall[]>;
  start: () => Promise<void>;
  stop: () => Promise<void>;
  restart: () => Promise<void>;
}

/** The core's server. */
export function coreSource(): McpSource {
  const status = resource(() => Mcp.state());
  const calls = resource(() => Mcp.recentCalls());
  return {
    status: () => status()?.(),
    calls: () => calls()?.() ?? [],
    start: () => Mcp.start(),
    stop: () => Mcp.stop(),
    restart: () => Mcp.restart(),
  };
}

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

export type McpAction = "start" | "stop" | "restart";

export interface McpController {
  view: Accessor<McpView>;
  calls: Accessor<McpCall[]>;
  /** The action in progress, if any (its button is busy, the others off). */
  busy: Accessor<McpAction | null>;
  run: (action: McpAction) => Promise<void>;
  /** The command just copied, for a moment. */
  copied: Accessor<string | null>;
  /** Puts the command on the clipboard; resolves to whether it was written. */
  copy: (command: ConnectCommand) => Promise<boolean>;
}

/** How long "Copied" shows. */
export const copiedFor = 1500;

/** `HH:MM:SS` of a time in milliseconds since the epoch. */
export function clock(ms: number): string {
  const d = new Date(ms);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}

export function createMcp(source: McpSource = coreSource()): McpController {
  const copied = signal<string | null>(null);
  const busy = signal<McpAction | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;
  return {
    view: () => viewOf(source.status()),
    calls: source.calls,
    busy,
    run: async (action) => {
      if (busy() !== null) return;
      busy.set(action);
      try {
        await source[action]();
      } catch (e) {
        // A port that is taken shows as the status; only other failures need a word.
        if ((e as { code?: unknown } | null)?.code !== "invalidState") toast.error(messageOf(e));
      } finally {
        busy.set(null);
      }
    },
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
