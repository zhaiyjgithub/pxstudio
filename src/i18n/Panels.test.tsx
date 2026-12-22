// The waveform, Scope and Function panels in Chinese: the texts of the trace
// header menu, the waveform's context menu, the channel cards and the math
// cards follow the language saved in the settings. The core is one per
// process: the test switches to oscilloscope mode and restores logic mode and
// the functions in a `finally`.
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";
const shell = () =>
  open("../../App.tsx", { platform: "macos", width: 1280, height: 1000, storage: { "pxstudio.language.v1": "zh-CN" } });
test("trace headers, the waveform menu, Scope and Function panels speak Chinese", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  await app.waitFor("id:waveform", { timeout: 150000 });
  await app.waitUntil(() => app.accessibility("label:采样率")?.disabled === false, { timeout: 10000 });
  const config = await session.sampleConfig();
  const configs = await session.channelConfigs();
  const functions = await session.functions();
  const traces = await session.traces();
  try {
    // Logic mode: the header column and the waveform menu.
    await app.waitUntil(() => app.layout("id:trace-header:0") !== null, { timeout: 30000 });
    expect(app.layout("label:轨迹标题栏")).not.toBeNull();
    const first = traces().find((t) => t.enabled)!;
    await app.rightClick(`id:trace-header:${first.index}`);
    const items = (app.menu() ?? []).map((m) => m.label);
    expect(items).toContain("重命名");
    expect(items).toContain("高度 > 8X");
    expect(items).toContain("高度 > 自动");
    expect(items).toContain("重置高度");
    expect(items).toContain("重置所有高度");
    await app.chooseMenuItem("重置所有高度");
    await app.rightClick("id:waveform");
    const wave = (app.menu() ?? []).map((m) => m.label);
    expect(wave).toContain("添加 X 光标");
    expect(wave).toContain("缩放至适合窗口");
    await app.chooseMenuItem("缩放至适合窗口");
    // Oscilloscope mode: the channel cards, the measurements and the math cards.
    await session.setWorkMode("dso");
    await app.waitUntil(() => config().workMode === "dso", { timeout: 10000 });
    await app.press("role:tab[示波器]");
    await app.waitFor("id:scope:panel", { timeout: 10000 });
    const ch = configs()[0].index;
    await app.waitFor(`label:通道 ${ch} 的每格电压`);
    await app.waitFor(`label:通道 ${ch} 的偏移`);
    await app.waitFor(`label:通道 ${ch} 的耦合`);
    await app.waitFor(`label:通道 ${ch} 的探头衰减`);
    await app.waitFor("label:测量");
    await app.waitFor("频率");
    await app.waitFor("峰峰值");
    expect(app.count("text:Peak to peak")).toBe(0);
    await app.press("role:tab[函数]");
    await app.waitFor("id:function:panel", { timeout: 10000 });
    await app.waitUntil(() => functions().math.available, { timeout: 10000 });
    for (const label of ["启用数学运算", "启用 FFT", "启用李萨如图", "数学运算类型", "FFT 窗函数", "FFT Y 轴", "李萨如图 X 通道", "李萨如图比例"]) {
      await app.waitFor(`label:${label}`);
    }
    await app.press("label:启用数学运算");
    await app.waitUntil(() => functions().math.enabled, { timeout: 10000 });
    await app.waitFor("id:trace-header:math", { timeout: 5000 });
    expect(app.count("label:轨迹标题 数学运算")).toBe(1);
    await app.press("label:数学运算类型");
    await app.waitFor("role:option[减]");
    await app.keyboard.press("escape");
  } finally {
    const fn = functions();
    if (fn.math.enabled) await session.setMath({ enabled: false }).catch(() => {});
    if (config().workMode !== "logic") {
      await session.setWorkMode("logic");
      await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
    }
  }
}, 240000);
