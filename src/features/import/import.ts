// The import controller: File > Import as state the menu commands and the
// dialog share. The formats, the DSView CSV detection and the import itself
// are the core's (`App.importFormats`, `App.importPlan`, `App.importFile`); this
// keeps what the UI owns: the native file picker, the option values being
// edited, the error shown and the busy state. A format with options asks for
// them in a dialog after the file is picked; a format without imports at once
// and shows the dialog only when the import fails. One controller per core
// (`importOf`).
import { type Accessor, computed, signal, untracked } from "nsh";
import { App, type ExportOption, type ImportFormat, type PickOpenPathOptions } from "pxstudio-core";
import { t } from "../../i18n";
import { messageOf } from "../../store/act";
import type { Core } from "../../store/core";
import { toast } from "../../ui";
import type { OptionValues } from "../files/exportChoices";
import { withValue } from "../files/exportChoices";
import type { Files } from "../files/files";
import { realDeps } from "../files/files";
import { baseName } from "../files/names";
import { allFilters, formatFilters, formatTitle, reasonText, resolveImportPath } from "./formats";

/** What the controller reaches outside the core; tests replace it. */
export interface ImportDeps {
  /** The native open dialog; `null` when the user cancels. */
  pickOpenPath: (options: PickOpenPathOptions) => Promise<string | null>;
}

export const realImportDeps: ImportDeps = { pickOpenPath: realDeps.pickOpenPath };

/** The file being imported, while the dialog is up or an import runs. */
export interface ImportJob {
  path: string;
  name: string;
  format: ImportFormat;
  /** The file is a CSV that DSView exported: the format was switched to CSV and its options preset. */
  detected: boolean;
}

export interface ImportController {
  /** The import in progress, or `null`. */
  job: Accessor<ImportJob | null>;
  /** The dialog is up: the format has options to ask for, or the import failed. */
  visible: Accessor<boolean>;
  /** The option values the user set (and the presets); the rest are the format's defaults. */
  values: Accessor<OptionValues>;
  /** Why the import failed, in the app's language. */
  error: Accessor<string | null>;
  /** What is wrong with each text option's number, by option id. */
  fieldErrors: Accessor<Record<string, string>>;
  /** The file is being read. */
  busy: Accessor<boolean>;
  /** The formats of the core, in its order; empty until they are known. */
  formats: Accessor<ImportFormat[]>;
  /** File > Import: the native file picker, then the options or the import. `formatId` fixes the format; none detects it from the file. */
  begin: (formatId?: string) => Promise<void>;
  /** A value for one of the format's options. */
  setOption: (option: ExportOption, value: { bool?: boolean; number?: number; text?: string }) => void;
  /** Imports with the values; stays up with the reason when it fails. */
  submit: () => Promise<boolean>;
  /** Drops the import; nothing is created. */
  cancel: () => void;
}

const instances = new WeakMap<Core, ImportController>();

/** The controller of `core`; `files` and `deps` only count on the first call. */
export function importOf(core: Core, files: Files, deps: ImportDeps = realImportDeps): ImportController {
  let controller = instances.get(core);
  if (!controller) {
    controller = createImport(files, deps);
    instances.set(core, controller);
  }
  return controller;
}

/** A 64-bit number option: the core sends it as text with a whole number as its default. */
export const isNumberText = (option: ExportOption): boolean => option.kind === "text" && /^-?\d+$/.test(option.textDefault ?? "");

const decimal = /^-?\d+$/;

/** What is wrong with the options' values: a 64-bit number that is not a whole number written in digits (PXTOOL's "Invalid Option"). */
export function optionErrors(options: ExportOption[], values: OptionValues): Record<string, string> {
  const errors: Record<string, string> = {};
  for (const o of options) {
    const text = values[o.id]?.textValue;
    if (isNumberText(o) && text !== undefined && text !== null && !decimal.test(text)) errors[o.id] = t("import.invalidNumber");
  }
  return errors;
}

export function createImport(files: Files, deps: ImportDeps): ImportController {
  const job = signal<ImportJob | null>(null);
  const values = signal<OptionValues>({});
  const error = signal<string | null>(null);
  const busy = signal(false);
  const formats = signal<ImportFormat[]>([]);
  let loading: Promise<ImportFormat[]> | undefined;

  const load = (): Promise<ImportFormat[]> => {
    // Untracked: the controller is made in a component body, which must not rerun when the formats come.
    const known = untracked(formats);
    if (known.length > 0) return Promise.resolve(known);
    loading ??= App.importFormats().then(
      (list) => {
        formats.set(list);
        return list;
      },
      (e) => {
        loading = undefined;
        throw e;
      },
    );
    return loading;
  };
  void load().catch(() => undefined);

  const options = () => job()?.format.options ?? [];
  const fieldErrors = computed(() => optionErrors(options(), values()));
  const visible = computed(() => job() !== null && (options().length > 0 || error() !== null));

  const reset = () => {
    job.set(null);
    values.set({});
    error.set(null);
  };

  const run = async (): Promise<boolean> => {
    const current = job();
    if (!current || busy()) return false;
    if (Object.keys(fieldErrors()).length > 0) return false;
    busy.set(true);
    error.set(null);
    try {
      const known = new Set(current.format.options.map((o) => o.id));
      await App.importFile(current.path, current.format.id, Object.values(values()).filter((v) => known.has(v.id)));
      toast.success(t("import.imported", { name: current.name }));
      reset();
      return true;
    } catch (e) {
      error.set(reasonText(messageOf(e)));
      return false;
    } finally {
      busy.set(false);
    }
  };

  const controller: ImportController = {
    job,
    visible,
    values,
    error,
    fieldErrors,
    busy,
    formats,
    begin: async (formatId = "") => {
      if (!files.canOpen() || busy() || job() !== null) return;
      let list: ImportFormat[];
      try {
        list = await load();
      } catch (e) {
        toast.error(messageOf(e));
        return;
      }
      const fixed = formatId ? list.find((f) => f.id === formatId) : undefined;
      if (formatId && !fixed) return;
      let picked: string | null;
      try {
        picked = await deps.pickOpenPath({
          title: fixed ? t("import.pickTitle", { format: formatTitle(fixed) }) : t("import.pickAnyTitle"),
          buttonLabel: t("import.import"),
          directory: files.openDir() || undefined,
          filters: fixed ? formatFilters(fixed) : allFilters(list),
        });
      } catch (e) {
        toast.error(messageOf(e));
        return;
      }
      if (!picked) return;
      files.rememberOpenDir(picked);
      const format = resolveImportPath(list, formatId, picked);
      if (!format) {
        toast.error(t("import.unsupported"));
        return;
      }
      const name = baseName(picked);
      busy.set(true);
      let planned: ImportFormat = format;
      let presets: OptionValues = {};
      try {
        const plan = await App.importPlan(picked, format.id);
        planned = list.find((f) => f.id === plan.formatId) ?? format;
        presets = Object.fromEntries(plan.options.map((v) => [v.id, v]));
      } catch (e) {
        toast.error(t("import.failed", { name, format: formatTitle(format) }), { description: reasonText(messageOf(e)) });
        return;
      } finally {
        busy.set(false);
      }
      values.set(presets);
      error.set(null);
      job.set({ path: picked, name, format: planned, detected: planned.id !== format.id });
      // A format without options imports at once; the dialog shows only if that fails.
      if (planned.options.length === 0) await run();
    },
    setOption: (option, value) => {
      values.set(withValue(values(), option, value));
      error.set(null);
    },
    submit: run,
    cancel: () => {
      if (busy()) return;
      reset();
    },
  };
  return controller;
}
