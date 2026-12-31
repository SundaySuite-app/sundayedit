import { defineConfig, devices } from "@playwright/test";

// End-to-end specs run the built UI in a browser, with tests/e2e/fixtures/backend.ts playing the
// engine. E2E_CHROMIUM points at a browser already on the machine, to save a download.
export default defineConfig({
  testDir: "./tests/e2e",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 2 : 0,
  reporter: process.env.CI ? "github" : "list",
  use: {
    baseURL: "http://localhost:4173",
    trace: "on-first-retry",
    launchOptions: { executablePath: process.env.E2E_CHROMIUM },
  },
  projects: [{ name: "chromium", use: { ...devices["Desktop Chrome"] } }],
  webServer: {
    command: "npm run preview",
    url: "http://localhost:4173",
    reuseExistingServer: !process.env.CI,
    timeout: 120_000,
  },
});
