import {validateCatalogs} from "./i18n/catalogs";
import {exportKit, importKit} from "./i18n/kits";
const [command = "check", tag, folder] = process.argv.slice(2);
try {
  if (command === "check") console.log(`Translation catalogues valid: ${(await validateCatalogs()).size} languages.`);
  else if (command === "export" && tag && folder) console.log("Translation kit exported:", await exportKit(tag, folder));
  else if (command === "import" && tag && folder) console.log("Translation kit imported:", await importKit(tag, folder));
  else throw Error("Commands: check, export <locale> <folder>, import <locale> <folder>");
} catch (error) {console.error(error instanceof Error ? error.message : error); process.exitCode = 1;}
