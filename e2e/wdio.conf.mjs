// WebdriverIO, driving the debug build of the app through tauri-driver.
// Each spec file gets its own app launch on its own fresh invented ledger.
//
//   npm --prefix e2e test    (Linux: under xvfb-run; Windows: needs msedgedriver)
//
// E2E_SKIP_BUILD=1 reuses the app and hl already in target/debug.
import { spawn, spawnSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { app, freshLedger, root } from "./support/ledger.mjs";

let driver;
let closing = false;

function build(cmd, args) {
  const done = spawnSync(cmd, args, { cwd: root, stdio: "inherit", shell: true });
  if (done.status !== 0) throw new Error(`${cmd} ${args.join(" ")} failed`);
}

function stopDriver() {
  closing = true;
  driver?.kill();
}

export const config = {
  runner: "local",
  host: "127.0.0.1",
  port: 4444,
  specs: ["./specs/**/*.e2e.mjs"],
  maxInstances: 1,
  capabilities: [{ maxInstances: 1, "tauri:options": { application: app } }],
  reporters: ["spec"],
  framework: "mocha",
  mochaOpts: { ui: "bdd", timeout: 120000 },
  waitforTimeout: 15000,
  logLevel: "warn",

  // The app, with its screens built in, and hl to set up each ledger.
  onPrepare() {
    if (process.env.E2E_SKIP_BUILD) return;
    build("cargo", ["build", "-p", "hl"]);
    build("npm", ["run", "tauri", "build", "--", "--debug", "--no-bundle"]);
  },

  beforeSession(_config, _capabilities, specs) {
    const starting = specs.some((s) => s.includes("checklist"));
    process.env.HOME_LEDGER_DIR = freshLedger(starting ? "just-started.json" : undefined);
    closing = false;
    const exe = process.platform === "win32" ? "tauri-driver.exe" : "tauri-driver";
    driver = spawn(process.env.TAURI_DRIVER ?? join(homedir(), ".cargo", "bin", exe), [], {
      stdio: [null, process.stdout, process.stderr],
      env: process.env,
    });
    driver.on("error", (e) => {
      console.error("tauri-driver:", e);
      process.exit(1);
    });
    driver.on("exit", (code) => {
      if (!closing) {
        console.error("tauri-driver exited:", code);
        process.exit(1);
      }
    });
  },

  async before() {
    // The first screen appears once the ledger has loaded.
    const nav = await $('nav[aria-label="Pages"]');
    await nav.waitForDisplayed({ timeout: 60000 });
  },

  // A picture of the window when a test fails, to see what it saw. The
  // ledger is the invented one, so the picture holds nothing real.
  async afterTest(test, _context, { passed }) {
    if (passed) return;
    mkdirSync(join(root, "e2e", "screenshots"), { recursive: true });
    const name = `${test.parent} - ${test.title}`.replace(/[^\w -]+/g, "").slice(0, 120);
    await browser.saveScreenshot(join(root, "e2e", "screenshots", `${name}.png`)).catch(() => {});
  },

  afterSession() {
    stopDriver();
  },
};

for (const signal of ["exit", "SIGINT", "SIGTERM"]) process.on(signal, stopDriver);
