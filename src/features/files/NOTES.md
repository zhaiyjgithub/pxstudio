# Files: notes for the orchestrator (P5 core gaps)

## Item 1: native Open dialog that returns a path

### Motion inventory

None. The `Browse…` button only changes the text of the path field. It adds no
overlay, transition or animation, and reduced motion is unaffected.

### Redesigns

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Open dialog that is the system file chooser itself | The Open dialog keeps its path field and recent files; `Browse…` (outline `Button`, icon `folder-open`) next to the field asks the system's open dialog for the path and fills the field. Same layout as Save and Export. | The field stays the one place that shows what will open, and the flow matches Save and Export. |

### Parity

| PXTOOL function | Status | Note |
| --- | --- | --- |
| Browse for a `.dsl` file to open | done | `App.pickOpenPath`, filter "PXStudio data" (`.dsl`), starts in the folder of the field or the last open folder. |
| DESIGN.md Files "Open requests" 1 (core returns a path) | done | Rust only (`nsh_core pick_paths`), no C++. |

### Open points

- The native dialog needs a window and a file chooser. Headless tests stub it through `FilesDeps.pickOpenPath` (the fixture answers from Storage `fake.open`). The real dialog was not shown in this run. On Linux without a file chooser portal it fails and the Open dialog shows the error in the field (`invalidState`).
- Awaiting `pick_paths` inside a `#[module]` async fn compiles; whether it runs correctly in the real app needs a look in `nsh run`.

### Requests for the orchestrator

- DESIGN.md: mark Files "Open requests" 1 done, add `App.pickOpenPath(options)` to the bridge surface list, and drop the "browsing waits for the core" sentence.

### Hardware

None.
