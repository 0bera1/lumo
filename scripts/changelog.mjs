// Builds bilingual (English / Turkish) release notes from the commits since the previous tag.
//
//   node scripts/changelog.mjs v0.2.0 > notes.md
//
// The commit subject is the English entry. An optional "TR: ..." line in the commit body is
// the Turkish entry (falls back to the English subject). Subjects starting with Add/Fix are
// grouped as features/fixes; "Release vX.Y.Z" commits are skipped.
import { execFileSync } from "node:child_process";

const git = (...args) =>
  execFileSync("git", args, { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();

const tag = process.argv[2] ?? git("describe", "--tags", "--abbrev=0");
let previous = "";
try {
  previous = git("describe", "--tags", "--abbrev=0", `${tag}^`);
} catch {
  // first release: use the whole history
}
const range = previous ? `${previous}..${tag}` : tag;

const SEP = "\u001e";
const commits = git("log", "--no-merges", `--format=%s%x1f%b${SEP}`, range)
  .split(SEP)
  .map((c) => c.trim())
  .filter(Boolean)
  .map((c) => {
    const [subject, body = ""] = c.split("\u001f");
    const tr = body.match(/^TR:\s*(.+)$/m)?.[1].trim();
    return { en: subject.trim(), tr: tr || subject.trim() };
  })
  .filter((c) => !/^Release v\d/.test(c.en));

const groups = [
  { test: /^(Add|Implement|Support|Introduce)\b/i, en: "New features", tr: "Yeni özellikler" },
  { test: /^Fix\b/i, en: "Fixes", tr: "Düzeltmeler" },
  { test: () => true, en: "Changes", tr: "Değişiklikler" },
];

function section(lang) {
  const out = [];
  const used = new Set();
  for (const g of groups) {
    const items = commits.filter((c) => !used.has(c) && (g.test instanceof RegExp ? g.test.test(c.en) : true));
    items.forEach((c) => used.add(c));
    if (items.length) out.push(`### ${g[lang]}\n\n${items.map((c) => `- ${c[lang]}`).join("\n")}`);
  }
  return out.join("\n\n") || (lang === "en" ? "_No changes._" : "_Değişiklik yok._");
}

const repo = process.env.GITHUB_REPOSITORY;
const compare = previous && repo ? `\n\n**Full changelog / Tüm değişiklikler:** https://github.com/${repo}/compare/${previous}...${tag}` : "";

const installer = `Lumo_${tag.replace(/^v/, "")}_x64-setup.exe`;
console.log(`## 🇬🇧 English

Download **${installer}** below and run it.

${section("en")}

## 🇹🇷 Türkçe

Aşağıdan **${installer}** dosyasını indirip çalıştırın.

${section("tr")}${compare}`);
