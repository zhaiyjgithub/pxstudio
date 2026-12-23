// A decoder card's failure line: out of memory is the app's text in the
// app's language (PXTOOL's tr("Out of Memory")); another failure shows the
// decoder's own message. On decoder states a fixture sets.
import { expect, open, test } from "nsh/test";
const fixture = (language: string) =>
  open("./testing/CardFixture.tsx", { platform: "macos", width: 600, height: 500, storage: { "pxstudio.language.v1": language } });
test("out of memory reads 内存不足 in Chinese", async () => {
  const app = await fixture("zh-CN");
  await app.waitFor("id:decoder:oom:error");
  await app.waitFor("内存不足");
  expect(app.texts()).not.toContain("Out of memory");
  // Both failures carry the error badge, in Chinese.
  expect(app.count("错误")).toBe(2);
  // The decoder's own message is shown as it is.
  expect(app.texts()).toContain("decoder message");
});
test("out of memory reads Out of memory in English", async () => {
  const app = await fixture("en");
  await app.waitFor("id:decoder:oom:error");
  await app.waitFor("Out of memory");
  expect(app.texts()).not.toContain("内存不足");
  expect(app.count("Error")).toBe(2);
});
