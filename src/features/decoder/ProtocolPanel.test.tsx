// The Protocol panel's number format, time order and keyword search, over a stand-in core (see
// testing/ProtocolFixture.tsx) so the annotations, the matches and the calls are known.
import { expect, open, test } from "nsh/test";
const fixture = () => open("./testing/ProtocolFixture.tsx", { platform: "macos", width: 1100, height: 520 });
type App = Awaited<ReturnType<typeof fixture>>;
const calls = (app: App) => {
  const line = app.texts().find((t) => t.startsWith("Calls: "));
  return line ? line.slice(7).split(" | ").filter(Boolean) : [];
};
const matches = (app: App) => app.texts().find((t) => /^(\d+ \/ \d+\+?|No match)$/.test(t)) ?? "";
test("every row is listed in time order, one row as the decoder wrote it", async () => {
  const app = await fixture();
  await app.waitFor("role:grid[Annotations]");
  // The first row with annotations is shown at first; all rows are one choice away.
  await app.waitUntil(() => calls(app).some((c) => c === "annotations a row=0 order=row"));
  await app.press("id:protocol:row");
  await app.press("role:option[All rows]");
  await app.waitUntil(() => calls(app).some((c) => c === "annotations a row=all order=time"));
  await app.waitFor("Frame one");
  // The rows are interleaved by start: the frame (150) comes between the two data bytes.
  const text = app.texts();
  expect(text.indexOf("Frame one")).toBeGreaterThan(text.indexOf("Data 41"));
  expect(text.indexOf("Frame one")).toBeLessThan(text.indexOf("Data 42"));
});
test("the number format is a Select for a decoder with numeric annotations and changes the listed text", async () => {
  const app = await fixture();
  await app.waitFor("role:grid[Annotations]");
  await app.waitFor("id:protocol:format");
  expect(app.accessibility("label:Number format")?.value).toBe("Hex");
  await app.waitFor("Data 41");
  await app.press("id:protocol:format");
  expect(app.count("role:option")).toBe(5);
  for (const name of ["Hex", "Decimal", "Octal", "Binary", "ASCII"]) expect(app.count(`role:option[${name}]`)).toBe(1);
  await app.press("role:option[Decimal]");
  await app.waitUntil(() => calls(app).includes("format a dec"));
  await app.waitFor("Data 65");
  expect(app.accessibility("label:Number format")?.value).toBe("Decimal");
  await app.press("id:protocol:format");
  await app.press("role:option[Hex]");
  await app.waitFor("Data 41");
  // A decoder without numeric annotations has no format control.
  await app.press("id:protocol:decoder");
  await app.press("role:option[Beta]");
  await app.waitUntil(() => app.count("id:protocol:format") === 0);
});
test("a keyword shows the match count and Next and Previous step through the matches, wrapping round", async () => {
  const app = await fixture();
  await app.waitFor("role:grid[Annotations]");
  expect(app.enabled("id:protocol:search-next")).toBe(false);
  expect(app.enabled("id:protocol:search-previous")).toBe(false);
  expect(matches(app)).toBe("");
  await app.type("label:Search annotations", "data");
  await app.waitUntil(() => matches(app) === "0 / 3");
  expect(app.enabled("id:protocol:search-next")).toBe(true);
  // Searched in the row the list shows.
  expect(calls(app).some((c) => c === 'search a "data" row=0')).toBe(true);
  const shown = () => calls(app).filter((c) => c.startsWith("show ")).length;
  await app.press("id:protocol:search-next");
  await app.waitUntil(() => matches(app) === "1 / 3");
  await app.waitUntil(() => shown() === 1);
  await app.press("id:protocol:search-next");
  await app.press("id:protocol:search-next");
  await app.waitUntil(() => matches(app) === "3 / 3");
  // Past the last match is the first.
  await app.press("id:protocol:search-next");
  await app.waitUntil(() => matches(app) === "1 / 3");
  await app.press("id:protocol:search-previous");
  await app.waitUntil(() => matches(app) === "3 / 3");
  await app.waitUntil(() => shown() === 5);
  // The last match is the third data byte: its region is shown, padded a quarter of its length each side.
  expect(calls(app).filter((c) => c.startsWith("show ")).pop()).toBe("show 688-763");
  // No match says so and turns the buttons off; an empty field clears the count.
  await app.clear("label:Search annotations");
  await app.type("label:Search annotations", "zzz");
  await app.waitUntil(() => matches(app) === "No match");
  expect(app.enabled("id:protocol:search-next")).toBe(false);
  await app.clear("label:Search annotations");
  await app.waitUntil(() => matches(app) === "");
  expect(app.enabled("id:protocol:search-previous")).toBe(false);
});
test("Enter goes to the next match and Shift+Enter to the previous one while the field has the focus", async () => {
  const app = await fixture();
  await app.waitFor("role:grid[Annotations]");
  // All rows: the matches of "frame" are the two frames, at their places in the time-ordered list.
  await app.press("id:protocol:row");
  await app.press("role:option[All rows]");
  await app.waitFor("Frame one");
  await app.type("label:Search annotations", "frame");
  await app.waitUntil(() => matches(app) === "0 / 2");
  expect(calls(app).some((c) => c === 'search a "frame" row=all')).toBe(true);
  await app.keyboard.press("enter");
  await app.waitUntil(() => matches(app) === "1 / 2");
  await app.keyboard.press("enter");
  await app.waitUntil(() => matches(app) === "2 / 2");
  await app.keyboard.press("shift+enter");
  await app.waitUntil(() => matches(app) === "1 / 2");
  await app.keyboard.press("shift+enter");
  await app.waitUntil(() => matches(app) === "2 / 2");
  // The second frame (550 to 800), padded a quarter of its length.
  expect(calls(app).filter((c) => c.startsWith("show ")).pop()).toBe("show 488-863");
});
test("the keyword is cleared when the list shows another decoder", async () => {
  const app = await fixture();
  await app.waitFor("role:grid[Annotations]");
  await app.type("label:Search annotations", "stop");
  await app.waitUntil(() => matches(app) === "No match" || matches(app) === "0 / 1");
  await app.press("id:protocol:decoder");
  await app.press("role:option[Beta]");
  await app.waitUntil(() => app.value("label:Search annotations") === "");
  expect(matches(app)).toBe("");
});
