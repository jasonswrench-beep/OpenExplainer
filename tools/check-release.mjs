// SPDX-License-Identifier: Apache-2.0
// Says whether a release is the same release everywhere: every file that holds the version, the release this build script names (RELEASE in
// tools/build-installer.mjs), the tag when one is given, and the release notes. It changes nothing.
//
//   node tools/check-release.mjs            checks the files against RELEASE
//   node tools/check-release.mjs v1.0.0     also checks that the tag names that release
//
// The files hold the plain version (1.0.0); RELEASE is the same, or with -alpha.N, -beta.N or -rc.N after it for a pre-release (docs/code-signing.md).
import { existsSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { RELEASE } from "./build-installer.mjs";

const here = join(dirname(fileURLToPath(import.meta.url)), "..");

/** Text with Windows line ends read as plain ones. */
function read(root, file) {
  return readFileSync(join(root, file), "utf8").replace(/\r\n/g, "\n");
}

/** The first `version = "..."` after the `[package]` line of a Cargo.toml. */
function cargoTomlVersion(text) {
  return /^\[package\]\n(?:[^\[]*?\n)?version = "([^"]+)"/m.exec(text)?.[1] ?? null;
}

/** The version of one package in a Cargo.lock. */
function cargoLockVersion(text, name) {
  return new RegExp(`\\[\\[package\\]\\]\\nname = "${name}"\\nversion = "([^"]+)"`).exec(text)?.[1] ?? null;
}

/** Every place that holds the version: where it is and what it says (null when it could not be found there). */
export function versionPlaces(root = here) {
  const lock = JSON.parse(read(root, "package-lock.json"));
  return [
    { where: "package.json", version: JSON.parse(read(root, "package.json")).version ?? null },
    { where: "package-lock.json", version: lock.version ?? null },
    { where: "package-lock.json (the program's own entry)", version: lock.packages?.[""]?.version ?? null },
    { where: "src-tauri/tauri.conf.json", version: JSON.parse(read(root, "src-tauri/tauri.conf.json")).version ?? null },
    { where: "src-tauri/Cargo.toml", version: cargoTomlVersion(read(root, "src-tauri/Cargo.toml")) },
    { where: "src-tauri/Cargo.lock", version: cargoLockVersion(read(root, "src-tauri/Cargo.lock"), "openexplainer") },
    { where: "capture-helper/Cargo.toml", version: cargoTomlVersion(read(root, "capture-helper/Cargo.toml")) },
    { where: "capture-helper/Cargo.lock", version: cargoLockVersion(read(root, "capture-helper/Cargo.lock"), "openexplainer-capture") },
    { where: "src/mcp/main.ts (what the assistant server says it is)", version: /^const VERSION = "([^"]+)";/m.exec(read(root, "src/mcp/main.ts"))?.[1] ?? null },
  ];
}

/** The plain version a release is: 1.0.0 for 1.0.0, and 0.2.0 for 0.2.0-alpha.5. Null when the release is not written as a release should be. */
export function plainVersion(release) {
  return /^(\d+\.\d+\.\d+)(-(alpha|beta|rc)\.\d+)?$/.exec(release)?.[1] ?? null;
}

/** What is wrong, in plain words; an empty list means every place agrees. `tag` is optional, such as "v1.0.0". */
export function releaseProblems(root = here, release = RELEASE, tag = null) {
  const problems = [];
  const plain = plainVersion(release);
  if (!plain) return [`the release "${release}" in tools/build-installer.mjs is not written as 1.2.3 or 1.2.3-alpha.4`];
  for (const place of versionPlaces(root)) {
    if (place.version === null) problems.push(`the version could not be found in ${place.where}`);
    else if (place.version !== plain) problems.push(`${place.where} says ${place.version}, but the release ${release} needs ${plain}`);
  }
  if (tag !== null && tag !== `v${release}`) problems.push(`the tag ${tag} is not the release ${release} (it should be v${release})`);
  const notes = `docs/release-notes-${release}.md`;
  if (!existsSync(join(root, notes))) problems.push(`the release notes ${notes} are not there`);
  return problems;
}

function main(argv) {
  const tag = argv[0] ?? null;
  const problems = releaseProblems(here, RELEASE, tag);
  for (const place of versionPlaces(here)) console.log(`  ${place.version ?? "(not found)"}  ${place.where}`);
  console.log(`  ${RELEASE}  the release in tools/build-installer.mjs${tag ? `, tag ${tag}` : ""}`);
  if (problems.length > 0) {
    console.error(`NOT THE SAME EVERYWHERE:\n${problems.map((p) => `  - ${p}`).join("\n")}`);
    process.exit(1);
  }
  console.log(`Release ${RELEASE}: the same everywhere, and its notes are there.`);
}

// Run only when started as a program, not when a test imports it.
if (process.argv[1] && fileURLToPath(import.meta.url).toLowerCase() === resolve(process.argv[1]).toLowerCase()) main(process.argv.slice(2));
