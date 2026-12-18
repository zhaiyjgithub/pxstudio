// What the app keeps between launches (`Storage`): the dock layout, the
// panels the user hid, and the appearance. Versioned keys: a layout from an
// older panel set is dropped, not repaired.
import { setColorScheme, Storage } from "nsh";
import type { DockAreaLayout, DockNode } from "../ui";
export type Appearance = "system" | "light" | "dark";
export interface Prefs {
  /** `null`: the default layout. */
  layout: DockAreaLayout | null;
  /** Panels the user hid, by id. */
  hidden: string[];
  appearance: Appearance;
}
export const keys = {
  layout: "pxstudio.layout.v1",
  hidden: "pxstudio.hidden.v1",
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
/** Reads the preferences; a saved layout that does not hold exactly `panels` is ignored. Applies the appearance. */
export async function loadPrefs(panels: readonly string[]): Promise<Prefs> {
  let layout = parse<DockAreaLayout>(await Storage.getItem(keys.layout));
  if (layout && typeof layout === "object" && layout.center) {
    const have = layoutPanels(layout).sort().join();
    if (have !== [...panels].sort().join()) layout = null;
  } else layout = null;
  const hidden = parse<string[]>(await Storage.getItem(keys.hidden)) ?? [];
  const saved = await Storage.getItem(keys.appearance);
  const appearance: Appearance = saved === "light" || saved === "dark" ? saved : "system";
  setColorScheme(appearance);
  return { layout, hidden: hidden.filter((h) => panels.includes(h)), appearance };
}
let timer: ReturnType<typeof setTimeout> | undefined;
/** Saves the layout after the edits stop (a drag reports on every move). */
export function saveLayout(layout: DockAreaLayout) {
  if (timer) clearTimeout(timer);
  timer = setTimeout(() => void Storage.setItem(keys.layout, JSON.stringify(layout)), 300);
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
}
