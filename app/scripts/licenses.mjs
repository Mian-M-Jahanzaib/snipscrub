// Writes the licenses of the libraries in the app to ../target/licenses.txt, which is
// installed next to it. Whoever passes them on has to pass on these texts, too.
// `npm run licenses`

import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const app = join(dirname(fileURLToPath(import.meta.url)), "..");
const output = join(app, "../target/licenses.txt");

// Where the texts are that these leave out of their packages: with another one of the
// same makers or under the same license, or in the folder `licenses`.
const ELSEWHERE = {
  "alloc-stdlib": "alloc-no-stdlib",
  selectors: "cssparser",
  "webview2-com": "webview2-com.txt",
  "webview2-com-macros": "webview2-com.txt",
  // Microsoft's loader for WebView2 is part of it.
  "webview2-com-sys": ["webview2-com.txt", "webview2-loader.txt"],
};

/** The Rust libraries: not the ones that only build or test the app. */
function rust() {
  const args = ["metadata", "--format-version=1", "--locked", "--filter-platform=x86_64-pc-windows-msvc"];
  const { packages, resolve } = JSON.parse(execFileSync("cargo", args, { cwd: app, maxBuffer: 1 << 28 }));
  const uses = new Map(
    resolve.nodes.map(({ id, deps }) => [
      id,
      deps.filter((dep) => dep.dep_kinds.some(({ kind }) => kind === null)).map((dep) => dep.pkg),
    ]),
  );
  const found = new Set();
  const add = (id) => {
    if (found.has(id)) return;
    found.add(id);
    uses.get(id).forEach(add);
  };
  add(packages.find(({ name }) => name === "snipscrub-app").id);
  return packages
    .filter(({ id, source }) => found.has(id) && source)
    .map(({ name, version, license, manifest_path }) => {
      const source = `https://crates.io/crates/${name}/${version}`;
      return { name, version, license, source, folder: dirname(manifest_path) };
    });
}

/** The ones in the page. */
function javascript() {
  const { packages } = JSON.parse(readFileSync(join(app, "package-lock.json"), "utf8"));
  return Object.entries(packages)
    .filter(([path, { dev }]) => path && !dev)
    .map(([path, { version, license }]) => {
      const name = path.split("node_modules/").at(-1);
      const source = `https://www.npmjs.com/package/${name}/v/${version}`;
      return { name, version, license, source, folder: join(app, path) };
    });
}

/** The texts in a library's folder. */
function texts({ folder }) {
  return readdirSync(folder, { withFileTypes: true })
    .filter((file) => file.isFile() && /^(un)?licen[cs]e|^copy(ing|right)|^notice/i.test(file.name))
    .filter((file) => !file.name.endsWith(".spdx"))
    .map((file) => readFileSync(join(folder, file.name), "utf8"));
}

const libraries = [...rust(), ...javascript()].sort((a, b) => a.name.localeCompare(b.name, "en"));
// Many have the same text, except for the line breaks.
const all = new Map();
for (const library of libraries) {
  let its = texts(library);
  if (its.length === 0) {
    its = [ELSEWHERE[library.name] ?? []].flat().flatMap((place) =>
      place.endsWith(".txt")
        ? [readFileSync(join(app, "licenses", place), "utf8")]
        : texts(libraries.find(({ name }) => name === place)),
    );
  }
  if (its.length === 0) {
    throw new Error(`${library.name} has no license text. Put it in app/licenses, and in this script.`);
  }
  for (const text of its) {
    const words = text.replace(/\s+/g, " ").trim();
    if (!all.has(words)) all.set(words, { text: text.replaceAll("\r\n", "\n").trim(), names: new Set() });
    all.get(words).names.add(library.name);
  }
}

const list = libraries.map(({ name, version, license, source }) => `${name} ${version} (${license})\n  ${source}`);
const line = "=".repeat(80);
const parts = [...all.values()].map(({ text, names }) => `${line}\n${[...names].join(", ")}\n${line}\n\n${text}\n`);
mkdirSync(dirname(output), { recursive: true });
writeFileSync(
  output,
  `SnipScrub contains these libraries. Where each of them is from, its source code is, too.
Their licenses follow.

${list.join("\n")}
Rust's standard library (MIT OR Apache-2.0)
  https://github.com/rust-lang/rust

${parts.join("\n")}`,
);
console.log(`${libraries.length} libraries, ${all.size} texts: ${output}`);
