// "Save captured data?" before the app quits or the device changes: the
// answer is Save (the Save dialog, then on), Don't Save (on) or Cancel (stay).
// The question and its rule are the files feature's (`filesOf(core).unsaved`,
// `needsSavePrompt`: data a hardware device captured and nothing saved);
// this only adds the two moments PXTOOL asks at. One guard per core (`guardOf`).
import { effect, platform, signal, type Accessor } from "nsh";
import { Application } from "nsh/desktop";
import type { CurrentDevice } from "pxstudio-core";
import type { Core } from "../../store/core";
import { filesOf, type Task } from "../files/files";
import { needsSavePrompt } from "../files/names";

/** What the guard reaches outside the core; tests replace it. */
export interface GuardDeps {
  /** Whether "Save captured data?" is asked; the files feature's rule. */
  promptFor: (device: CurrentDevice | null | undefined, unsaved: boolean) => boolean;
  quit: () => void;
  cancelQuit: () => void;
}

export const realDeps: GuardDeps = {
  promptFor: needsSavePrompt,
  quit: () => Application.quit(),
  cancelQuit: () => Application.cancelQuitRequest(),
};

/** What waits for the answer. */
export type Pending = { kind: "quit" } | { kind: "device"; id: string };

export interface QuitGuard {
  pending: Accessor<Pending | null>;
  /** The user asked to quit: quits at once, or asks first. */
  requestQuit: () => void;
  /** Opens device `id`, after the question when it applies. */
  requestDeviceSwitch: (id: string) => void;
  /** Save goes on after the file is written; Don't Save goes on at once. */
  answer: (answer: "save" | "discard") => void;
  /** Stays: the quit is called off, the device is kept. */
  cancel: () => void;
}

const instances = new WeakMap<Core, QuitGuard>();

/** The guard of `core`; `deps` only counts on the first call, which must run in a component (it owns an effect). */
export function guardOf(core: Core, deps: GuardDeps = realDeps): QuitGuard {
  let guard = instances.get(core);
  if (!guard) {
    guard = createGuard(core, deps);
    instances.set(core, guard);
  }
  return guard;
}

/** Asks for the Quit item and the system's quit requests (macOS and Windows: logout, shutdown). */
export function listenForQuit(guard: QuitGuard): () => void {
  let off: (() => void) | undefined;
  try {
    off = Application.on("quitRequest", guard.requestQuit);
    // `mainWindowClose` is macOS's and has no effect in window model v2; asking costs nothing.
    Application.setQuitRequestOptions({ system: true, mainWindowClose: platform.os === "macos" });
  } catch {
    // Platforms without the event: the app quits as the system does.
  }
  return () => off?.();
}

function createGuard(core: Core, deps: GuardDeps): QuitGuard {
  const files = filesOf(core);
  const pending = signal<Pending | null>(null);
  // Set while the Save dialog and the write run for an answer of Save.
  let saving: { then: Pending; staleTask: Task | null; sawDialog: boolean } | null = null;

  const asks = () => deps.promptFor(core.device(), files.unsaved() && core.capture()?.haveData === true);
  const proceed = (what: Pending) => {
    if (what.kind === "quit") deps.quit();
    else core.openDevice(what.id);
  };
  const stay = (what: Pending) => {
    if (what.kind === "quit") deps.cancelQuit();
  };

  // After Save: go on once the file is written; stay when the dialog is closed or the write fails.
  effect(() => {
    if (!saving) return;
    const dialog = files.dialog();
    const task = files.task();
    if (dialog?.type === "save") saving.sawDialog = true;
    if (task && task !== saving.staleTask && task.kind === "save" && task.state === "done") {
      const { then } = saving;
      saving = null;
      proceed(then);
    } else if (saving.sawDialog && dialog === null && !files.busy() && task?.state !== "done") {
      const { then } = saving;
      saving = null;
      stay(then);
    }
  });

  const guard: QuitGuard = {
    pending,
    requestQuit: () => {
      if (asks()) pending.set({ kind: "quit" });
      else deps.quit();
    },
    requestDeviceSwitch: (id) => {
      if (core.device()?.id === id) return;
      if (asks()) pending.set({ kind: "device", id });
      else core.openDevice(id);
    },
    answer: (answer) => {
      const what = pending();
      if (!what) return;
      pending.set(null);
      if (answer === "discard") {
        proceed(what);
        return;
      }
      // The Save dialog opens only when a write can start; if not, the quit or the switch is called off.
      files.showSave();
      if (files.dialog()?.type !== "save") {
        stay(what);
        return;
      }
      saving = { then: what, staleTask: files.task(), sawDialog: true };
    },
    cancel: () => {
      const what = pending();
      if (!what) return;
      pending.set(null);
      stay(what);
    },
  };
  return guard;
}
