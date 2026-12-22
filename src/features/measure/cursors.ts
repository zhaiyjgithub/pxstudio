// Cursor and view navigation the Measure panel, the waveform and the
// keyboard share. Cursors, the view and the trigger are the session's;
// this file only remembers which cursor is the active one (the one Delete
// removes and the cursor keys step from) and calls session methods.
import { signal } from "nsh";
import type { Session, ViewState, YCursor } from "pxstudio-core";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
/** The key of the active time cursor, or `null`. At most one of this and `activeYCursor` is set: `selectCursor` and `selectYCursor` keep it so. */
export const activeCursor = signal<number | null>(null);
/** The key of the active Y (voltage) cursor, or `null`. */
export const activeYCursor = signal<number | null>(null);
/** Makes the time cursor `key` (or none) the active one. */
export function selectCursor(key: number | null) {
  activeCursor.set(key);
  if (key !== null) activeYCursor.set(null);
}
/** Makes the Y cursor `key` (or none) the active one. */
export function selectYCursor(key: number | null) {
  activeYCursor.set(key);
  if (key !== null) activeCursor.set(null);
}
const centreOf = (v: ViewState) => v.offsetSamples + (v.samplesPerPixel * v.width) / 2;
// Keeps the zoom: `showRegion` fits the region and may widen it, so the left edge is set in pixels.
const show = (s: Session, v: ViewState, sample: number) =>
  s.setScaleOffset(v.scale, Math.max(0, Math.round(sample / v.samplesPerPixel - v.width / 2)));
/** Adds a cursor at the centre of the view and makes it active. */
export function addAtCentre(core: Core) {
  const v = core.viewState();
  const s = core.session();
  if (!v || !s) return;
  act(s.addCursor(Math.max(0, Math.round(centreOf(v)))).then((key) => selectCursor(key)));
}
/** Centres `sample` at the zoom the view has. */
export function jumpTo(core: Core, sample: number) {
  const v = core.viewState();
  const s = core.session();
  if (v && s) act(show(s, v, sample));
}
/** Makes the cursor before (`-1`) or after (`1`) the active one, or the view centre, active, and shows it. */
export function navCursor(core: Core, dir: -1 | 1) {
  const v = core.viewState();
  const s = core.session();
  if (!v || !s) return;
  const cursors = [...v.cursors].sort((a, b) => a.sample - b.sample);
  const active = cursors.find((c) => c.key === activeCursor());
  const from = active ? active.sample : centreOf(v);
  const next = dir > 0 ? cursors.find((c) => c.sample > from) : [...cursors].reverse().find((c) => c.sample < from);
  if (!next) return;
  selectCursor(next.key);
  act(show(s, v, next.sample));
}
const hasActiveXCursor = (core: Core) => {
  const key = activeCursor();
  return key !== null && !!core.viewState()?.cursors.some((c) => c.key === key);
};
const hasActiveY = (core: Core) => {
  const key = activeYCursor();
  return key !== null && !!core.viewState()?.yCursors.some((c) => c.key === key);
};
/** Whether there is a cursor (time or voltage) to remove with Delete. */
export const hasActiveCursor = (core: Core) => hasActiveXCursor(core) || hasActiveY(core);
/** Removes the active cursor (the Y cursor when that is the active one); nothing when there is none. */
export function removeActive(core: Core) {
  if (hasActiveY(core)) {
    const key = activeYCursor()!;
    activeYCursor.set(null);
    act(core.session()?.removeYCursor(key));
    return;
  }
  if (!hasActiveXCursor(core)) return;
  const key = activeCursor()!;
  activeCursor.set(null);
  act(core.session()?.removeCursor(key));
}
/** Shows the start of the capture at the zoom the view has. */
export function jumpToStart(core: Core) {
  const v = core.viewState();
  if (v) act(core.session()?.setScaleOffset(v.scale, 0));
}
/** Centres the trigger sample; nothing when the capture has none. */
export function jumpToTrigger(core: Core) {
  const t = core.viewState()?.triggerSample;
  if (t !== undefined && t !== null) jumpTo(core, t);
}
/** Pans by one view width (`-1` left, `1` right). */
export function page(core: Core, dir: -1 | 1) {
  const v = core.viewState();
  if (v) act(core.session()?.setScaleOffset(v.scale, Math.max(0, v.offset + dir * v.width)));
}
/** The samples between the active cursor and the next one (the one before it for the last), or `null` with fewer than two cursors. */
export function cursorRegion(core: Core): { start: number; end: number } | null {
  const sorted = [...(core.viewState()?.cursors ?? [])].sort((a, b) => a.sample - b.sample);
  if (sorted.length < 2) return null;
  const at = Math.max(0, sorted.findIndex((c) => c.key === activeCursor()));
  const [a, b] = at + 1 < sorted.length ? [sorted[at], sorted[at + 1]] : [sorted[at - 1], sorted[at]];
  return { start: a.sample, end: b.sample };
}
/** Shows the region between the active cursor and the next one. */
export function zoomRegion(core: Core) {
  const r = cursorRegion(core);
  if (r) act(core.session()?.showRegion(r.start, r.end));
}
/** A Y cursor with its 1-based place in the session's list (its label `Y1`). */
export type LabelledY = YCursor & { label: number };
/**
 * The two Y cursors the pair read-out measures: on the active Y cursor's channel (else the first
 * channel with two or more), the active one and the next one up in volts (the one below for the
 * highest). `null` without such a pair.
 */
export function yPair(core: Core): { channel: number; low: LabelledY; high: LabelledY } | null {
  const all: LabelledY[] = (core.viewState()?.yCursors ?? []).map((c, i) => ({ ...c, label: i + 1 }));
  const active = all.find((c) => c.key === activeYCursor());
  const channel = active?.channel ?? all.find((c) => all.filter((o) => o.channel === c.channel).length >= 2)?.channel;
  if (channel === undefined) return null;
  const sorted = all.filter((c) => c.channel === channel).sort((a, b) => a.volts - b.volts);
  if (sorted.length < 2) return null;
  const at = Math.max(0, sorted.findIndex((c) => c.key === active?.key));
  const [low, high] = at + 1 < sorted.length ? [sorted[at], sorted[at + 1]] : [sorted[at - 1], sorted[at]];
  return { channel, low, high };
}
