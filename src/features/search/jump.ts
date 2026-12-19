// Where the view goes to show a search hit.
import type { ViewState } from "pxstudio-core";

/** Zoom when the view is further out than this many samples per pixel (PXTOOL's rule). */
const CLOSE = 50;
/** The samples per pixel a jump zooms to from further out. */
const TARGET = 5;

/**
 * Where the view goes to show `hit`: PXTOOL's rule. A view zoomed far out
 * zooms to about 5 samples per pixel; a closer one keeps its zoom; the hit
 * is in the middle. `null` while the view or the sample rate is unknown.
 */
export function jumpTo(hit: number, view: ViewState | undefined, sampleRate: number): { scale: number; offset: number } | null {
  if (!view || !(view.width > 0) || !(sampleRate > 0)) return null;
  let spp = view.samplesPerPixel;
  if (!(spp > 0) || spp > CLOSE) spp = TARGET;
  return { scale: spp / sampleRate, offset: Math.round(hit / spp - view.width / 2) };
}
