# About

The About dialog (`src/features/about/`), opened by Help > About PXStudio. PXTOOL reference: `pv/dialogs/about.cpp`.

## Motion inventory

| Change | Motion | Reduced motion |
| --- | --- | --- |
| Dialog opening and closing | nsh-shadcn's Dialog (fade and scale) | NSH skips it |
| A link pressed | The link Button's press settle | Button's own `motion-reduce` |

## Redesigns

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| A dialog with rich text, HTML links and a changelog | A dialog with labelled rows (version, system, website, GitHub, copyright), thanks and a License section in a scroll area | Links are buttons with names a screen reader reads; the license is part of the dialog. |
| The platform About | A custom dialog, not the `about` menu role | The role shows the native panel, which cannot show the license text or links. The menu has Help > About PXStudio on every platform (macOS also keeps its own app menu entry, which shows the native panel with the version). |

## Parity

| PXTOOL function | Status | Note |
| --- | --- | --- |
| Name, version, build | done | `appInfo()` (nsh.json: 1.0.0, build 1); a "Development" badge in dev builds. |
| Operating system | done | `platform.os` and `platform.version`. PXTOOL shows the CPU architecture instead. |
| Architecture | not done | No accessor in NSH or the bridge; a core accessor would give it. |
| Website, GitHub, copyright, special thanks | done | The same texts and addresses as PXTOOL; links go through `openUrl`. |
| Changelogs | not done | PXTOOL reads `NEWS25` / `NEWS31`; this repo has none. |
| License | done | GPL version 3 or later notice, link to the license, and the libraries built on. The full COPYING text is embedded (`copying.ts`, copied from COPYING) and shown in a scroll area. |

## Open points

- `openUrl` needs no capability while `nsh.json` declares none; if capabilities are added later, allow `https`.
- Request for the orchestrator: a version and architecture accessor on the core (`App.version()`), and a NEWS file to show.
