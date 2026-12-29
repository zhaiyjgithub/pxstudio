import { App } from "pxstudio-core";
import { joinPath } from "../names";

/** The folder the fixture starts its dialogs in: the system's temporary folder
 * (`$TMPDIR` or `/tmp` on macOS, `%TEMP%` on Windows). */
export const fixtureHome = App.tempDir();

/** `name` in the temporary folder, joined as the platform writes its paths. */
export const tempPath = (name: string) => joinPath(fixtureHome, name);
