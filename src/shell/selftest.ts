// Self-test of a packaged app (`scripts/verify-macos.sh`, docs/packaging.md): started with
// `--pxstudio-selftest`, the app opens its demo device, runs one capture, adds a C decoder
// plugin, prints one `PXSTUDIO-SELFTEST {json}` line to its log and quits. It lets the
// packaged app prove that its core, the demo device and the decoder plugins work without the
// development paths. Without the flag nothing here runs.
import { Application } from "nsh/desktop";
import { App, Decoders } from "pxstudio-core";
/** The command-line flag that starts the self-test. */
export const selfTestFlag = "--pxstudio-selftest";
/** The prefix of the result line. */
export const selfTestPrefix = "PXSTUDIO-SELFTEST";
/** The core calls the self-test uses. */
export interface SelfTestCore {
  app: Pick<typeof App, "devices" | "device" | "session">;
  decoders: Pick<typeof Decoders, "list">;
}
export interface SelfTestResult {
  ok: boolean;
  /** What each step found, or why it failed. */
  steps: Record<string, string>;
}
/** The decoder plugins the self-test must load; each gets its required channels on the demo device's first channels. */
const decoderIds = ["uart_c", "i2c_c"];
/** Runs the checks; never rejects: a failing step is `ok: false` with its message. */
export async function runSelfTest(core: SelfTestCore): Promise<SelfTestResult> {
  const steps: Record<string, string> = {};
  const fail = (step: string, e: unknown) => {
    steps[step] = `FAILED: ${e instanceof Error ? e.message : String(e)}`;
    return { ok: false, steps };
  };
  let session: Awaited<ReturnType<typeof App.session>>;
  try {
    // `session` resolves once the core has started; the device list is read after it.
    session = await core.app.session();
    const devices = (await core.app.devices())();
    const demo = devices.find((d) => /demo/i.test(d.name));
    if (!demo) return fail("devices", `no demo device in [${devices.map((d) => d.name).join(", ")}]`);
    steps.devices = `${demo.name} (${devices.length} listed)`;
    const current = (await core.app.device())();
    if (!current?.isDemo) return fail("device", `open device is ${current ? current.name : "none"}, not the demo device`);
    steps.device = current.driver;
  } catch (e) {
    return fail("devices", e);
  }
  try {
    await session.start();
    const status = await session.waitForCapture(30_000);
    if (!status.haveData || status.samples <= 0) return fail("capture", `no data (state ${status.state})`);
    steps.capture = `${status.samples} samples at ${status.sampleRate} Hz`;
  } catch (e) {
    return fail("capture", e);
  }
  try {
    const listed = await core.decoders.list();
    steps.decoderCount = String(listed.length);
    for (const id of decoderIds) {
      const info = listed.find((d) => d.id === id);
      if (!info) return fail(id, "not in the decoder list");
      const channels: Record<string, number> = {};
      // The required channels; a decoder with only optional ones (UART) needs its first.
      const required = info.channels.filter((c) => !c.optional);
      (required.length > 0 ? required : info.channels.slice(0, 1)).forEach((c, i) => (channels[c.id] = i));
      const instance = await session.addDecoder({ id, channels });
      const states = await session.waitForDecoders(30_000);
      const state = states.find((s) => s.instanceId === instance);
      if (!state) return fail(id, "no decoder state");
      if (state.error) return fail(id, state.error);
      steps[id] = `${state.rows.reduce((n, r) => n + r.count, 0)} annotations`;
      await session.removeDecoder(instance);
    }
  } catch (e) {
    return fail("decoders", e);
  }
  return { ok: true, steps };
}
/** Whether a launch's arguments ask for the self-test. */
export const selfTestRequested = (args: readonly string[]) => args.includes(selfTestFlag);
/**
 * Runs the self-test when this launch asks for it, prints the result line and quits. `log` and
 * `quit` are the app's console and `Application.quit`; tests replace them.
 */
export async function selfTestOnLaunch(
  args: readonly string[],
  deps: { core: SelfTestCore; log: (line: string) => void; quit: () => void } = {
    core: { app: App, decoders: Decoders },
    log: (line) => console.log(line),
    quit: () => Application.quit(),
  },
): Promise<void> {
  if (!selfTestRequested(args)) return;
  const result = await runSelfTest(deps.core);
  deps.log(`${selfTestPrefix} ${JSON.stringify(result)}`);
  deps.quit();
}
/** `selfTestOnLaunch` for this process's own arguments; does nothing where there are none (headless runs). */
export function startSelfTest(): void {
  let args: readonly string[] = [];
  try {
    args = Application.launch().args;
  } catch {
    return;
  }
  void selfTestOnLaunch(args);
}
