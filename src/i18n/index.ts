// The app's text, in one place. `t(key)` is the text of an app key in the
// language the app shows; keys are the ones of `en.ts` (a key that is not
// there does not compile). Call it where the text is shown, not once into a
// constant: it follows the language, so a view or a menu that calls it
// changes when the language does.
import { addTranslations, t as translate } from "nsh/i18n";
import { en } from "./en";
import { zhCN } from "./zh-CN";
export type TextKey = keyof typeof en;
/** `%{name}` values of a text. */
export type TextParams = Record<string, string | number>;
addTranslations({ en, "zh-CN": zhCN });
/** The text of `key`; `params` fill its `%{name}` patterns. */
export function t(key: TextKey, params?: TextParams): string {
  return translate(key, params);
}
/** A key built from parts (`panel.${id}`), for the ids the app keeps in lists. */
export const keyOf = (key: string) => key as TextKey;
