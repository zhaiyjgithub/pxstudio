// The language the user picked: `system` follows the operating system's
// (the first of its preferred languages the app has text in, else English),
// the others show that language whatever the system's. Saved like the other
// preferences; read by the shell at launch (`loadLanguage`).
import { setLocale } from "nsh/i18n";
import { signal, Storage } from "nsh";
export type Language = "system" | "en" | "zh-CN";
/** The choices, in the order Settings lists them; each is named in its own language. */
export const languages: { value: Language; name: string }[] = [
  { value: "en", name: "English" },
  { value: "zh-CN", name: "简体中文" },
];
export const languageKey = "pxstudio.language.v1";
const current = signal<Language>("system");
/** The chosen language. */
export const language = current;
const apply = (l: Language) => setLocale(l === "system" ? null : l);
/** Reads the saved choice and shows it. */
export async function loadLanguage(): Promise<Language> {
  const saved = await Storage.getItem(languageKey);
  const l: Language = saved === "en" || saved === "zh-CN" ? saved : "system";
  current.set(l);
  apply(l);
  return l;
}
/** Shows `l` now and keeps it for the next launch. */
export function setLanguage(l: Language) {
  current.set(l);
  apply(l);
  if (l === "system") void Storage.removeItem(languageKey);
  else void Storage.setItem(languageKey, l);
}
