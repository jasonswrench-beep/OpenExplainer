// The release check's own rules (tools/check-release.mjs): every place that holds the version must say the same thing as the release, the tag must
// name that release, and the release notes must be there. The first test reads this repository itself, so a release cannot be tagged with a file
// left at the old version.
import { test } from "node:test";
import assert from "node:assert/strict";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { RELEASE } from "../tools/build-installer.mjs";
import { plainVersion, releaseProblems, versionPlaces } from "../tools/check-release.mjs";

const repo = join(dirname(fileURLToPath(import.meta.url)), "..");
const FILES = [
  "package.json",
  "package-lock.json",
  "src-tauri/tauri.conf.json",
  "src-tauri/Cargo.toml",
  "src-tauri/Cargo.lock",
  "capture-helper/Cargo.toml",
  "capture-helper/Cargo.lock",
  "src/mcp/main.ts",
];

/** A copy of the files the check reads, with the release notes for `release`, in a folder of its own. */
function copyOfRepo(release: string): string {
  const dir = mkdtempSync(join(tmpdir(), "oe-release-test-"));
  for (const file of FILES) {
    mkdirSync(dirname(join(dir, file)), { recursive: true });
    copyFileSync(join(repo, file), join(dir, file));
  }
  mkdirSync(join(dir, "docs"), { recursive: true });
  writeFileSync(join(dir, "docs", `release-notes-${release}.md`), "notes\n");
  return dir;
}

test("this repository is the same release everywhere, with its notes and a tag that names it", () => {
  assert.deepEqual(releaseProblems(repo, RELEASE), []);
  assert.deepEqual(releaseProblems(repo, RELEASE, `v${RELEASE}`), []);
  const places = versionPlaces(repo);
  assert.equal(places.length, 9, "nine places hold the version");
  assert.ok(places.every((p) => p.version === plainVersion(RELEASE)), places.map((p) => `${p.where}: ${p.version}`).join("; "));
});

test("a place left at an older version is named, whichever file it is in", () => {
  const plain = plainVersion(RELEASE)!;
  const dir = copyOfRepo(RELEASE);
  try {
    // Each file's own line is changed (a lock file holds other crates' versions too, which must not be touched).
    const own = plain.replace(/\./g, "\\.");
    for (const [file, line, where] of [
      ["package.json", new RegExp(`("version": ")${own}(")`), "package.json"],
      ["src-tauri/tauri.conf.json", new RegExp(`("version": ")${own}(")`), "tauri.conf.json"],
      ["src-tauri/Cargo.toml", new RegExp(`^(version = ")${own}(")`, "m"), "src-tauri/Cargo.toml"],
      ["src-tauri/Cargo.lock", new RegExp(`(name = "openexplainer"\\r?\\nversion = ")${own}(")`), "src-tauri/Cargo.lock"],
      ["capture-helper/Cargo.toml", new RegExp(`^(version = ")${own}(")`, "m"), "capture-helper/Cargo.toml"],
      ["capture-helper/Cargo.lock", new RegExp(`(name = "openexplainer-capture"\\r?\\nversion = ")${own}(")`), "capture-helper/Cargo.lock"],
      ["src/mcp/main.ts", new RegExp(`(const VERSION = ")${own}(")`), "main.ts"],
    ] as const) {
      const path = join(dir, file);
      const before = readFileSync(path, "utf8");
      assert.ok(line.test(before), `${file} holds ${plain} where expected`);
      writeFileSync(path, before.replace(line, (_all, start: string, end: string) => `${start}0.0.1${end}`));
      const found = releaseProblems(dir, RELEASE).filter((p) => p.includes(where) && p.includes("0.0.1"));
      assert.equal(found.length, 1, `${file} left at 0.0.1 is reported once: ${releaseProblems(dir, RELEASE).join(" | ")}`);
      writeFileSync(path, before);
    }
    assert.deepEqual(releaseProblems(dir, RELEASE), [], "put back, everything agrees again");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a wrong tag, missing notes and a release that is not written as a release are each said", () => {
  const dir = copyOfRepo(RELEASE);
  try {
    assert.match(releaseProblems(dir, RELEASE, "v0.9.9").join("|"), /tag v0\.9\.9 is not the release/);
    assert.match(releaseProblems(dir, RELEASE, "1.0.0").join("|"), /should be v/, "a tag without the v is wrong");
    rmSync(join(dir, "docs", `release-notes-${RELEASE}.md`));
    assert.match(releaseProblems(dir, RELEASE).join("|"), /release notes docs\/release-notes-.* are not there/);
    assert.match(releaseProblems(dir, "one point oh")[0], /not written as 1\.2\.3/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a pre-release is the plain version with -alpha.N, -beta.N or -rc.N, and nothing else", () => {
  assert.equal(plainVersion("1.0.0"), "1.0.0");
  assert.equal(plainVersion("0.2.0-alpha.5"), "0.2.0");
  assert.equal(plainVersion("1.2.3-rc.1"), "1.2.3");
  for (const bad of ["1.0", "v1.0.0", "1.0.0-alpha", "1.0.0-final", "1.0.0-alpha.1.2", ""]) assert.equal(plainVersion(bad), null, bad);
});
