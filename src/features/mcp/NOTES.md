# MCP

The MCP sidebar panel (`src/features/mcp/`). PXTOOL reference: `pv/dock/mcpcontroldock.cpp`, `pv/api/mcp_transport.cpp`,
`docs/superpowers/specs/2026-06-15-pxtool-mcp-design.md` (DSView repo).

PXTOOL runs an MCP server in the app (HTTP on `127.0.0.1:10110`, JSON-RPC, protocol `2025-03-26`) with tools for
devices, capture, analyzers and export. The bridge has no server, so this panel shows what needs none and says
what is missing. Nothing fakes a running server.

## Motion inventory

| Change | Motion | Reduced motion |
| --- | --- | --- |
| Copy pressed | The button's icon and label change to a check and "Copied" for 1.5 s: no animation, a state change | Same |
| Status badge | No motion: it never changes until the core has a server | Same |
| Panel shown | The sidebar's own show and hide (shell) | Shell's |

## Redesigns

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Group boxes "Web Console" and "Connect AI Tool" | A status row, an Enable switch with Restart and Web Console buttons, then one row per tool with its command and a Copy button | One column in the sidebar's width; each control says why it is off (an Alert explains it once). |
| The server starts on its own | An Enable switch, off | The server is local network access; the user decides. Needs core to do anything. |
| The server is named `pxtool` in the commands | `pxstudio` | The product name. |

## Parity

| PXTOOL function | Status | Note |
| --- | --- | --- |
| Server start, stop, restart, status | needs core | The panel shows "Not available"; Enable, Restart and Open Web Console are disabled. |
| Web Console (`http://127.0.0.1:10110/`) | needs core | The address is shown in text; the button is off. |
| Token and default off | needs core | PXTOOL has no token; the NSH design asks the server to be off by default and to take a token. |
| Connect commands for Claude Code, Codex, OpenCode | done | With a Copy button (`Clipboard.writeText`); "Copied" shows for 1.5 s; a failed write toasts an error. |
| MCP tools (devices, capture, analyzers, export) | needs core | They belong to the server. |

## Open points

- Requests for the orchestrator: an MCP server API on the core (start, stop, status, port, token, the tools) that the panel can read as `McpStatus` (`mcp.ts` already has the running and stopped states).
