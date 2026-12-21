// Command-line open (PXTOOL's `pxtool file.dsl`): the file named on the
// command line of the first launch, and of a later launch while the app runs
// (Windows and Linux with `singleInstance`). macOS passes files as `openFiles`,
// which the files controller already handles.
import { cleanup } from "nsh";
import { Application } from "nsh/desktop";
import type { Files } from "../features/files/files";

const isAbsolute = (path: string) => path.startsWith("/") || path.startsWith("\\") || /^[A-Za-z]:[\\/]/.test(path);

/**
 * The file a command line asks to open: its first argument that is not an option, made absolute
 * against `cwd`. Arguments are untrusted; `Files.requestOpen` checks the path before it opens it.
 */
export function launchPath(args: readonly string[], cwd: string): string | null {
  const first = args.find((a) => a.trim() !== "" && !a.startsWith("-"));
  if (!first) return null;
  if (isAbsolute(first) || !cwd) return first;
  const sep = cwd.includes("\\") && !cwd.includes("/") ? "\\" : "/";
  return `${cwd.replace(/[\\/]+$/, "")}${sep}${first}`;
}

/** Opens the first launch's file and the files of later launches through `files`; stops with the owner. */
export function listenForLaunch(files: Files, app: Pick<typeof Application, "launch" | "on"> = Application) {
  const open = (launch: { args: readonly string[]; cwd: string }) => {
    const path = launchPath(launch.args, launch.cwd);
    if (path) files.requestOpen(path);
  };
  try {
    open(app.launch());
  } catch {
    // Not a desktop app: no command line.
  }
  try {
    cleanup(app.on("secondInstance", open));
  } catch {
    // Platforms without the event.
  }
}
