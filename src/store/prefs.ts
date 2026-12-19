// What the app keeps between launches (`Storage`): the dock layout, the
// panels the user hid, the sidebar (its panel and width), and the appearance. Versioned keys: a layout from an
// older panel set is dropped, not repaired.
import { setColorScheme, Storage } from "nsh";
import type { DockAreaLayout, DockNode } from "../ui";
export type Appearance = "system" | "light" | "dark";
export interface Prefs {
  /** `null`: the default layout. */
  layout: DockAreaLayout | null;
  /** Panels the user hid, by id. */
  hidden: string[];
  sidebar: SidebarPrefs;
  appearance: Appearance;
}
export interface SidebarPrefs {
  /** The shown panel; `null` while the sidebar is hidden. */
  active: string | null;
  /** Its width in points. */
  width: number;
}
export const keys = {
  // v2: the side panels moved from the dock to the sidebar.
  layout: "pxstudio.layout.v2",
  hidden: "pxstudio.hidden.v2",
  sidebar: "pxstudio.sidebar.v1",
  appearance: "pxstudio.appearance.v1",
} as const;
function panelsOf(node: DockNode | null | undefined, out: string[] = []): string[] {
  if (!node) return out;
  if (node.type === "tabs") out.push(...node.panels);
  else node.children.forEach((c) => panelsOf(c, out));
  return out;
}
/** The panel ids a layout holds. */
export function layoutPanels(layout: DockAreaLayout): string[] {
  return [
    ...panelsOf(layout.center),
    ...panelsOf(layout.left?.layout),
    ...panelsOf(layout.right?.layout),
    ...panelsOf(layout.bottom?.layout),
  ];
}
function parse<T>(text: string | null): T | null {
  if (!text) return null;
  try {
    return JSON.parse(text) as T;
  } catch {
    return null;
  }
}
/** Reads the preferences; a saved layout that does not hold exactly `panels` (the dock's) is ignored, as is a sidebar panel not in `sidebar`. Applies the appearance. */
export async function loadPrefs(
  panels: readonly string[],
  sidebar: { ids: readonly string[]; initial: SidebarPrefs; min: number; max: number },
): Promise<Prefs> {
  let layout = parse<DockAreaLayout>(await Storage.getItem(keys.layout));
  if (layout && typeof layout === "object" && layout.center) {
    const have = layoutPanels(layout).sort().join();
    if (have !== [...panels].sort().join()) layout = null;
  } else layout = null;
  const hidden = parse<string[]>(await Storage.getItem(keys.hidden)) ?? [];
  const saved = await Storage.getItem(keys.appearance);
  const appearance: Appearance = saved === "light" || saved === "dark" ? saved : "system";
  setColorScheme(appearance);
  const side = parse<Partial<SidebarPrefs>>(await Storage.getItem(keys.sidebar));
  const active =
    side && "active" in side
      ? side.active === null || (typeof side.active === "string" && sidebar.ids.includes(side.active))
        ? (side.active ?? null)
        : sidebar.initial.active
      : sidebar.initial.active;
  const width =
    typeof side?.width === "number" ? Math.min(sidebar.max, Math.max(sidebar.min, side.width)) : sidebar.initial.width;
  return { layout, hidden: hidden.filter((h) => panels.includes(h)), sidebar: { active, width }, appearance };
}
let timer: ReturnType<typeof setTimeout> | undefined;
/** Saves the layout after the edits stop (a drag reports on every move). */
export function saveLayout(layout: DockAreaLayout) {
  if (timer) clearTimeout(timer);
  timer = setTimeout(() => void Storage.setItem(keys.layout, JSON.stringify(layout)), 300);
}
let sideTimer: ReturnType<typeof setTimeout> | undefined;
/** Saves the sidebar after a resize settles. */
export function saveSidebar(sidebar: SidebarPrefs) {
  if (sideTimer) clearTimeout(sideTimer);
  sideTimer = setTimeout(() => void Storage.setItem(keys.sidebar, JSON.stringify(sidebar)), 300);
}
export function saveHidden(hidden: string[]) {
  void Storage.setItem(keys.hidden, JSON.stringify(hidden));
}
export function saveAppearance(appearance: Appearance) {
  setColorScheme(appearance);
  void Storage.setItem(keys.appearance, appearance);
}
export function resetLayout() {
  if (timer) clearTimeout(timer);
  void Storage.removeItem(keys.layout);
  void Storage.removeItem(keys.hidden);
  if (sideTimer) clearTimeout(sideTimer);
  void Storage.removeItem(keys.sidebar);
}
