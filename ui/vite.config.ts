import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// Tauri serves this on a fixed port in dev and loads ../dist in release.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  // The repository root is allowed for SUPPORTERS.md, which the About
  // section reads.
  server: { port: 5173, strictPort: true, fs: { allow: [".."] } },
  build: { target: "es2022", sourcemap: false },
});
