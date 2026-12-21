// The measurement picker: shows the ticked kinds' values per channel, ticks
// and unticks kinds from its menu, and keeps them. The measurements are the
// fixture's (see testing/PickerFixture.tsx).
import { expect, open, test } from "nsh/test";
import { defaultPicked, parsePicked, pickerKey } from "./picker";
const fixture = (storage: Record<string, string> = {}) =>
  open("./testing/PickerFixture.tsx", { platform: "macos", width: 900, height: 300, storage });
test("the default kinds show their values per channel", async () => {
  const app = await fixture();
  await app.waitFor("id:dso:picker", { timeout: 150000 });
  await app.waitFor("id:dso:picked:frequency:0");
  expect(app.count("id:dso:picked:peakToPeak")).toBe(1);
  expect(app.count("id:dso:picked:rms")).toBe(0);
  // The channel is named by its trace once the core has them.
  await app.waitUntil(() => app.texts().some((t) => t.endsWith(" 1 kHz")), { timeout: 5000 });
}, 180000);
test("a kind ticked in the menu is shown and saved, and unticking hides it", async () => {
  const app = await fixture();
  await app.waitFor("text:Pick measurements", { timeout: 150000 });
  await app.press("text:Pick measurements");
  await app.press("role:menuitemcheckbox[RMS]");
  await app.waitFor("id:dso:picked:rms");
  expect(JSON.parse(app.storage()[pickerKey])).toEqual({ kinds: ["frequency", "rms", "peakToPeak"] });
  await app.press("text:Pick measurements");
  await app.press("role:menuitemcheckbox[Frequency]");
  await app.waitUntil(() => app.count("id:dso:picked:frequency") === 0, { timeout: 5000 });
  expect(JSON.parse(app.storage()[pickerKey])).toEqual({ kinds: ["rms", "peakToPeak"] });
}, 180000);
test("saved kinds are read back", async () => {
  const app = await fixture({ [pickerKey]: JSON.stringify({ kinds: ["rms"] }) });
  await app.waitFor("id:dso:picked:rms", { timeout: 150000 });
  expect(app.count("id:dso:picked:frequency")).toBe(0);
}, 180000);
test("saved text that is not a list of kinds falls back to the default", () => {
  expect(parsePicked(null)).toEqual(defaultPicked);
  expect(parsePicked("not json")).toEqual(defaultPicked);
  expect(parsePicked(JSON.stringify({ kinds: "rms" }))).toEqual(defaultPicked);
  expect(parsePicked(JSON.stringify({ kinds: ["rms", "nope", "frequency"] }))).toEqual(["frequency", "rms"]);
});
