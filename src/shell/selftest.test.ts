// The packaged app's self-test: only a launch with the flag runs it, and the result line says
// what each step found.
import { expect, test } from "nsh/test";
import { runSelfTest, selfTestFlag, selfTestOnLaunch, selfTestPrefix, selfTestRequested, type SelfTestCore } from "./selftest";
const accessor = <T>(v: T) => () => v;
const fakeCore = (over: { devices?: { name: string }[]; isDemo?: boolean; decoders?: string[]; error?: string } = {}) => {
  const added: string[] = [];
  const channels: Record<string, number>[] = [];
  const core = {
    app: {
      devices: async () => accessor(over.devices ?? [{ name: "Demo Device" }]),
      device: async () => accessor({ isDemo: over.isDemo ?? true, name: "Demo Device", driver: "virtual-demo" }),
      session: async () => ({
        start: async () => {},
        waitForCapture: async () => ({ haveData: true, samples: 1000, sampleRate: 1e6, state: "stopped" }),
        addDecoder: async (spec: { id: string; channels: Record<string, number> }) => {
          added.push(spec.id);
          channels.push(spec.channels);
          return `i-${spec.id}`;
        },
        waitForDecoders: async () => added.map((id) => ({ instanceId: `i-${id}`, error: over.error, rows: [{ count: 3 }] })),
        removeDecoder: async () => {},
      }),
    },
    decoders: { list: async () => (over.decoders ?? ["uart_c", "i2c_c"]).map((id) => ({ id, channels: [{ id: "a", optional: false }] })) },
  } as unknown as SelfTestCore;
  return { core, added, channels };
};
test("only the flag asks for the self-test", () => {
  expect(selfTestRequested([selfTestFlag])).toBe(true);
  expect(selfTestRequested(["a.dsl", "--verbose"])).toBe(false);
  expect(selfTestRequested([])).toBe(false);
});
test("a working core passes: demo device, capture and both C decoders", async () => {
  const { core, added, channels } = fakeCore();
  const result = await runSelfTest(core);
  expect(result.ok).toBe(true);
  expect(added).toEqual(["uart_c", "i2c_c"]);
  expect(channels[0]).toEqual({ a: 0 });
  expect(result.steps.capture).toContain("1000 samples");
  expect(result.steps.uart_c).toBe("3 annotations");
});
test("a missing demo device, plugin or a decoder error fails with its reason", async () => {
  expect((await runSelfTest(fakeCore({ devices: [{ name: "DSLogic" }] }).core)).steps.devices).toContain("no demo device");
  expect((await runSelfTest(fakeCore({ isDemo: false }).core)).ok).toBe(false);
  expect((await runSelfTest(fakeCore({ decoders: ["uart_c"] }).core)).steps.i2c_c).toContain("not in the decoder list");
  expect((await runSelfTest(fakeCore({ error: "boom" }).core)).steps.uart_c).toBe("FAILED: boom");
});
test("a launch with the flag prints the result line and quits; one without does nothing", async () => {
  const lines: string[] = [];
  let quit = 0;
  const deps = { core: fakeCore().core, log: (l: string) => lines.push(l), quit: () => quit++ };
  await selfTestOnLaunch(["a.dsl"], deps);
  expect([lines.length, quit]).toEqual([0, 0]);
  await selfTestOnLaunch([selfTestFlag], deps);
  expect(quit).toBe(1);
  expect(lines[0].startsWith(`${selfTestPrefix} {"ok":true`)).toBe(true);
});
