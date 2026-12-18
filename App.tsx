// PXStudio's window: a title bar the app draws itself (the system's window
// buttons stay), and the shell in it (`src/shell`).
import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { Shell } from "./src/shell/Shell";
mount(() => (
  <Window
    id="main"
    title="PXStudio"
    titleBar={{ style: "hidden", height: 40 }}
    defaultSize={{ width: 1280, height: 800 }}
    minSize={{ width: 800, height: 520 }}
    restoreBounds
  >
    {Shell}
  </Window>
));
