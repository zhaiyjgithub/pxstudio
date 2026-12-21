// The Trigger panel and the trigger state while capturing, on the demo
// device. The core is one per process: tests run in order and put back
// what they change (the trigger, the work mode, the collect mode).
import { expect, open, test } from "nsh/test";
import { App, type LogicTrigger } from "pxstudio-core";
import { clampPosition, parseHex, showHex } from "./pattern";

type Session = Awaited<ReturnType<typeof App.session>>;
type Shell = Awaited<ReturnType<typeof open>>;

const shell = () => open("../../../App.tsx", { platform: "macos", width: 1280, height: 1000 });

// The trigger a test starts from: simple, no condition.
const reset = async (session: Session) => {
  const state = (await session.trigger())();
  if (!state.capabilities.logic) return;
  const n = state.capabilities.channels;
  const clean: LogicTrigger = {
    ...state.logic,
    enabled: false,
    position: 1,
    mode: "simple",
    simple: "X".repeat(n),
    stages: [
      { value0: "X".repeat(n), value1: "X".repeat(n), inv0: false, inv1: false, logic: "and", contiguous: false, count: 1 },
    ],
  };
  await session.setLogicTrigger(clean);
};

const ready = async (app: Shell) => {
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  await app.waitUntil(() => app.accessibility("label:Sample rate")?.disabled === false, { timeout: 10000 });
  // A test that failed in oscilloscope mode left it there.
  const config = await session.sampleConfig();
  if (config().workMode !== "logic") {
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic", { timeout: 10000 });
  }
  await reset(session);
  const trigger = await session.trigger();
  const capture = await session.capture();
  return { session, trigger, capture };
};

const openTrigger = async (app: Shell) => {
  await app.press("role:tab[Trigger]");
  await app.waitUntil(() => app.accessibility("role:tab[Trigger]")?.selected === true);
  await app.waitFor("id:trigger:panel");
};

test("the panel shows the logic trigger: position, types and a condition per channel", async () => {
  const app = await shell();
  const { trigger } = await ready(app);
  await openTrigger(app);
  expect(trigger().capabilities.logic).toBe(true);
  expect(app.accessibility("label:Trigger position")).not.toBeNull();
  expect(app.accessibility("label:Trigger position slider")).not.toBeNull();
  expect(app.accessibility("role:tablist[Trigger type]")).not.toBeNull();
  expect(app.accessibility("role:tab[Simple]")?.selected).toBe(true);
  // The demo offers the advanced trigger.
  expect(app.accessibility("role:tab[Advanced]")?.disabled).not.toBe(true);
  expect(app.count("id:trigger:channel:0")).toBe(1);
  expect(app.count("label:Trigger condition of channel 15")).toBe(1);
  await app.waitFor("None: captures start at once");
  expect(app.accessibility("id:trigger:clear")?.disabled).toBe(true);
}, 180000);

test("a channel condition is set in the core, counted and cleared", async () => {
  const app = await shell();
  const { session, trigger } = await ready(app);
  await openTrigger(app);
  await app.press("label:Trigger condition of channel 0");
  await app.press("role:option[Rising]");
  await app.waitUntil(() => trigger().logic.simple[0] === "R", { timeout: 5000 });
  expect(trigger().logic.enabled).toBe(true);
  await app.press("label:Trigger condition of channel 3");
  await app.press("role:option[High]");
  await app.waitUntil(() => trigger().logic.simple.startsWith("RXX1"), { timeout: 5000 });
  await app.waitFor("2 set");
  await app.press("id:trigger:clear");
  await app.waitUntil(() => !/[^X]/.test(trigger().logic.simple), { timeout: 5000 });
  await app.waitFor("None: captures start at once");
  await reset(session);
}, 180000);

test("the trigger position is typed and stays in the device's range", async () => {
  const app = await shell();
  const { session, trigger } = await ready(app);
  await openTrigger(app);
  await app.clear("label:Trigger position");
  await app.type("label:Trigger position", "25");
  await app.waitUntil(() => trigger().logic.position === 25, { timeout: 5000 });
  // Past the maximum the field asks for the maximum.
  const max = trigger().capabilities.maxPosition;
  await app.clear("label:Trigger position");
  await app.type("label:Trigger position", "99");
  await app.waitUntil(() => trigger().logic.position === max, { timeout: 5000 });
  await reset(session);
}, 180000);

test("the advanced trigger: stages are added, edited and removed", async () => {
  const app = await shell();
  const { session, trigger } = await ready(app);
  await openTrigger(app);
  await app.press("role:tab[Advanced]");
  await app.waitUntil(() => trigger().logic.mode === "advanced", { timeout: 5000 });
  await app.waitFor("id:trigger:stage:0");
  expect(app.accessibility("label:Remove stage 1")?.disabled).toBe(true);
  await app.press("id:trigger:add-stage");
  await app.waitUntil(() => trigger().logic.stages.length === 2, { timeout: 5000 });
  await app.waitFor("id:trigger:stage:1");
  // A pattern: channel 0 first, shorter ones padded with X.
  await app.clear("label:Stage 1 pattern A");
  await app.type("label:Stage 1 pattern A", "1r");
  await app.waitUntil(() => trigger().logic.stages[0].value0.startsWith("1RXX"), { timeout: 5000 });
  // An invalid symbol is said and not applied.
  await app.type("label:Stage 1 pattern A", "z");
  await app.waitFor("Use 0, 1, X, R, F or C, one per channel.");
  expect(trigger().logic.stages[0].value0.startsWith("1RXX")).toBe(true);
  await app.press("label:Stage 1 pattern A must not match");
  await app.waitUntil(() => trigger().logic.stages[0].inv0 === true, { timeout: 5000 });
  await app.press("label:Stage 2 combination");
  await app.press("role:option[Or]");
  await app.waitUntil(() => trigger().logic.stages[1].logic === "or", { timeout: 5000 });
  await app.clear("label:Stage 2 count");
  await app.type("label:Stage 2 count", "7");
  await app.waitUntil(() => trigger().logic.stages[1].count === 7, { timeout: 5000 });
  await app.press("label:Stage 2 contiguous");
  await app.waitUntil(() => trigger().logic.stages[1].contiguous === true, { timeout: 5000 });
  await app.press("label:Remove stage 2");
  await app.waitUntil(() => trigger().logic.stages.length === 1, { timeout: 5000 });
  await app.press("role:tab[Simple]");
  await app.waitUntil(() => trigger().logic.mode === "simple", { timeout: 5000 });
  await reset(session);
}, 180000);

test("the serial trigger: flags, data channel, value and bits", async () => {
  const app = await shell();
  const { session, trigger } = await ready(app);
  await openTrigger(app);
  await app.press("role:tab[Serial]");
  await app.waitUntil(() => trigger().logic.mode === "serial", { timeout: 5000 });
  await app.clear("label:Start flag");
  await app.type("label:Start flag", "F");
  await app.waitUntil(() => trigger().logic.serial.start.startsWith("FX"), { timeout: 5000 });
  await app.clear("label:Clock flag");
  await app.type("label:Clock flag", "XR");
  await app.waitUntil(() => trigger().logic.serial.clock.startsWith("XRX"), { timeout: 5000 });
  await app.press("label:Data channel");
  await app.press("role:option >> nth=2");
  await app.waitUntil(() => trigger().logic.serial.dataChannel === 2, { timeout: 5000 });
  await app.clear("label:Data bits");
  await app.type("label:Data bits", "12");
  await app.waitUntil(() => trigger().logic.serial.bits === 12, { timeout: 5000 });
  await reset(session);
}, 180000);

test("while a logic capture with a trigger runs, the panel locks and the status bar says where the trigger is", async () => {
  const app = await shell();
  const { session, trigger, capture } = await ready(app);
  await openTrigger(app);
  await app.press("label:Trigger condition of channel 0");
  await app.press("role:option[Rising]");
  await app.waitUntil(() => trigger().logic.simple[0] === "R", { timeout: 5000 });
  // Repeat mode keeps the demo capturing until it is stopped.
  await session.setCollectMode("repeat");
  await app.press("label:Start Capture");
  await app.waitFor("label:Stop Capture", { timeout: 10000 });
  await app.waitFor("The trigger is locked while capturing.", { timeout: 10000 });
  expect(app.accessibility("label:Trigger condition of channel 0")?.disabled).toBe(true);
  expect(app.accessibility("role:tab[Advanced]")?.disabled).toBe(true);
  await app.waitUntil(() => capture().triggerPhase !== "none", { timeout: 10000 });
  await app.waitFor("id:status:trigger");
  expect(app.texts().some((t) => t === "Waiting for trigger" || t === "Triggered")).toBe(true);
  expect(app.count("id:trigger:phase")).toBe(1);
  await app.press("label:Stop Capture");
  await app.waitUntil(() => app.accessibility("label:Sample rate")?.disabled === false, { timeout: 20000 });
  await app.waitUntil(() => app.count("id:status:trigger") === 0, { timeout: 10000 });
  expect(app.accessibility("label:Trigger condition of channel 0")?.disabled).not.toBe(true);
  await session.setCollectMode("single");
  await reset(session);
}, 180000);

test("in oscilloscope mode the panel sets the DSO trigger, also while the scope runs", async () => {
  const app = await shell();
  const { session, trigger, capture } = await ready(app);
  await openTrigger(app);
  const config = await session.sampleConfig();
  await session.setWorkMode("dso");
  await app.waitUntil(() => config().workMode === "dso" && trigger().capabilities.dso, { timeout: 10000 });
  await app.waitFor("label:Trigger source");
  expect(app.count("role:tablist[Trigger type]")).toBe(0);
  await app.press("label:Trigger source");
  await app.press("role:option[Channel 0]");
  await app.waitUntil(() => trigger().dso.source === "ch0", { timeout: 5000 });
  await app.clear("label:Trigger position");
  await app.type("label:Trigger position", "40");
  await app.waitUntil(() => trigger().dso.position === 40, { timeout: 5000 });
  // The oscilloscope demo captures until it is stopped; its trigger stays editable.
  await app.press("label:Start Capture");
  await app.waitFor("label:Stop Capture", { timeout: 10000 });
  await app.waitUntil(() => capture().triggerPhase !== "none", { timeout: 10000 });
  await app.waitFor("id:status:trigger");
  expect(app.count("id:trigger:locked")).toBe(0);
  await app.press("label:Trigger slope");
  await app.press("role:option[Falling edge]");
  await app.waitUntil(() => trigger().dso.slope === "falling", { timeout: 5000 });
  // Auto has no trigger to wait for.
  await app.press("label:Trigger source");
  await app.press("role:option[Auto (no trigger)]");
  await app.waitUntil(() => trigger().dso.source === "auto", { timeout: 5000 });
  await app.waitUntil(() => capture().triggerPhase === "auto", { timeout: 10000 });
  // A stop right after a DSO start can hang the demo (DESIGN.md, Trigger open points); its first frame has come by now.
  await app.waitUntil(() => capture().haveData, { timeout: 10000 });
  await app.press("label:Stop Capture");
  await app.waitUntil(() => app.accessibility("label:Start Capture")?.disabled === false, { timeout: 20000 });
  await session.setDsoTrigger({ ...trigger().dso, slope: "rising" });
  await session.setWorkMode("logic");
  await app.waitUntil(() => config().workMode === "logic" && trigger().capabilities.logic, { timeout: 10000 });
  await app.waitFor("role:tablist[Trigger type]");
}, 180000);

test("the DSO trigger level is set in the form and Auto set needs a running scope", async () => {
  const app = await shell();
  const { session, trigger, capture } = await ready(app);
  await openTrigger(app);
  const config = await session.sampleConfig();
  await session.setWorkMode("dso");
  try {
    await app.waitUntil(() => config().workMode === "dso" && trigger().capabilities.dso, { timeout: 10000 });
    await app.waitFor("label:Trigger level");
    expect(app.accessibility("label:Auto set")?.disabled).toBe(true);
    const { levelMin, levelMax, level } = trigger().dso;
    expect(levelMin).toBeLessThan(levelMax);
    const target = Math.round(level + (levelMax - level) / 2);
    await app.clear("label:Trigger level");
    await app.type("label:Trigger level", String(target));
    await app.waitUntil(() => Math.abs(trigger().dso.level - target) < (levelMax - levelMin) / 100, { timeout: 5000 });
    await app.press("label:Start Capture");
    await app.waitFor("label:Stop Capture", { timeout: 10000 });
    await app.waitUntil(() => capture().haveData, { timeout: 15000 });
    await app.waitUntil(() => app.accessibility("label:Auto set")?.disabled === false, { timeout: 5000 });
    await app.press("label:Stop Capture");
    await app.waitUntil(() => app.accessibility("label:Start Capture")?.disabled === false, { timeout: 20000 });
  } finally {
    if (capture().state === "recording") await session.stop();
    await session.setWorkMode("logic");
    await app.waitUntil(() => config().workMode === "logic" && trigger().capabilities.logic, { timeout: 20000 });
  }
}, 180000);

test("a DSO setting the device refuses shows the core's message in a toast", async () => {
  const app = await shell();
  const { session, trigger } = await ready(app);
  await openTrigger(app);
  const config = await session.sampleConfig();
  await session.setWorkMode("dso");
  await app.waitUntil(() => config().workMode === "dso" && trigger().capabilities.dso, { timeout: 10000 });
  await app.waitFor("label:Noise sensitivity");
  expect(app.accessibility("label:Hold off unit")).not.toBeNull();
  // The demo cannot change the hold off time.
  const before = trigger().dso.holdoffNs;
  await app.clear("label:Hold off time");
  await app.type("label:Hold off time", "5");
  await app.waitFor("the device cannot change the trigger hold off", { timeout: 5000 });
  expect(trigger().dso.holdoffNs).toBe(before);
  await session.setWorkMode("logic");
  await app.waitUntil(() => config().workMode === "logic" && trigger().capabilities.logic, { timeout: 10000 });
}, 180000);
test("the position slider moves the trigger position when the drag ends", async () => {
  const app = await shell();
  const { session, trigger } = await ready(app);
  await openTrigger(app);
  const before = trigger().logic.position;
  await app.drag("label:Trigger position slider", { x: 40 });
  await app.waitUntil(() => trigger().logic.position !== before, { timeout: 5000 });
  const { minPosition, maxPosition } = trigger().capabilities;
  expect(trigger().logic.position).toBeGreaterThanOrEqual(minPosition);
  expect(trigger().logic.position).toBeLessThanOrEqual(maxPosition);
  await reset(session);
}, 180000);
test("the advanced trigger: pattern B, Not B and the stage's second pattern reach the core", async () => {
  const app = await shell();
  const { session, trigger } = await ready(app);
  await openTrigger(app);
  await app.press("role:tab[Advanced]");
  await app.waitUntil(() => trigger().logic.mode === "advanced", { timeout: 5000 });
  await app.clear("label:Stage 1 pattern B");
  await app.type("label:Stage 1 pattern B", "x0f");
  await app.waitUntil(() => trigger().logic.stages[0].value1.startsWith("X0F"), { timeout: 5000 });
  await app.press("label:Stage 1 pattern B must not match");
  await app.waitUntil(() => trigger().logic.stages[0].inv1 === true, { timeout: 5000 });
  await app.press("label:Stage 1 pattern B must not match");
  await app.waitUntil(() => trigger().logic.stages[0].inv1 === false, { timeout: 5000 });
  // The legend explains the symbols once.
  await app.waitFor("0 low · 1 high · X any · R rising · F falling · C either edge");
  await app.press("role:tab[Simple]");
  await app.waitUntil(() => trigger().logic.mode === "simple", { timeout: 5000 });
  await reset(session);
}, 180000);
test("the serial trigger: stop flag and data value reach the core", async () => {
  const app = await shell();
  const { session, trigger } = await ready(app);
  await openTrigger(app);
  await app.press("role:tab[Serial]");
  await app.waitUntil(() => trigger().logic.mode === "serial", { timeout: 5000 });
  await app.clear("label:Stop flag");
  await app.type("label:Stop flag", "XXR");
  await app.waitUntil(() => trigger().logic.serial.stop.startsWith("XXR"), { timeout: 5000 });
  await app.clear("label:Data value");
  await app.type("label:Data value", "10");
  await app.waitUntil(() => trigger().logic.serial.data.startsWith("10"), { timeout: 5000 });
  await reset(session);
}, 180000);
test("hex converts to and from a data pattern, channel 0 the highest bit", () => {
  expect(parseHex("A5", 16)).toEqual({ pattern: "0000000010100101" });
  expect(parseHex("0xa5 ", 16)).toEqual({ pattern: "0000000010100101" });
  expect(parseHex("8000", 16)).toEqual({ pattern: "1000000000000000" });
  expect(parseHex("5", 4)).toEqual({ pattern: "0101" });
  expect("error" in parseHex("F", 3)).toBe(true);
  expect(parseHex("7", 3)).toEqual({ pattern: "111" });
  expect("error" in parseHex("12345", 16)).toBe(true);
  expect("error" in parseHex("xyz", 16)).toBe(true);
  expect(showHex("0000000010100101")).toBe("00A5");
  expect(showHex("111")).toBe("7");
  expect(showHex("10X1")).toBe("");
  expect(showHex("")).toBe("");
});
test("the serial trigger's data value can be typed as hex", async () => {
  const app = await shell();
  const { session, trigger } = await ready(app);
  await openTrigger(app);
  await app.press("role:tab[Serial]");
  await app.waitUntil(() => trigger().logic.mode === "serial", { timeout: 5000 });
  await app.type("label:Data hex", "A5");
  await app.waitUntil(() => trigger().logic.serial.data.endsWith("10100101"), { timeout: 5000 });
  // A hex that does not fit says why and changes nothing.
  await app.clear("label:Data hex");
  await app.type("label:Data hex", "zz");
  await app.waitFor("Use hex digits 0-9 and A-F.");
  expect(trigger().logic.serial.data.endsWith("10100101")).toBe(true);
  // A pattern typed in the Data value field is still taken.
  await app.clear("label:Data value");
  await app.type("label:Data value", "1X");
  await app.waitUntil(() => trigger().logic.serial.data.startsWith("1X"), { timeout: 5000 });
  await reset(session);
}, 180000);
test("the oscilloscope's channel, noise sensitivity and hold-off unit", async () => {
  const app = await shell();
  const { session, trigger } = await ready(app);
  await openTrigger(app);
  const config = await session.sampleConfig();
  await session.setWorkMode("dso");
  await app.waitUntil(() => config().workMode === "dso" && trigger().capabilities.dso, { timeout: 10000 });
  await app.waitFor("label:Trigger channel");
  // The demo has no trigger channel and no noise sensitivity: its refusal reaches the user and the core keeps its values.
  const before = trigger().dso;
  await app.press("label:Trigger channel");
  await app.press("role:option >> nth=1");
  await app.waitFor("the device cannot change the trigger channel", { timeout: 5000 });
  expect(trigger().dso.channel).toBe(before.channel);
  await app.drag("label:Noise sensitivity", { x: 40 });
  await app.waitFor("the device cannot change the trigger noise sensitivity", { timeout: 5000 });
  expect(trigger().dso.margin).toBe(before.margin);
  await app.waitFor("id:trigger:margin:value");
  // The unit only changes how the hold off is shown, not what the core holds.
  const holdoff = trigger().dso.holdoffNs;
  await app.press("label:Hold off unit");
  await app.press("role:option[ms]");
  await app.waitUntil(() => app.texts().includes("ms"), { timeout: 5000 });
  expect(trigger().dso.holdoffNs).toBe(holdoff);
  await session.setWorkMode("logic");
  await app.waitUntil(() => config().workMode === "logic" && trigger().capabilities.logic, { timeout: 10000 });
}, 180000);
test("the panel says why the trigger does not apply: analog mode, and an instant capture of the scope", async () => {
  const app = await shell();
  const { session, trigger } = await ready(app);
  await openTrigger(app);
  const config = await session.sampleConfig();
  await session.setWorkMode("analog");
  await app.waitUntil(() => config().workMode === "analog", { timeout: 10000 });
  await app.waitFor("No trigger");
  await app.waitFor("The trigger works in logic analyzer and oscilloscope modes.");
  expect(app.count("id:trigger:panel")).toBe(0);
  await session.setWorkMode("dso");
  await app.waitUntil(() => config().workMode === "dso" && trigger().capabilities.dso, { timeout: 10000 });
  await app.waitFor("label:Trigger source");
  expect(app.count("id:trigger:locked")).toBe(0);
  // A single capture of the scope locks the panel while it runs.
  await session.start(true);
  await app.waitFor("The trigger is locked during a single capture.", { timeout: 10000 });
  expect(app.accessibility("label:Trigger source")?.disabled).toBe(true);
  await session.waitForCapture(60000);
  await session.setWorkMode("logic");
  await app.waitUntil(() => config().workMode === "logic" && trigger().capabilities.logic, { timeout: 10000 });
}, 180000);
test("a file shows the trigger saved with it, locked, and the demo's defaults come back", async () => {
  const app = await shell();
  const { session, trigger } = await ready(app);
  await openTrigger(app);
  const path = "/tmp/pxstudio-trigger-test.dsl";
  const saved: LogicTrigger = { ...trigger().logic, enabled: true, position: 30, simple: `R${"X".repeat(2)}1${"X".repeat(trigger().logic.simple.length - 4)}` };
  await session.setLogicTrigger(saved);
  await app.waitUntil(() => trigger().logic.position === 30, { timeout: 5000 });
  await session.start(true);
  await session.waitForCapture(60000);
  await session.save(path);
  const devices = await App.devices();
  const demo = devices().find((d) => d.name === "Demo Device");
  await App.openFile(path);
  await app.waitUntil(() => trigger().capabilities.editable === false, { timeout: 20000 });
  await app.waitFor("The trigger saved with this file, read-only.", { timeout: 10000 });
  // What was saved is what the locked form shows.
  expect(trigger().logic).toEqual(saved);
  await app.waitFor("2 set");
  expect(app.accessibility("label:Trigger position")?.disabled).toBe(true);
  expect(app.accessibility("role:tab[Simple]")?.disabled).toBe(true);
  await app.waitFor("This device has the simple trigger only.");
  await App.openDevice(demo!.id);
  await app.waitUntil(() => trigger().capabilities.editable === true, { timeout: 20000 });
  await app.waitUntil(() => app.count("id:trigger:locked") === 0, { timeout: 20000 });
  await app.waitFor("role:tablist[Trigger type]");
  expect(trigger().logic.position).toBe(1);
  expect(/[^X]/.test(trigger().logic.simple)).toBe(false);
  await reset(session);
}, 180000);

test("a stored position above the device's maximum is capped when a change is applied", () => {
  expect(clampPosition(80, 1, 50)).toBe(50);
  expect(clampPosition(0, 1, 50)).toBe(1);
  expect(clampPosition(33.4, 1, 50)).toBe(33);
});
test("Capture > Clear Trigger clears the simple trigger's conditions", async () => {
  // Windows draws the application menu in the title bar, so the test can press it.
  const app = await open("../../../App.tsx", { platform: "windows", width: 1280, height: 1000 });
  const { session, trigger } = await ready(app);
  await session.setLogicTrigger({ ...trigger().logic, enabled: true, simple: `R${"X".repeat(trigger().logic.simple.length - 1)}` });
  await app.waitUntil(() => trigger().logic.simple[0] === "R", { timeout: 5000 });
  await app.press("text:Capture");
  await app.waitFor("role:menuitem[Clear Trigger]");
  expect(app.accessibility("role:menuitem[Clear Trigger]")?.disabled).toBe(false);
  await app.press("role:menuitem[Clear Trigger]");
  await app.waitUntil(() => !/[^X]/.test(trigger().logic.simple), { timeout: 5000 });
  // Nothing to clear: the item is off.
  await app.press("text:Capture");
  await app.waitFor("role:menuitem[Clear Trigger]");
  expect(app.accessibility("role:menuitem[Clear Trigger]")?.disabled).toBe(true);
  await app.keyboard.press("escape");
  await reset(session);
}, 180000);
