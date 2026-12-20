// The MCP panel: the server is not in the core, so its status says so and its
// controls are off; the connect commands are copied to the clipboard.
import { expect, open, test } from "nsh/test";
import { connectCommands, copiedFor } from "./mcp";
const fixture = () => open("./testing/Fixture.tsx", { platform: "macos", width: 400, height: 760 });
test("the status says the server is not available and its controls are off", async () => {
  const app = await fixture();
  await app.waitFor("Not available");
  await app.waitFor("The server is not in the core yet");
  expect(app.accessibility("label:Enable MCP server")?.disabled).toBe(true);
  expect(app.accessibility("label:Restart MCP server")?.disabled).toBe(true);
  expect(app.accessibility("label:Open MCP web console")?.disabled).toBe(true);
});
test("each connect command is shown", async () => {
  const app = await fixture();
  for (const c of connectCommands) {
    await app.waitFor(c.tool);
    await app.waitFor(c.command);
  }
  expect(connectCommands.map((c) => c.command)).toEqual([
    "claude mcp add --transport http pxstudio http://127.0.0.1:10110",
    "codex mcp add --url http://127.0.0.1:10110 pxstudio",
    "opencode --mcp http://127.0.0.1:10110",
  ]);
});
test("Copy puts the exact command on the clipboard and says Copied", async () => {
  const app = await fixture();
  await app.waitFor("label:Copy Codex command");
  expect(app.clipboard()).toBeNull();
  await app.press("label:Copy Codex command");
  await app.waitUntil(() => app.clipboard() === connectCommands[1].command, { timeout: 5000 });
  await app.waitFor("Copied");
  // Another command replaces it.
  await app.press("label:Copy Claude Code command");
  await app.waitUntil(() => app.clipboard() === connectCommands[0].command, { timeout: 5000 });
  // "Copied" goes away again.
  await app.waitUntil(() => !app.texts().includes("Copied"), { timeout: copiedFor + 5000 });
});
