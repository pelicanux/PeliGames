import {test, expect, afterEach} from "bun:test";
import {mkdtemp, mkdir, writeFile, readFile, rm} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {checkMessages, definitionErrors, placeholders, validateCatalogs} from "./catalogs";
import {exportKit, importKit} from "./kits";
const folders: string[] = [];
afterEach(async () => {for (const folder of folders.splice(0)) await rm(folder, {recursive: true, force: true});});
async function fixture() {
  const root = await mkdtemp(join(tmpdir(), "peligames-i18n-")); folders.push(root);
  const folder = join(root, "native/app/locales/en"); await mkdir(folder, {recursive: true});
  await writeFile(join(folder, "language.json"), JSON.stringify({nativeName: "English", direction: "ltr", aliases: [], published: true}));
  await writeFile(join(folder, "common.json"), JSON.stringify({greet: "Hello {{name}}", count_one: "{{count}} item", count_other: "{{count}} items"}));
  return root;
}
test("current catalogues are complete and preserve variables", async () => {expect((await validateCatalogs()).size).toBeGreaterThanOrEqual(2);});
test("missing keys, misspelled variables and arbitrary plural-looking keys fail", () => {
  const base = {greet: "Hello {{name}}", count_one: "{{count}} item", count_other: "{{count}} items"};
  expect(placeholders("{{count}} / {name}")).toEqual(["count", "name"]);
  expect(checkMessages(base, {greet: "Hola {{user}}"}, "es").join(" ")).toContain("variables differ");
  expect(checkMessages(base, {invented_one: "X"}, "es", true).join(" ")).toContain("unknown key");
  expect(checkMessages(base, {greet: "مرحبا {{name}}", count_one: "{{count}}", count_other: "{{count}}"}, "ar", false, "ar").join(" ")).toContain("count_two");
  expect(definitionErrors({id: "../invalid", nativeName: "x", direction: "rtl", aliases: [], published: true})).not.toBeEmpty();
});
test("export/import supports a third language with extra plural categories", async () => {
  const root = await fixture(), kit = join(root, "kit"); await exportKit("ar", kit, root);
  const path = join(kit, "common.json"), messages = JSON.parse(await readFile(path, "utf8"));
  expect(messages.count_few.source).toBe("{{count}} items");
  for (const entry of Object.values(messages) as {source: string; translation: string}[]) entry.translation = entry.source;
  messages.greet.translation = "مرحبا {{name}}";
  await writeFile(path, JSON.stringify(messages));
  await writeFile(join(kit, "language.json"), JSON.stringify({nativeName: "العربية", direction: "rtl", aliases: ["ar-EG"], published: true}));
  await importKit("ar", kit, root);
  const imported = (await validateCatalogs(join(root, "native/app/locales"))).get("ar")!;
  expect(imported.definition.direction).toBe("rtl"); expect(imported.messages.common.count_few).toBe("{{count}} items");
});
test("incomplete kits remain drafts; invalid imports leave the previous catalogue untouched", async () => {
  const root = await fixture(), kit = join(root, "kit"); await exportKit("es", kit, root);
  await importKit("es", kit, root);
  const target = join(root, "native/app/locales/es/common.json"), before = await readFile(target, "utf8");
  const path = join(kit, "common.json"), messages = JSON.parse(await readFile(path, "utf8")); messages.greet.translation = "Hola {{wrong}}";
  await writeFile(path, JSON.stringify(messages)); await expect(importKit("es", kit, root)).rejects.toThrow("variables differ");
  expect(await readFile(target, "utf8")).toBe(before);
  await expect(importKit("../escape", kit, root)).rejects.toThrow();
});
