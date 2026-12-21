// The resources: every English key has a Chinese text with the same %{names}, no key is another
// key followed by a dot, and `t` reads the language it is asked for.
import { expect, test } from "nsh/test";
import { en } from "./en";
import { t } from "./index";
import { zhCN } from "./zh-CN";
const names = (text: string) => [...text.matchAll(/%\{(\w+)\}/g)].map((m) => m[1]).sort();
test("English and Chinese have the same keys and the same %{names}", () => {
  const keys = Object.keys(en);
  expect(Object.keys(zhCN).sort()).toEqual([...keys].sort());
  for (const key of keys) {
    expect(`${key}: ${names(zhCN[key as keyof typeof en]).join()}`).toBe(`${key}: ${names(en[key as keyof typeof en]).join()}`);
  }
});
test("no key is the start of another key", () => {
  const keys = new Set(Object.keys(en));
  for (const key of keys) {
    const parts = key.split(".");
    for (let i = 1; i < parts.length; i++) expect(`${key}: ${keys.has(parts.slice(0, i).join("."))}`).toBe(`${key}: false`);
  }
});
test("t fills the names and answers in the language it is asked for", () => {
  expect(t("files.opened", { name: "a.dsl" })).toBe("Opened a.dsl");
  expect(t("files.opened", { name: "a.dsl", locale: "zh-CN" })).toBe("已打开 a.dsl");
});
