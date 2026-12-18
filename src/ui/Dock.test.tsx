// Dock: tabs with their selected state, tab panels and named handles.
import { expect, open, test } from "nsh/test";

const fixture = () => open("./testing/Fixture.tsx", { platform: "macos", width: 900, height: 600, storage: { fixture: "dock" } });

test("panels are tabs named by their titles, the shown one selected", async () => {
  const app = await fixture();
  await app.waitFor("role:tab[Measure]");
  expect(app.accessibility("role:tab[Measure]")?.selected).toBe(true);
  expect(app.accessibility("role:tab[Decoders]")?.selected).toBe(false);
  expect(app.count("role:tabpanel")).toBeGreaterThan(0);
  await app.waitFor("Measure content");
});

test("pressing a tab shows its panel", async () => {
  const app = await fixture();
  await app.press("role:tab[Decoders]");
  await app.waitFor("Decoders content");
  expect(app.accessibility("role:tab[Decoders]")?.selected).toBe(true);
});

test("handles are adjustable and named", async () => {
  const app = await fixture();
  await app.waitFor("role:tab[Measure]");
  expect(app.count("role:adjustable[Resize]")).toBeGreaterThan(0);
});
