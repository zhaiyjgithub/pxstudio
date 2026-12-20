// The About controller: whether the dialog is up, and what it shows about the
// app. One per core (`aboutOf`). The app's own version comes from `appInfo()`;
// the architecture and a changelog are not available (see DESIGN.md, About).
import { appInfo, openUrl, platform, signal, type Accessor } from "nsh";
import type { Core } from "../../store/core";
/** What the dialog reads outside the controller; tests replace it. */
export interface AboutDeps {
  info: () => { name: string; version: string; build: string; development: boolean };
  /** The operating system, as `macOS 15.1`. */
  system: () => string;
  openLink: (url: string) => void;
}
const osNames: Record<string, string> = {
  macos: "macOS",
  windows: "Windows",
  linux: "Linux",
  ios: "iOS",
  android: "Android",
  web: "Web",
};
export const realDeps: AboutDeps = {
  info: () => {
    const i = appInfo();
    return {
      name: i.name ?? "PXStudio",
      version: i.version ?? "",
      build: i.build === null ? "" : String(i.build),
      development: i.development,
    };
  },
  system: () => `${osNames[platform.os] ?? platform.os} ${platform.version}`.trim(),
  // A link that cannot be opened is not an error the user can act on.
  openLink: (url) => void openUrl(url).catch(() => undefined),
};
export interface About {
  open: Accessor<boolean>;
  show: () => void;
  close: () => void;
  deps: AboutDeps;
}
function createAbout(deps: AboutDeps): About {
  const open = signal(false);
  return { open, show: () => open.set(true), close: () => open.set(false), deps };
}
const instances = new WeakMap<Core, About>();
/** The About controller of `core`; `deps` only counts on the first call. */
export function aboutOf(core: Core, deps: AboutDeps = realDeps): About {
  let about = instances.get(core);
  if (!about) {
    about = createAbout(deps);
    instances.set(core, about);
  }
  return about;
}
