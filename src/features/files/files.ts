// The files controller: open, save and export as state the dialogs, the
// menu and the shortcuts share. The files themselves are the core's
// (`App.openFileInNewTab`, `Session.save`, `Session.export`); this keeps what the
// UI owns: which dialog is up, the path being typed, the recent files, the
// folders last used, and the progress of the one write in flight.
// One controller per core (`filesOf`), made by whichever of the commands
// and the host asks first.
import { cleanup, computed, effect, Storage, signal, untracked, type Accessor } from "nsh";
import { Application, FileDialog, type SaveFileOptions } from "nsh/desktop";
import { exists } from "fs/promises";
import { homedir } from "os";
import { App, type ConfigLoadResult, type CurrentDevice, type ExportFormat, type ExportOption, type PickOpenPathOptions } from "pxstudio-core";
import { t } from "../../i18n";
import { act, messageOf } from "../../store/act";
import type { Core } from "../../store/core";
import { toast } from "../../ui";
import {
  type ExportChoices,
  type OptionValues,
  choicesError,
  defaultChoices,
  exportRequest,
  normalizeChannels,
  withValue,
} from "./exportChoices";
import {
  baseName,
  checkOpenPath,
  configName,
  defaultName,
  dirName,
  dscExtension,
  dslExtension,
  extensionOf,
  extensionOfFormat,
  formatForPath,
  formatsFor,
  initialFormat,
  joinPath,
  needsSavePrompt,
  pushRecent,
  replaceExtension,
  withExtension,
} from "./names";

export const storageKeys = {
  recent: "pxstudio.files.recent.v1",
  dirs: "pxstudio.files.dirs.v1",
  format: "pxstudio.files.format.v1",
  /** The last export choices: original or compressed, and each format's option values. */
  exportChoices: "pxstudio.files.export-choices.v1",
} as const;

/** What the controller reaches outside the core; tests replace it. */
export interface FilesDeps {
  /** The native save dialog; `null` when the user cancels. */
  pickSavePath: (options: SaveFileOptions) => Promise<string | null>;
  /** The native open dialog; `null` when the user cancels. */
  pickOpenPath: (options: PickOpenPathOptions) => Promise<string | null>;
  exists: (path: string) => Promise<boolean>;
  now: () => Date;
  /** Where a dialog starts when no folder was used yet. */
  homeDir: () => string;
  /** Whether "Save captured data?" is asked before a file replaces the capture. */
  promptFor: (device: CurrentDevice | null | undefined, unsaved: boolean) => boolean;
}

export const realDeps: FilesDeps = {
  pickSavePath: (options) => FileDialog.saveFile(options),
  pickOpenPath: (options) => App.pickOpenPath(options),
  // A path the app may not read is "unknown": the write goes on and the core replaces the file.
  exists: async (path) => {
    try {
      return await exists(path);
    } catch {
      return false;
    }
  },
  now: () => new Date(),
  promptFor: needsSavePrompt,
  homeDir: () => {
    try {
      return homedir();
    } catch {
      return "";
    }
  },
};

export type FilesDialog =
  | { type: "open" }
  | { type: "save" }
  | { type: "export" }
  /** "Reset to the default configuration?" before Default replaces the session's settings. */
  | { type: "defaultConfig" }
  /** "Save captured data?" before session `closeId` closes. */
  | { type: "unsaved"; closeId: number };

export type TaskKind = "save" | "export";
/** A write `Files.writeExternal` runs for another feature. */
export interface ExternalWrite {
  /** The save dialog's title. */
  title: string;
  /** The file name to suggest, with its extension. */
  name: string;
  /** The file type: its name and extension (without the dot). */
  filter: { name: string; extension: string };
  /** Which remembered folder it starts in. */
  dir: "protocol";
  run: (path: string, onProgress: (p: number) => void) => Promise<void>;
}

/** The write in flight, or the last one's outcome. */
export interface Task {
  kind: TaskKind;
  path: string;
  name: string;
  /** 0 to 1. */
  progress: number;
  state: "running" | "done" | "failed";
  error: string | null;
}

/** What the Save and Export dialogs edit. */
export interface Draft {
  path: string;
  formatId: string;
  error: string | null;
  /** The file exists and the next Export replaces it. */
  replace: boolean;
  /** An export's range, channels, rows and format options. */
  choices: ExportChoices;
}

export interface Files {
  dialog: Accessor<FilesDialog | null>;
  draft: Accessor<Draft>;
  task: Accessor<Task | null>;
  recent: Accessor<string[]>;
  /** The formats the open device's data goes to. */
  formats: Accessor<ExportFormat[]>;
  /** The Open dialog's path field and its error. */
  openText: Accessor<string>;
  openError: Accessor<string | null>;
  opening: Accessor<boolean>;
  /** A write is in flight. */
  busy: Accessor<boolean>;
  /** Save and Export can start: data, no capture, no write in flight. */
  canWrite: Accessor<boolean>;
  canOpen: Accessor<boolean>;
  /** A capture ended since the last save or open. */
  unsaved: Accessor<boolean>;
  /** The folder the Open dialog and Import start in: the last one a file was taken from, else the home folder. */
  openDir: () => string;
  /** Remembers the folder of `path` as the Open and Import folder. */
  rememberOpenDir: (path: string) => void;
  /** The Open dialog. The file opens in a session of its own, so no capture is replaced. */
  showOpen: () => void;
  /** Opens `path` in a session of its own; from the menu's recent files and the system. */
  requestOpen: (path: string) => void;
  /** Session configuration (`.dsc`) can be stored, loaded or reset: a device is open, no capture, no write in flight. */
  canConfig: Accessor<boolean>;
  /** Asks for a `.dsc` file with the native dialog and applies it to the session; skipped parts show in the toast. `false` when cancelled or failed. */
  loadConfig: () => Promise<boolean>;
  /** Asks where to write the session's configuration (`<driver><mode>.dsc`) and writes it. `false` when cancelled or failed. */
  storeConfig: () => Promise<boolean>;
  /** Asks to reset the session to the driver's defaults (decoders, channels, trigger). */
  defaultConfig: () => void;
  /** The answer to that question; `true` resets. */
  answerDefault: (reset: boolean) => Promise<boolean>;
  /** Closes session `id`, after "Save captured data?" when it holds a capture nothing has saved. */
  requestCloseSession: (id: number) => void;
  setOpenText: (text: string) => void;
  /** Opens what the Open dialog's field holds. */
  submitOpen: () => Promise<boolean>;
  /** The native open dialog for the Open dialog's field. */
  browseOpen: () => Promise<void>;
  showSave: () => void;
  showExport: () => void;
  closeDialog: () => void;
  setPath: (path: string) => void;
  setFormat: (id: string) => void;
  /** An end of the export range: `EDGE` or a cursor's key. */
  setRange: (end: "from" | "to", value: string) => void;
  /** The channels to export; `null` for all. */
  setChannels: (channels: number[] | null) => void;
  /** The channels an export can name (logic channels that are on). */
  exportChannels: () => number[];
  /** Original (every sample) or compressed rows. */
  setOriginal: (original: boolean) => void;
  /** A value for one of the format's own options. */
  setOption: (option: ExportOption, value: { bool?: boolean; number?: number; text?: string }) => void;
  /** What stops the export (an empty range, no channel), for logic data; `null` when it can go. */
  exportError: () => string | null;
  /** The device's data is logic data: the range, channels and rows apply. */
  logicExport: () => boolean;
  /** Stops the running write. */
  cancel: () => void;
  /** A file another feature writes (the protocol list): the system save
   * dialog in `dir`'s last folder, then the write on the progress card.
   * `false` when the user cancels the dialog or the write fails. */
  writeExternal: (request: ExternalWrite) => Promise<boolean>;
  /** The native save dialog for the draft's path. */
  browse: () => Promise<void>;
  /** When the data was captured, for default file names; now when unknown. */
  capturedAt: () => Date;
  /** Writes the file the draft names. */
  submit: () => Promise<boolean>;
  dismissTask: () => void;
  clearRecent: () => void;
  /** A capture the user started: its data is unsaved from now on. */
  captureStarted: () => void;
  /** The answer to "Save captured data?": Save… writes the file, then closes the session. */
  answerUnsaved: (answer: "save" | "discard") => void;
}

const instances = new WeakMap<Core, Files>();

/** The controller of `core`; `deps` only counts on the first call. */
export function filesOf(core: Core, deps: FilesDeps = realDeps): Files {
  let files = instances.get(core);
  if (!files) {
    files = createFiles(core, deps);
    instances.set(core, files);
  }
  return files;
}

const parse = <T,>(text: string | null, fallback: T): T => {
  try {
    return text ? (JSON.parse(text) as T) : fallback;
  } catch {
    return fallback;
  }
};

/** The name a configuration section is shown under. */
const sectionLabel = (section: string): string => {
  switch (section) {
    case "collectMode":
      return t("files.section.collectMode");
    case "deviceOptions":
      return t("files.section.deviceOptions");
    case "channels":
      return t("files.section.channels");
    case "trigger":
      return t("files.section.trigger");
    case "decoders":
      return t("files.section.decoders");
    default:
      return section;
  }
};

const emptyDraft: Draft = { path: "", formatId: "", error: null, replace: false, choices: defaultChoices() };

export function createFiles(core: Core, deps: FilesDeps): Files {
  const dialog = signal<FilesDialog | null>(null);
  const draft = signal<Draft>(emptyDraft);
  const task = signal<Task | null>(null);
  const recent = signal<string[]>([]);
  const dirs = signal<{ open: string; export: string; protocol: string; session: string }>({
    open: "",
    export: "",
    protocol: "",
    session: "",
  });
  const lastFormat = signal<string | null>(null);
  const allFormats = signal<ExportFormat[]>([]);
  const remembered = signal<{ original: boolean; options: Record<string, OptionValues> }>({ original: false, options: {} });
  const openText = signal("");
  const openError = signal<string | null>(null);
  const opening = signal(false);
  // A session configuration is being read or written.
  const configuring = signal(false);
  const unsaved = signal(false);
  // The unsaved flag of the sessions in the background, by id.
  const unsavedBy = new Map<number, boolean>();
  let heldBy: number | undefined;
  // The session to close once its Save succeeds.
  let closeAfterSave: number | null = null;

  void Storage.getItem(storageKeys.recent).then((t) => recent.set(parse<string[]>(t, []).filter((p) => typeof p === "string")));
  void Storage.getItem(storageKeys.dirs).then((t) => dirs.set({ open: "", export: "", protocol: "", session: "", ...parse(t, {}) }));
  void Storage.getItem(storageKeys.format).then((t) => lastFormat.set(t));
  void Storage.getItem(storageKeys.exportChoices).then((t) =>
    remembered.set({ original: false, options: {}, ...parse<Partial<{ original: boolean; options: Record<string, OptionValues> }>>(t, {}) }),
  );
  void App.exportFormats().then(allFormats.set, () => undefined);

  const formats = computed(() => formatsFor(allFormats(), core.device()?.workMode));
  const busy = computed(() => task()?.state === "running");
  const canWrite = computed(() => core.session() !== undefined && !core.running() && !busy() && core.capture()?.haveData === true);
  const canOpen = computed(() => core.session() !== undefined && !core.running() && !busy());
  const canConfig = computed(() => core.session() !== undefined && core.device() != null && !core.running() && !busy() && !configuring());

  // A capture leaves data nothing has saved; a save or an open clears it. The
  // commands say when they start one (`captureStarted`); for a capture started
  // elsewhere, new data counts: data that was not there, or a different amount
  // (an instant capture can start and stop between two of the core's updates).
  // The data there before the controller came is not counted.
  let seen: { running: boolean; data: boolean; samples: number } | null = null;
  // When the data was captured, for default file names (PXTOOL's session time: the
  // capture's start; PXTOOL uses the trigger's time when there is one, which the
  // bridge does not report). Data opened from a file, or there before the
  // controller came, has none: the names use the time of the dialog.
  let capturedAt: Date | null = null;
  effect(() => {
    const status = core.capture();
    if (!status) return;
    // Another session is the active one: its flag, and a new start for the
    // comparison below (the data that appeared is not a capture).
    const active = core.activeSessionId();
    if (active !== heldBy) {
      if (heldBy !== undefined) unsavedBy.set(heldBy, untracked(unsaved));
      heldBy = active;
      seen = null;
      // Written after the run, as the capture's end below.
      const flag = active === undefined ? false : (unsavedBy.get(active) ?? false);
      setTimeout(() => unsaved.set(flag), 0);
    }
    const running = status.state === "starting" || status.state === "recording" || status.state === "stopping";
    const data = status.haveData && status.state === "stopped";
    const fresh = seen !== null && data && (seen.running || !seen.data || seen.samples !== status.samples);
    if (running && !seen?.running) capturedAt = deps.now();
    if (core.device()?.isFile === true) capturedAt = null;
    seen = { running, data, samples: status.samples };
    // Written after the run: a reaction to the capture's end, not a value that follows it.
    if (fresh && core.device()?.isFile !== true) setTimeout(() => unsaved.set(true), 0);
  });

  const rememberRecent = (path: string) => {
    recent.set(pushRecent(recent(), path));
    void Storage.setItem(storageKeys.recent, JSON.stringify(recent()));
  };
  const rememberDir = (which: "open" | "export" | "protocol" | "session", path: string) => {
    const dir = dirName(path);
    if (!dir || dirs()[which] === dir) return;
    dirs.set({ ...dirs(), [which]: dir });
    void Storage.setItem(storageKeys.dirs, JSON.stringify(dirs()));
  };
  const startDir = (which: "open" | "export" | "protocol" | "session") => dirs()[which] || deps.homeDir();

  const defaultDraft = (kind: TaskKind): Draft => {
    const device = core.device();
    if (kind === "save") {
      return { ...emptyDraft, path: joinPath(startDir("export"), defaultName(device, capturedAt ?? deps.now(), dslExtension)) };
    }
    const format = initialFormat(formats(), lastFormat());
    return {
      ...emptyDraft,
      formatId: format?.id ?? "",
      choices: { ...defaultChoices(remembered().original), values: remembered().options[format?.id ?? ""] ?? {} },
      path: joinPath(startDir("export"), defaultName(device, capturedAt ?? deps.now(), extensionOfFormat(format) || "csv")),
    };
  };

  const cursors = () => core.viewState()?.cursors ?? [];
  const logicExport = () => core.device()?.workMode === "logic";
  const exportChannels = () => core.traces().filter((t) => t.kind === "logic" && t.enabled).map((t) => t.index);
  const files: Files = {
    dialog,
    draft,
    task,
    recent,
    formats,
    openText,
    openError,
    opening,
    busy,
    canWrite,
    canOpen,
    canConfig,
    unsaved,

    openDir: () => startDir("open"),
    rememberOpenDir: (path) => rememberDir("open", path),
    showOpen: () => {
      if (!canOpen()) return;
      openError.set(null);
      openText.set(openText() || recent()[0] || joinPath(startDir("open"), ""));
      dialog.set({ type: "open" });
    },
    requestOpen: (path) => {
      if (!canOpen()) return;
      act(open(path, "toast"));
    },
    loadConfig: async () => {
      const session = core.session();
      if (!session || !canConfig()) return false;
      let picked: string | null;
      try {
        picked = await deps.pickOpenPath({
          title: t("files.loadConfigTitle"),
          buttonLabel: t("files.open"),
          directory: startDir("session") || undefined,
          filters: [{ name: t("files.configFilter"), extensions: [dscExtension] }],
        });
      } catch (e) {
        toast.error(messageOf(e));
        return false;
      }
      if (!picked) return false;
      const name = baseName(picked);
      configuring.set(true);
      try {
        const result = await session.loadConfig(picked);
        rememberDir("session", picked);
        reportConfig(t("files.configLoaded", { name }), t("files.configLoadedPartly", { name }), result);
        return true;
      } catch (e) {
        toast.error(t("files.configLoadFailed", { name }), { description: messageOf(e) });
        return false;
      } finally {
        configuring.set(false);
      }
    },
    storeConfig: async () => {
      const session = core.session();
      if (!session || !canConfig()) return false;
      let picked: string | null;
      try {
        picked = await deps.pickSavePath({
          title: t("files.storeConfigTitle"),
          buttonLabel: t("files.save"),
          fileName: configName(core.device()),
          directory: startDir("session") || undefined,
          filters: [{ name: t("files.configFilter"), extensions: [dscExtension] }],
        });
      } catch (e) {
        toast.error(messageOf(e));
        return false;
      }
      if (!picked) return false;
      // PXTOOL adds .dsc to any other extension.
      const path = extensionOf(picked) === dscExtension ? picked : `${picked}.${dscExtension}`;
      const name = baseName(path);
      configuring.set(true);
      try {
        await session.storeConfig(path);
        rememberDir("session", path);
        toast.success(t("files.configStored", { name }));
        return true;
      } catch (e) {
        toast.error(t("files.configStoreFailed", { name }), { description: messageOf(e) });
        return false;
      } finally {
        configuring.set(false);
      }
    },
    defaultConfig: () => {
      if (!canConfig()) return;
      dialog.set({ type: "defaultConfig" });
    },
    answerDefault: async (reset) => {
      if (dialog()?.type !== "defaultConfig") return false;
      dialog.set(null);
      const session = core.session();
      if (!reset || !session || !canConfig()) return false;
      configuring.set(true);
      try {
        const result = await session.defaultConfig();
        reportConfig(t("files.configDefaulted"), t("files.configDefaultedPartly"), result);
        return true;
      } catch (e) {
        toast.error(t("files.configDefaultFailed"), { description: messageOf(e) });
        return false;
      } finally {
        configuring.set(false);
      }
    },
    requestCloseSession: (id) => {
      const info = core.sessions().find((s) => s.id === id);
      if (!info || core.sessions().length < 2) return;
      // A session in the background is asked about once it is shown (PXTOOL
      // switches to the tab first, so the data to save is the one on screen).
      const held = info.active ? unsaved() : (unsavedBy.get(id) ?? false);
      if (held && info.haveData && !info.running && (info.active ? deps.promptFor(core.device(), true) : info.kind === "device")) {
        if (!info.active) core.activateSession(id);
        dialog.set({ type: "unsaved", closeId: id });
        return;
      }
      core.closeSession(id);
    },
    setOpenText: (text) => {
      openText.set(text);
      openError.set(null);
    },
    submitOpen: () => open(openText().trim(), "dialog"),

    showSave: () => {
      if (!canWrite()) return;
      draft.set(defaultDraft("save"));
      dialog.set({ type: "save" });
    },
    showExport: () => {
      if (!canWrite()) return;
      draft.set(defaultDraft("export"));
      dialog.set({ type: "export" });
    },
    closeDialog: () => {
      closeAfterSave = null;
      dialog.set(null);
    },

    setPath: (path) => draft.set({ ...draft(), path, error: null, replace: false }),
    setFormat: (id) => {
      const next = formats().find((f) => f.id === id);
      if (!next) return;
      const d = draft();
      // The extension follows the format while it is one of the formats' own (or none).
      const ext = extensionOf(d.path);
      const follows = !ext || formatForPath(formats(), d.path) !== undefined;
      const path = follows ? replaceExtension(d.path, extensionOfFormat(next)) : d.path;
      draft.set({ ...d, formatId: id, path, error: null, replace: false, choices: { ...d.choices, values: remembered().options[id] ?? {} } });
    },
    setRange: (end, value) => draft.set({ ...draft(), choices: { ...draft().choices, [end]: value } }),
    setChannels: (channels) =>
      draft.set({ ...draft(), choices: { ...draft().choices, channels: channels === null ? null : normalizeChannels(channels, exportChannels()) } }),
    exportChannels,
    setOriginal: (original) => draft.set({ ...draft(), choices: { ...draft().choices, original } }),
    setOption: (option, value) =>
      draft.set({ ...draft(), choices: { ...draft().choices, values: withValue(draft().choices.values, option, value) } }),
    logicExport,
    exportError: () => (dialog()?.type === "export" ? choicesError(draft().choices, cursors(), logicExport()) : null),
    capturedAt: () => capturedAt ?? deps.now(),
    writeExternal: async (request) => {
      if (busy()) return false;
      let picked: string | null;
      try {
        picked = await deps.pickSavePath({
          title: request.title,
          buttonLabel: t("files.export"),
          fileName: request.name,
          directory: startDir(request.dir) || undefined,
          filters: [{ name: request.filter.name, extensions: [request.filter.extension] }],
        });
      } catch (e) {
        toast.error(messageOf(e));
        return false;
      }
      if (!picked) return false;
      const path = withExtension(picked, request.filter.extension);
      const ok = await write("export", path, (onProgress) => request.run(path, onProgress));
      if (ok) rememberDir(request.dir, path);
      return ok;
    },
    cancel: () => {
      if (task()?.state === "running") act(core.session()?.cancelTransfer());
    },
    browseOpen: async () => {
      try {
        const picked = await deps.pickOpenPath({
          title: t("files.openTitle"),
          buttonLabel: t("files.open"),
          directory: dirName(openText()) || startDir("open") || undefined,
          filters: [{ name: t("files.dataFilter"), extensions: [dslExtension] }],
        });
        if (picked) {
          openText.set(picked);
          openError.set(null);
        }
      } catch (e) {
        openError.set(messageOf(e));
      }
    },
    browse: async () => {
      const d = draft();
      const save = dialog()?.type === "save";
      const format = formats().find((f) => f.id === d.formatId);
      try {
        const picked = await deps.pickSavePath({
          title: save ? t("files.saveTitle") : t("files.exportTitle"),
          buttonLabel: save ? t("files.save") : t("files.export"),
          fileName: baseName(d.path) || undefined,
          directory: dirName(d.path) || startDir("export") || undefined,
          filters: save
            ? [{ name: t("files.dataFilter"), extensions: [dslExtension] }]
            : format
              ? [{ name: format.description, extensions: format.extensions }]
              : undefined,
        });
        // The native dialog asked about replacing a file.
        if (picked) draft.set({ ...draft(), path: picked, error: null, replace: true });
      } catch (e) {
        draft.set({ ...draft(), error: messageOf(e) });
      }
    },
    submit: async () => {
      const kind = dialog()?.type;
      if (kind !== "save" && kind !== "export") return false;
      const d = draft();
      const session = core.session();
      if (!session) return false;
      let path = d.path.trim();
      if (!path || path.endsWith("/") || path.endsWith("\\")) {
        draft.set({ ...d, error: t("files.chooseWhere") });
        return false;
      }
      let format: ExportFormat | undefined;
      if (kind === "save") {
        if (extensionOf(path) !== dslExtension) path += `.${dslExtension}`;
      } else {
        format = formats().find((f) => f.id === d.formatId);
        if (!format) {
          draft.set({ ...d, error: t("files.chooseFormat") });
          return false;
        }
        path = withExtension(path, extensionOfFormat(format));
      }
      if (!d.replace && (await deps.exists(path))) {
        draft.set({ ...d, path, error: `${baseName(path)} exists. Press Replace to overwrite it.`, replace: true });
        return false;
      }
      if (kind === "export" && choicesError(d.choices, cursors(), logicExport())) return false;
      dialog.set(null);
      const done = (): void => {
        rememberDir("export", path);
        if (kind === "save") {
          unsaved.set(false);
          if (closeAfterSave !== null) {
            const id = closeAfterSave;
            closeAfterSave = null;
            core.closeSession(id);
          }
        } else if (format) {
          lastFormat.set(format.id);
          void Storage.setItem(storageKeys.format, format.id);
          remembered.set({ original: d.choices.original, options: { ...remembered().options, [format.id]: d.choices.values } });
          void Storage.setItem(storageKeys.exportChoices, JSON.stringify(remembered()));
        }
      };
      return write(kind, path, (onProgress) =>
        kind === "save" ? session.save(path, onProgress) : session.export({ path, format: format!.id, ...exportRequest(d.choices, format!, logicExport(), cursors()) }, onProgress),
      ).then((ok) => {
        if (ok) done();
        return ok;
      });
    },
    dismissTask: () => {
      if (task()?.state !== "running") task.set(null);
    },
    clearRecent: () => {
      recent.set([]);
      void Storage.setItem(storageKeys.recent, "[]");
    },
    captureStarted: () => {
      if (core.device()?.isFile !== true) unsaved.set(true);
    },
    answerUnsaved: (answer) => {
      const d = dialog();
      if (d?.type !== "unsaved") return;
      if (answer === "save") {
        dialog.set(null);
        files.showSave();
        // showSave keeps the dialog closed while nothing can be written.
        closeAfterSave = dialog()?.type === "save" ? d.closeId : null;
        return;
      }
      unsaved.set(false);
      dialog.set(null);
      core.closeSession(d.closeId);
    },
  };

  /** The toast after a configuration was applied: plain when everything was, with the skipped parts listed when not. */
  function reportConfig(done: string, partly: string, result: ConfigLoadResult): void {
    const skipped = [
      ...result.skipped.map((s) => `${sectionLabel(s.section)}: ${s.reason}`),
      ...result.decoders.filter((r) => r.instanceId == null || r.error).map((r) => `${r.savedId}: ${r.error ?? t("files.skipped")}`),
    ];
    if (skipped.length === 0) toast.success(done);
    else toast.warning(partly, { description: skipped.join("; ") });
  }

  /** Opens `path`; the dialog shows a failure inline, the menu's recent files in a toast. */
  async function open(path: string, via: "dialog" | "toast"): Promise<boolean> {
    const invalid = checkOpenPath(path);
    const fail = (message: string) => {
      if (via === "dialog") openError.set(message);
      else toast.error(message);
      return false;
    };
    if (invalid) return fail(invalid);
    if (opening()) return false;
    opening.set(true);
    try {
      const session = await core.openFileInNewTab(path);
      rememberRecent(path);
      rememberDir("open", path);
      if (via === "dialog") dialog.set(null);
      const results = await session.loadResults();
      const skipped = results.filter((r) => r.instanceId == null || r.error);
      if (skipped.length > 0) {
        toast.warning(t("files.openedPartly", { name: baseName(path), skipped: skipped.length, total: results.length }), {
          description: skipped.map((r) => `${r.savedId}: ${r.error ?? t("files.skipped")}`).join(", "),
        });
      } else {
        toast.success(t("files.opened", { name: baseName(path) }));
      }
      return true;
    } catch (e) {
      return fail(t("files.openFailed", { name: baseName(path), reason: messageOf(e) }));
    } finally {
      opening.set(false);
    }
  }

  let hide: ReturnType<typeof setTimeout> | undefined;
  /** Runs one write and keeps its progress in `task`. */
  async function write(kind: TaskKind, path: string, run: (onProgress: (p: number) => void) => Promise<void>): Promise<boolean> {
    if (hide) clearTimeout(hide);
    const name = baseName(path);
    task.set({ kind, path, name, progress: 0, state: "running", error: null });
    try {
      await run((progress) => {
        const t = task();
        if (t?.state === "running") task.set({ ...t, progress });
      });
      task.set({ kind, path, name, progress: 1, state: "done", error: null });
      toast.success(kind === "save" ? t("files.saved", { name }) : t("files.exported", { name }));
      // A success clears itself; a failure stays until it is dismissed.
      hide = setTimeout(() => {
        if (task()?.state === "done") task.set(null);
      }, 4000);
      return true;
    } catch (e) {
      // A stop the user asked for is not a failure: no error card, a plain note.
      if ((e as { code?: string } | null)?.code === "cancelled") {
        task.set(null);
        toast.info(kind === "save" ? t("files.saveCancelled") : t("files.exportCancelled"));
        return false;
      }
      const error = messageOf(e);
      task.set({ kind, path, name, progress: task()?.progress ?? 0, state: "failed", error });
      toast.error(kind === "save" ? t("files.saveFailed", { name }) : t("files.exportFailed", { name }), { description: error });
      return false;
    }
  }

  // Files the system opens the app with (Finder's Open With, a Dock drop).
  let off: (() => void) | undefined;
  try {
    off = Application.on("openFiles", (e) => {
      const first = e.paths[0];
      if (first) files.requestOpen(first);
    });
  } catch {
    // Platforms without the event.
  }
  cleanup(() => off?.());

  return files;
}
