// The Gallery renders every section in both appearances.
import { expect, open, test } from "nsh/test";

const sections = ["Foundations", "Icons", "Buttons", "Inputs", "Toolbar", "Menus", "DataTable", "Dock", "Feedback"];

for (const scheme of ["light", "dark"] as const) {
  test(`the gallery shows every section in ${scheme}`, async () => {
    const app = await open("./Gallery.main.tsx", { platform: "macos", width: 1280, height: 900, colorScheme: scheme });
    await app.waitFor(`Showing ${scheme}`);
    await app.waitFor("Semantic tokens (NSH default theme)");
    for (const name of sections) {
      await app.press(`role:tab[${name}]`);
      expect(app.accessibility(`role:tab[${name}]`)?.selected).toBe(true);
    }
    await app.waitFor("Dock");
  }, 60000);
}

test("the appearance switch pins light and dark", async () => {
  const app = await open("./Gallery.main.tsx", { platform: "macos", width: 1280, height: 900, colorScheme: "light" });
  await app.press("Dark");
  await app.waitFor("Showing dark");
  await app.press("Light");
  await app.waitFor("Showing light");
});

test("the color picker chooses a swatch or a hex value", async () => {
  const app = await open("./Gallery.main.tsx", { platform: "macos", width: 1280, height: 900, colorScheme: "light" });
  await app.press("role:tab[Inputs]");
  await app.waitFor("#0090ff");
  await app.press("label:Trace color");
  await app.press("label:Color #e5484d");
  await app.waitFor("#e5484d");
  await app.press("label:Trace color");
  await app.type("label:Hex color", "x");
  await app.submit("label:Hex color");
  // "#e5484dx" is no color: the value stays.
  expect(app.texts()).toContain("#e5484d");
});
test("the scroll bar's thumb follows a drag 1:1", async () => {
  const app = await open("./Gallery.main.tsx", { platform: "macos", width: 1280, height: 900, colorScheme: "light" });
  await app.press("role:tab[Inputs]");
  await app.waitFor("offset 200");
  expect(app.accessibility("label:Gallery horizontal scroll")?.role).toBe("scrollbar");
  // Track 320 wide, thumb 80 (250 of 1000): 240 of travel for 750 of content,
  // so a drag of 24 points scrolls 75.
  await app.drag("id:gallery-hscroll:thumb", { x: 24 });
  await app.waitFor("offset 275");
});
