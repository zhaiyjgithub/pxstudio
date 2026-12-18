// Screenshots of the Gallery in light and dark for design review, saved in
// .nsh/screenshots/ (ignored by Git). Only a real platform draws:
//   nsh test --target macos src/ui/Gallery.screenshots.test.tsx
// Headless runs (plain `nsh test`) cannot take them and stop after the
// first attempt.
import { open, test } from "nsh/test";

const sections = ["Foundations", "Icons", "Buttons", "Inputs", "Toolbar", "Menus", "DataTable", "Dock", "Feedback"];

for (const scheme of ["light", "dark"] as const) {
  test(`gallery screenshots in ${scheme}`, async () => {
    const app = await open("./Gallery.main.tsx", { platform: "macos", width: 1200, height: 820, colorScheme: scheme });
    await app.waitFor(`Showing ${scheme}`);
    for (const name of sections) {
      await app.press(`role:tab[${name}]`);
      try {
        await app.screenshot(`.nsh/screenshots/gallery-${name.toLowerCase()}-${scheme}.png`);
      } catch {
        return; // headless: nothing is drawn
      }
    }
  }, 120000);
}
