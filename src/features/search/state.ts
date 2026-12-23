// What the Search panel keeps while the app runs: the pattern asked for and
// what the searches found. The data and the view are the core's; this is
// only the query. It outlives the panel (the sidebar remounts a panel each
// time it is shown) in `kept`, and follows the core: another device has
// other channels, and a capture replaces the data the answers were about.
import { type Accessor, linkedSignal, signal } from "nsh";
import type { Core } from "../../store/core";

/** What Search All found, and what a step found or did not. */
export interface Answers {
  /** Every match, in order (Search All); empty before one. */
  hits: number[];
  /** There are more matches than `hits` holds. */
  truncated: boolean;
  /** Whether Search All has run for this pattern. */
  listed: boolean;
  /** The sample of the match the view shows, once there is one. */
  current: number | null;
  /** What the last search found when it found nothing. */
  note: string | null;
}

const none: Answers = { hits: [], truncated: false, listed: false, current: null, note: null };

const kept = { device: "", pattern: "", scope: "", answers: none };

export interface SearchState {
  /** One condition per channel, channel 0 first (`0 1 X R F C`); empty for none. */
  pattern: Accessor<string>;
  /** Sets the pattern and forgets the answers (they were for another pattern). */
  setPattern: (pattern: string) => void;
  answers: Accessor<Answers>;
  /** Adds to the answers. */
  answer: (patch: Partial<Answers>) => void;
  /** A search is running. */
  busy: Accessor<boolean>;
  setBusy: (busy: boolean) => void;
}

const working = signal(false);

// The match the view shows, for every state at once (the waveform's hit marker),
// with the scope it belongs to: another device or a new capture ends it.
const hit = signal<{ scope: string; sample: number | null }>({ scope: "", sample: null });
// Captures counted as they start, so the scope after a new capture stops is
// not the one before it (the old hit would come back on the new data). Every
// reader of the scope sees `running` change: the waveform reads the hit all
// the time.
let captures = 0;
let wasRunning = false;
const scopeOf = (core: Core) => {
  const running = core.running();
  if (running && !wasRunning) captures++;
  wasRunning = running;
  return `${core.device()?.id ?? ""}|${captures}|${running}`;
};

/** The search hit the waveform marks; `null` for none. Reactive. */
export function searchHit(core: Core): number | null {
  const h = hit();
  return h.scope === scopeOf(core) ? h.sample : null;
}
/** Moves the search hit to `sample` from outside the Search panel (the
 * waveform's edge arrows): the marker shows it, and the panel's Previous and
 * Next step on from it. */
export function markSearchHit(core: Core, sample: number) {
  hit.set({ scope: scopeOf(core), sample });
}

export function createSearchState(core: Core): SearchState {
  const device = () => core.device()?.id ?? "";
  // A running capture ends the answers' scope; so does a change of device.
  const scope = () => scopeOf(core);
  const pattern = linkedSignal(() => (kept.device === device() ? kept.pattern : ""));
  const answers = linkedSignal<Answers>(() => (kept.scope === scope() ? kept.answers : none));
  const answer = (patch: Partial<Answers>) => {
    const next = { ...answers(), ...patch };
    kept.scope = scope();
    kept.answers = next;
    answers.set(next);
    if ("current" in patch) hit.set({ scope: scope(), sample: next.current });
  };
  return {
    pattern,
    setPattern: (next) => {
      kept.device = device();
      kept.pattern = next;
      pattern.set(next);
      kept.scope = scope();
      kept.answers = none;
      answers.set(none);
      hit.set({ scope: scope(), sample: null });
    },
    answers,
    answer,
    busy: working,
    setBusy: (b) => working.set(b),
  };
}
