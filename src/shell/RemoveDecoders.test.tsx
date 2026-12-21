// The Decoders panel's "Remove all decoders" button and its confirmation, on
// the demo device. It lives with the shell tests: the decoder folder's own
// files are not edited by this step (DESIGN.md, UI polish).
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";
const shell = async () => {
  try {
    const session = await App.session();
    for (const d of (await session.decoders())()) await session.removeDecoder(d.instanceId);
  } catch {
    // No core yet: nothing to clean.
  }
  return open("../../App.tsx", { platform: "macos", width: 1280, height: 800 });
};
type Shell = Awaited<ReturnType<typeof shell>>;
const add = async (app: Shell, name: string) => {
  await app.press("id:decoder:add");
  await app.waitFor("role:listbox[Decoder list]");
  await app.type("Search decoders", name);
  await app.press(`role:option[${name}]`);
  await app.waitFor("id:decoder:new");
  await app.press("id:decoder:new:add");
};
test("Remove all asks first, and removes every decoder once confirmed", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  await app.waitUntil(() => app.accessibility("label:Sample rate")?.disabled === false, { timeout: 10000 });
  const decoders = await session.decoders();
  const config = await session.sampleConfig();
  const pattern = config().pattern ?? "";
  await session.setDemoPattern("protocol");
  await session.start();
  await session.waitForCapture();
  try {
    await app.press("role:tab[Decoders]");
    await app.waitFor("id:decoder:add");
    // Nothing to remove yet.
    expect(app.enabled("id:decoder:remove-all")).toBe(false);
    await add(app, "I²C");
    await app.waitUntil(() => decoders().length === 1, { timeout: 10000 });
    await add(app, "UART");
    await app.waitUntil(() => decoders().length === 2, { timeout: 10000 });
    await app.waitFor("2 added");
    // Cancel keeps them.
    await app.press("id:decoder:remove-all");
    await app.waitFor("Remove all decoders?");
    await app.press("label:Cancel");
    await app.waitUntil(() => app.dialogs().length === 0, { timeout: 5000 });
    expect(decoders().length).toBe(2);
    // Confirm removes both.
    await app.press("id:decoder:remove-all");
    await app.waitFor("Remove all decoders?");
    await app.press("role:alertdialog >> role:button[Remove all decoders]");
    await app.waitFor("No decoders");
    // The app's own removals are not events this realm's list hears, so the panel is what is checked.
    await app.waitFor("0 added");
    expect(app.enabled("id:decoder:remove-all")).toBe(false);
  } finally {
    await session.setDemoPattern(pattern);
  }
}, 240000);
