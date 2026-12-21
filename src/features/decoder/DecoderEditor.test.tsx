// DecoderEditor's option controls, one per kind, on a synthetic decoder:
// each edit reaches the spec the decoder is added with.
import { expect, open, test } from "nsh/test";
const fixture = () => open("./testing/EditorFixture.tsx", { platform: "macos", width: 500, height: 600 });
type App = Awaited<ReturnType<typeof fixture>>;
const spec = (app: App) => {
  const line = app.texts().find((t) => t.startsWith("Spec: "));
  return line ? (JSON.parse(line.slice(6)) as Record<string, unknown>) : {};
};
test("a number option is edited and reaches the spec; an int is rounded and a double is not", async () => {
  const app = await fixture();
  await app.waitFor("label:Rate");
  expect(spec(app)).toEqual({ rate: 9600, gain: 1.5, strict: false, tag: "abc" });
  await app.clear("label:Rate");
  await app.type("label:Rate", "115200");
  await app.submit("label:Rate");
  await app.waitUntil(() => spec(app).rate === 115200);
  await app.clear("label:Rate");
  await app.type("label:Rate", "300.6");
  await app.submit("label:Rate");
  await app.waitUntil(() => spec(app).rate === 301);
  await app.clear("label:Gain");
  await app.type("label:Gain", "2.25");
  await app.submit("label:Gain");
  await app.waitUntil(() => spec(app).gain === 2.25);
});
test("a bool option is a checkbox that toggles the spec's value", async () => {
  const app = await fixture();
  await app.waitFor("label:Strict");
  expect(spec(app).strict).toBe(false);
  await app.press("label:Strict");
  await app.waitUntil(() => spec(app).strict === true);
  await app.press("label:Strict");
  await app.waitUntil(() => spec(app).strict === false);
});
// ---- a decoder stacked on another ----
const stacked = () => open("./testing/StackFixture.tsx", { platform: "macos", width: 500, height: 600 });
const stackSpec = (app: App) => {
  const line = app.texts().find((t) => t.startsWith("Spec: "));
  return line ? (JSON.parse(line.slice(6)) as { stackOn: string | null; complete: boolean }) : null;
};
test("a stacked decoder's editor has a Stack on Select; the decoder is not complete until one is chosen", async () => {
  const app = await stacked();
  await app.waitFor("id:a:stack-on");
  expect(stackSpec(app)).toEqual({ stackOn: null, complete: false });
  // Both editors say Choose a decoder.
  expect(app.texts().filter((t) => t === "Choose a decoder")).toHaveLength(2);
  // No channels: a decoder that reads another's output has none to assign.
  expect(app.count("id:a:channel:data")).toBe(0);
  await app.press("id:a:stack-on");
  expect(app.count("role:option[I²C]")).toBe(1);
  expect(app.count("role:option[I²C (second)]")).toBe(1);
  await app.press("role:option[I²C (second)]");
  await app.waitUntil(() => stackSpec(app)?.stackOn === "p2");
  expect(stackSpec(app)?.complete).toBe(true);
  expect(app.texts()).toContain("I²C (second)");
  await app.waitUntil(() => app.texts().filter((t) => t === "Choose a decoder").length === 1);
  // Back to none.
  await app.press("id:a:stack-on");
  await app.press("role:option[Choose a decoder]");
  await app.waitUntil(() => stackSpec(app)?.stackOn === null);
  expect(stackSpec(app)?.complete).toBe(false);
});
test("with no decoder to stack on, the editor says what to add first", async () => {
  const app = await stacked();
  await app.waitFor("id:b:stack-none");
  expect(app.texts()).toContain("Add a decoder that Layer can read first.");
  expect(app.count("id:a:stack-none")).toBe(0);
});
test("a string option is a text field that sets the spec's value", async () => {
  const app = await fixture();
  await app.waitFor("label:Tag");
  expect(app.value("label:Tag")).toBe("abc");
  await app.clear("label:Tag");
  await app.type("label:Tag", "xyz");
  await app.waitUntil(() => spec(app).tag === "xyz");
});
