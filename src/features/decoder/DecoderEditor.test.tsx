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
test("a string option is a text field that sets the spec's value", async () => {
  const app = await fixture();
  await app.waitFor("label:Tag");
  expect(app.value("label:Tag")).toBe("abc");
  await app.clear("label:Tag");
  await app.type("label:Tag", "xyz");
  await app.waitUntil(() => spec(app).tag === "xyz");
});
