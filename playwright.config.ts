import { defineConfig, devices } from "@playwright/test";

// The frontend runs in headless Chromium against the in-memory backend of
// src/dev-mock.ts. No app window opens and no real repository is read.
const PORT = 1431;

export default defineConfig({
  testDir: "e2e",
  outputDir: "tmp/e2e-results",
  fullyParallel: true,
  forbidOnly: true,
  reporter: "list",
  use: {
    ...devices["Desktop Chrome"],
    baseURL: `http://127.0.0.1:${PORT}`,
    headless: true,
    viewport: { width: 540, height: 760 },
  },
  webServer: {
    command: `npx vite --host 127.0.0.1 --port ${PORT} --strictPort`,
    url: `http://127.0.0.1:${PORT}`,
    reuseExistingServer: false,
  },
});
