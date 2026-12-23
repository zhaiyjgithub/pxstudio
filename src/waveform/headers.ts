// What the trace headers show: the trigger settings (the five trigger
// toggles of each logic lane, with the colour and the name), or only the
// badge strip. PXTOOL's eye button (`View::set_triggers_visible`) saves this
// in its app config, on by default, so it is an app preference here too, kept
// in `Storage`; the core never reads it. Also the header column's width,
// which the waveform's scroll bar lines up with.
import { signal, Storage, type Accessor } from "nsh";

const storageKey = "waveform.triggersVisible";

export interface HeaderOptions {
  /** The trigger settings show (PXTOOL's default); off, the headers collapse to their badges. */
  triggersVisible: Accessor<boolean>;
  setTriggersVisible: (visible: boolean) => void;
}

export function parseVisible(text: string | null): boolean {
  return text !== "false";
}

export function createHeaderOptions(): HeaderOptions {
  const visible = signal(true);
  // Storage answers asynchronously: a change made before it does is kept.
  let touched = false;
  void Storage.getItem(storageKey).then((text) => {
    if (!touched) visible.set(parseVisible(text));
  });
  return {
    triggersVisible: visible,
    setTriggersVisible: (v) => {
      touched = true;
      visible.set(v);
      void Storage.setItem(storageKey, String(v));
    },
  };
}

/** The app's header options. */
export const headerOptions = createHeaderOptions();

/** The header column's widths in points: collapsed to the badges (PXTOOL's 2 × 3 + 1.5 × 20), with the trigger toggles, and without them. */
export const headerWidths = { collapsed: 36, triggers: 248, plain: 184 } as const;

/** The header column's width: collapsed while the trigger settings are hidden, wider while a logic lane shows the trigger toggles. */
export function traceHeaderWidth(triggerToggles: boolean, visible = headerOptions.triggersVisible()): number {
  if (!visible) return headerWidths.collapsed;
  return triggerToggles ? headerWidths.triggers : headerWidths.plain;
}
