// The MCP panel: the server's state (running, stopped, port in use, not yet
// reported), Start, Stop and Restart with their busy state, the connect
// commands and the recent calls. The server is the fixture's stand-in (see
// testing/Fixture.tsx); the real one is tested in the core crate.
import { expect, open, test } from "nsh/test";
import { clock, connectCommands, copiedFor, viewOf } from "./mcp";

const fixture = () => open("./testing/Fixture.tsx", { platform: "macos", width: 420, height: 900 });

test("a running server shows its address and offers Stop and Restart, not Start", async () => {
  const app = await fixture();
  await app.waitFor("Running");
  await app.waitFor("Serves http://127.0.0.1:10110 for AI tools on this computer.");
  expect(app.accessibility("label:Start MCP server")?.disabled).toBe(true);
  expect(app.accessibility("label:Stop MCP server")?.disabled).toBe(false);
  expect(app.accessibility("label:Restart MCP server")?.disabled).toBe(false);
});

test("Stop stops it, with a busy button meanwhile, and Start brings it back", async () => {
  const app = await fixture();
  await app.waitFor("Running");
  await app.press("label:Stop MCP server");
  await app.waitUntil(() => app.accessibility("label:Stop MCP server")?.busy === true, { timeout: 5000 });
  // The other buttons wait for it.
  expect(app.accessibility("label:Restart MCP server")?.disabled).toBe(true);
  await app.waitFor("Stopped");
  await app.waitFor("The server is off. AI tools cannot connect until you start it.");
  expect(app.texts().join(" ")).not.toContain("Serves http://");
  expect(app.accessibility("label:Start MCP server")?.disabled).toBe(false);
  expect(app.accessibility("label:Stop MCP server")?.disabled).toBe(true);
  await app.press("label:Start MCP server");
  await app.waitUntil(() => app.accessibility("label:Start MCP server")?.busy === true, { timeout: 5000 });
  await app.waitFor("Running");
  expect(app.accessibility("label:Start MCP server")?.disabled).toBe(true);
  await app.waitFor("Calls to the server: stop,start");
});

test("Restart goes through the same busy state and ends running", async () => {
  const app = await fixture();
  await app.waitFor("Running");
  await app.press("label:Restart MCP server");
  await app.waitUntil(() => app.accessibility("label:Restart MCP server")?.busy === true, { timeout: 5000 });
  await app.waitFor("Calls to the server: restart");
  await app.waitUntil(() => app.accessibility("label:Restart MCP server")?.busy !== true, { timeout: 5000 });
  await app.waitFor("Running");
});

test("a port that is in use is shown as the reason, and Start can be tried again", async () => {
  const app = await fixture();
  await app.waitFor("Running");
  await app.press("label:Stop MCP server");
  await app.waitFor("Stopped");
  await app.press("label:Take the port");
  await app.press("label:Start MCP server");
  await app.waitFor("Port 10110 is in use");
  await app.waitFor("Stopped");
  expect(app.texts().join(" ")).toContain("Address already in use");
  // The failure is the status, not a toast.
  expect(app.texts()).not.toContain("The server could not be changed.");
  // Start stays available, and works once the port is free.
  await app.press("label:Free the port");
  await app.press("label:Start MCP server");
  await app.waitFor("Running");
  expect(app.texts().join(" ")).not.toContain("Port 10110 is in use");
});

test("until the core reports, the status says so and the buttons are off", async () => {
  const app = await fixture();
  await app.press("label:Core not ready");
  await app.waitFor("Not available");
  await app.waitFor("The core has not reported the server's state yet.");
  for (const label of ["Start MCP server", "Stop MCP server", "Restart MCP server"]) {
    expect(app.accessibility(`label:${label}`)?.disabled).toBe(true);
  }
});

test("the recent calls are listed newest first with their result", async () => {
  const app = await fixture();
  await app.waitFor("label:Recent MCP calls");
  await app.waitFor("No calls yet. What AI tools ask for shows up here.");
  await app.press("label:Add ok call");
  await app.press("label:Add failed call");
  await app.waitFor("start_capture");
  await app.waitFor("missingDevice");
  await app.waitFor("get_devices");
  await app.waitFor("OK");
  const texts = app.texts();
  expect(texts.indexOf("start_capture")).toBeLessThan(texts.indexOf("get_devices"));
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

test("the core's status becomes the view", () => {
  expect(viewOf(undefined)).toEqual({ state: "unavailable" });
  expect(viewOf({ running: true, address: "http://127.0.0.1:10110", reasonCode: "", reason: "" })).toEqual({
    state: "running",
    address: "http://127.0.0.1:10110",
  });
  expect(viewOf({ running: false, address: "", reasonCode: "", reason: "" })).toEqual({ state: "stopped" });
  expect(viewOf({ running: false, address: "", reasonCode: "portInUse", reason: "taken" })).toEqual({
    state: "failed",
    code: "portInUse",
    reason: "taken",
  });
  expect(viewOf({ running: false, address: "", reasonCode: "bindFailed", reason: "no" }).state).toBe("failed");
});

test("a call's time reads as hours, minutes and seconds", () => {
  expect(clock(new Date(2026, 0, 2, 3, 4, 5).getTime())).toBe("03:04:05");
});
