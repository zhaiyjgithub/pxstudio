// Converts PXTOOL's translation tables (lang/{en,cn,tw}/**/*.json, each a list
// of { id, text }) into the glossary the app's translators work from:
//
//   src/i18n/glossary/en.json, zh-CN.json, zh-TW.json   id -> text
//   src/i18n/glossary/pxtool-ids.json                   app key -> PXTOOL id
//
// The glossary is a seed, not a table the app loads: PXTOOL has about 340
// English strings, the app has its own. An app key maps to a PXTOOL id where
// the English text is the same (ignoring Qt's `&` mnemonics, a trailing `...`
// or `:` and case), so the Chinese of that id is the term PXTOOL's users know.
// `--check` prints the mapping and the zh-CN texts that differ from PXTOOL's
// for a mapped key, so a translator sees where the app departs on purpose.
//
//   node scripts/i18n-glossary.mjs [path/to/DSView/lang] [--check]
//   (without the path: $PXTOOL_LANG, else ../DSView/lang beside the repo)
//
// Node 22.6+ runs it as is (it reads `src/i18n/*.ts` with type stripping).
import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const check = args.includes("--check");
// The DSView checkout: the argument, else `PXTOOL_LANG`, else the first sibling of the repo (or of its worktree) that has one.
const langDir = resolve(
  args.find((a) => !a.startsWith("--")) ??
    process.env.PXTOOL_LANG ??
    ["../DSView/lang", "../../../DSView/lang"].map((p) => join(root, p)).find((p) => existsSync(p)) ??
    join(root, "../DSView/lang"),
);
const out = join(root, "src/i18n/glossary");
// PXTOOL's folder names -> BCP 47 tags.
const folders = { en: "en", cn: "zh-CN", tw: "zh-TW" };

function files(dir) {
  return readdirSync(dir).flatMap((name) => {
    const p = join(dir, name);
    return statSync(p).isDirectory() ? files(p) : p.endsWith(".json") ? [p] : [];
  });
}
/** Qt's `&L` mnemonic marks the key for a menu item; the app does not use them. */
const plain = (text) => text.replace(/&(?!&)/g, "").replace(/&&/g, "&");
/** What two texts are compared by. */
const norm = (text) =>
  plain(text)
    .replace(/(\.\.\.|…|:|：)\s*$/, "")
    .replace(/\s+/g, " ")
    .trim()
    .toLowerCase();

const tables = {};
for (const [folder, tag] of Object.entries(folders)) {
  const table = {};
  for (const file of files(join(langDir, folder)).sort()) {
    for (const entry of JSON.parse(readFileSync(file, "utf8"))) {
      if (typeof entry?.id !== "string" || typeof entry?.text !== "string") continue;
      if (entry.id in table) console.warn(`${tag}: ${entry.id} is in more than one file; the later one wins`);
      table[entry.id] = plain(entry.text);
    }
  }
  tables[tag] = table;
}

const { en } = await import(pathToFileURL(join(root, "src/i18n/en.ts")).href);
const byText = new Map();
for (const [id, text] of Object.entries(tables.en)) {
  const k = norm(text);
  // The first id for a text wins: PXTOOL repeats some texts under several ids.
  if (k && !byText.has(k)) byText.set(k, id);
}
const mapping = {};
for (const [key, text] of Object.entries(en)) {
  const id = byText.get(norm(text));
  if (id) mapping[key] = id;
}

mkdirSync(out, { recursive: true });
const write = (name, data) => writeFileSync(join(out, name), `${JSON.stringify(data, null, 2)}\n`);
for (const [tag, table] of Object.entries(tables)) write(`${tag}.json`, table);
write("pxtool-ids.json", mapping);
const counts = Object.entries(tables).map(([tag, t]) => `${tag} ${Object.keys(t).length}`);
console.log(`glossary: ${counts.join(", ")}; ${Object.keys(mapping).length} of ${Object.keys(en).length} app keys map to a PXTOOL id`);

if (check) {
  const { zhCN } = await import(pathToFileURL(join(root, "src/i18n/zh-CN.ts")).href);
  for (const [key, id] of Object.entries(mapping)) {
    const pxtool = tables["zh-CN"][id];
    const app = zhCN[key];
    const same = pxtool !== undefined && norm(pxtool) === norm(app ?? "");
    console.log(`${same ? "=" : "~"} ${key.padEnd(34)} ${id.padEnd(36)} ${app ?? "(none)"}${same ? "" : `   PXTOOL: ${pxtool ?? "(none)"}`}`);
  }
}
