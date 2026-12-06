// Copies the version from package.json into the Rust crate (Cargo.toml + Cargo.lock).
// Runs automatically from `npm version`; tauri.conf.json reads package.json directly.
import { readFileSync, writeFileSync } from "node:fs";

const { version } = JSON.parse(readFileSync("package.json", "utf8"));

function replace(file, pattern, label) {
  const text = readFileSync(file, "utf8");
  if (!pattern.test(text)) throw new Error(`${label} version not found in ${file}`);
  writeFileSync(file, text.replace(pattern, `$1${version}$2`));
}

// \r?\n: checkouts on Windows (e.g. CI runners) may use CRLF line endings.
replace("src-tauri/Cargo.toml", /(\[package\][^[]*?\r?\nversion = ")[^"]+(")/, "package");
replace("src-tauri/Cargo.lock", /(\r?\nname = "lumo"\r?\nversion = ")[^"]+(")/, "lumo");
console.log(`Version set to ${version}`);
