// What the About command shows: the dialog. Mount it once in the shell.
import type { Core } from "../../store/core";
import { AboutDialog } from "./AboutDialog";
import { aboutOf } from "./about";
export function AboutHost(props: { core: Core }) {
  return <AboutDialog about={aboutOf(props.core)} />;
}
