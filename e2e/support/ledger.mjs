// A fresh, throwaway ledger for each spec file, made from the invented one in
// fixtures/ledger.json through `hl` itself, so it is set up and validated the
// way a person's would be. Nothing here ever touches a real ledger: the app
// and hl both read HOME_LEDGER_DIR, which points at a new temporary folder.
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = fileURLToPath(new URL(".", import.meta.url));
export const root = resolve(here, "..", "..");
const exe = process.platform === "win32" ? ".exe" : "";
export const hl = join(root, "target", "debug", `hl${exe}`);
export const app = join(root, "target", "debug", `home-ledger${exe}`);

export function freshLedger(fixture = "ledger.json") {
  const dir = mkdtempSync(join(tmpdir(), "home-ledger-e2e-"));
  const env = { ...process.env, HOME_LEDGER_DIR: dir, NO_COLOR: "1" };
  const run = (...args) => execFileSync(hl, args, { env, stdio: ["ignore", "pipe", "inherit"] });
  run("init", "--name", "E2E", "--local", join(dir, "store", "ledger.json"));
  run("import", join(here, "..", "fixtures", fixture), "--replace");
  // The window's own settings: opaque, and the invented household's names.
  const configPath = join(dir, "config", "config.json");
  const config = JSON.parse(readFileSync(configPath, "utf8"));
  Object.assign(config, { opacity: 1, familyMembers: ["Alex", "Jordan"], retirementTargetYear: 2052 });
  writeFileSync(configPath, JSON.stringify(config, null, 2));
  return dir;
}
