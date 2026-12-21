// The waveform's scroll bars over the demo device: the horizontal thumb pans
// the view like a drag, the vertical bar scrolls the lanes and their headers.
import { expect, open, test } from "nsh/test";
import { App } from "pxstudio-core";

const shell = () => open("../../../App.tsx", { platform: "macos", width: 1280, height: 800 });

test("the horizontal thumb pans the view at the same zoom", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  // The waveform mounts once the core has started: up to a minute for a freshly built runner.
  await app.waitFor("id:waveform", { timeout: 150000 });
  const session = await App.session();
  const view = await session.viewState();
  await session.setDemoPattern("protocol");
  await session.start();
  await session.waitForCapture(20000);
  await app.press("Zoom to Fit");
  await app.waitUntil(() => view().width > 100, { timeout: 5000 });
  // Fitted, the whole capture is in view: nothing to scroll.
  expect(app.layout("id:wave-scroll:thumb")).toBeNull();
  await app.wheel("id:waveform", { y: -300 });
  await app.waitUntil(() => view().scale < view().maxScale * 0.5, { timeout: 5000 });
  await app.waitUntil(() => app.layout("id:wave-scroll:thumb") !== null, { timeout: 5000 });
  const before = view();
  await app.drag("id:wave-scroll:thumb", { x: 30 });
  await app.waitUntil(() => view().offset > before.offset, { timeout: 5000 });
  expect(view().scale).toBe(before.scale);
  expect(app.accessibility("label:Waveform scroll bar")?.role).toBe("scrollbar");
  await app.press("Zoom to Fit");
  await app.waitUntil(() => view().scale === view().maxScale, { timeout: 5000 });
}, 180000);

test("the vertical bar scrolls the lanes with their headers", async () => {
  const app = await shell();
  await app.waitFor("id:status-bar", { timeout: 150000 });
  const session = await App.session();
  const traces = await session.traces();
  const [a] = traces().filter((t) => t.enabled);
  await app.waitUntil(() => app.layout(`id:trace-header:${a.index}`) !== null, { timeout: 10000 });
  try {
    // Without room for all lanes the bar appears.
    for (const t of traces().filter((t) => t.enabled).slice(0, 2)) {
      await app.rightClick(`id:trace-header:${t.index}`);
      await app.chooseMenuItem("Height > 8X");
    }
    await app.waitUntil(() => app.layout("id:lanes-scroll:thumb") !== null, { timeout: 5000 });
    const ruler = app.layout("label:Trace headers")!.y;
    const first = app.layout(`id:trace-header:${a.index}`)!;
    expect(first.y - ruler).toBe(24);
    await app.drag("id:lanes-scroll:thumb", { y: 40 });
    await app.waitUntil(() => app.layout(`id:trace-header:${a.index}`)!.y < first.y, { timeout: 5000 });
    expect(app.accessibility("label:Lanes scroll bar")?.role).toBe("scrollbar");
  } finally {
    await app.rightClick(`id:trace-header:${a.index}`);
    await app.chooseMenuItem("Reset All Heights");
  }
}, 180000);
