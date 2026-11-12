/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import { configDefaults } from "vitest/config";

export default defineConfig({
  clearScreen: false,
  server: { port: 1420, strictPort: true, host: "127.0.0.1" },
  test: {
    env: { TZ: "UTC" },
    // Playwright runs e2e; tmp holds worktrees with copies of the tests.
    exclude: [...configDefaults.exclude, "e2e/**", "tmp/**"],
  },
});
