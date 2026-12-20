// Find Next / Find Previous from the menu and Mod+G: they ask the Search panel
// to step, so the panel's own pattern, position and answers move as when its
// buttons are pressed. The panel registers its step while it is shown; a
// request made before it is shown (the command shows it first) waits for it.
type Step = (forward: boolean) => void;
let handler: Step | null = null;
let pending: boolean | null = null;
/** The Search panel's step; returns the unregister function. */
export function registerStep(step: Step): () => void {
  handler = step;
  if (pending !== null) {
    const forward = pending;
    pending = null;
    queueMicrotask(() => step(forward));
  }
  return () => {
    if (handler === step) handler = null;
  };
}
/** Steps to the next (`forward`) or previous match. */
export function requestStep(forward: boolean) {
  if (handler) handler(forward);
  else pending = forward;
}
