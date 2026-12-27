// Fails when two tracked files would be the same import on Windows or macOS.
//
// Their file systems ignore case, so `import "./checklist.svelte"` there finds
// `Checklist.svelte` as readily as `checklist.svelte.ts`, and the build pulls
// in the wrong one. Linux tells them apart, so a Linux runner never sees the
// problem until a Windows installer fails to build.
//
// Two files collide when they sit in the same folder and their names match,
// ignoring case, once a script extension that imports leave off is dropped.
import { execFileSync } from "node:child_process";

const files = execFileSync("git", ["ls-files", "-z"], { encoding: "utf8" })
  .split("\0")
  .filter(Boolean);

const byKey = new Map();
for (const path of files) {
  const key = path.replace(/\.(ts|js|mjs)$/, "").toLowerCase();
  const seen = byKey.get(key) ?? [];
  seen.push(path);
  byKey.set(key, seen);
}

const clashes = [...byKey.values()].filter((paths) => paths.length > 1);
for (const paths of clashes) {
  console.error(`These are one import where case is ignored: ${paths.join(", ")}`);
}
if (clashes.length > 0) {
  console.error("Rename one of each so the names differ by more than case.");
  process.exit(1);
}
console.log(`${files.length} files, no names that differ only by case.`);
