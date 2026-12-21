// The Help menu: Manual, Report a Bug, Check for Updates and Log, then About.
// Windows draws the application menu in the title bar, so the test can read it.
import { expect, open, test } from "nsh/test";
const shell = (storage: Record<string, string> = {}) =>
  open("../../App.tsx", { platform: "windows", width: 1280, height: 800, storage });
test("the Help menu lists the manual, bug report, update, log and about, and the links open", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  await app.press("text:Help");
  for (const name of ["Manual", "Report a Bug", "Check for Updates", "Log", "About PXStudio"]) {
    await app.waitFor(`role:menuitem[${name}]`);
  }
  await app.press("role:menuitem[Report a Bug]");
  await app.waitUntil(() => app.openedUrls().includes("https://github.com/DreamSourceLab/DSView/issues"), { timeout: 5000 });
  await app.press("text:Help");
  await app.press("role:menuitem[Check for Updates]");
  await app.waitUntil(() => app.openedUrls().includes("https://www.dreamsourcelab.com/download/"), { timeout: 5000 });
  await app.press("text:Help");
  await app.press("role:menuitem[Manual]");
  await app.waitUntil(() => app.openedUrls().length === 3, { timeout: 5000 });
}, 180000);
test("Log shows the Log panel of the bottom dock", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  expect(app.count("role:tab[Log]")).toBe(0);
  await app.press("text:Help");
  await app.press("role:menuitem[Log]");
  await app.waitFor("role:tab[Log]");
  expect(app.accessibility("role:tab[Log]")?.selected).toBe(true);
}, 180000);
test("in Chinese the Help items and the addresses follow the language", async () => {
  const app = await shell({ "pxstudio.language.v1": "zh-CN" });
  await app.waitFor("label:开始采集", { timeout: 150000 });
  await app.press("text:帮助");
  for (const name of ["用户手册", "报告问题", "检查更新", "日志", "关于 PXStudio"]) {
    await app.waitFor(`role:menuitem[${name}]`);
  }
  await app.press("role:menuitem[检查更新]");
  await app.waitUntil(() => app.openedUrls().includes("https://dreamsourcelab.cn/download/"), { timeout: 5000 });
}, 180000);
