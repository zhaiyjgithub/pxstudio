// AppMenuBar: the application menu as a bar on Windows and Linux, nothing
// on macOS; menus open by pointer and keyboard.
import { expect, open, test } from "nsh/test";

const fixture = (platform: "windows" | "linux" | "macos") =>
  open("./testing/Fixture.tsx", { platform, width: 600, height: 400, storage: { fixture: "menubar" } });

test("on Windows it shows the application menu and runs its items", async () => {
  const app = await fixture("windows");
  await app.waitFor("File");
  expect(app.count("Capture")).toBe(1);
  await app.press("File");
  await app.waitFor("role:menuitem[Export]");
  await app.press("role:menuitem[Export]");
  await app.waitFor("Chosen: Export");
});

test("on Linux the keyboard opens a menu and Escape closes it", async () => {
  const app = await fixture("linux");
  await app.waitFor("File");
  await app.keyboard.press("tab");
  await app.keyboard.press("down");
  await app.waitFor("role:menuitem[Open]");
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.count("role:menuitem[Open]") === 0);
});

test("on macOS it draws nothing (the system menu bar shows the menu)", async () => {
  const app = await fixture("macos");
  await app.waitFor("Chosen: none");
  expect(app.count("File")).toBe(0);
});
