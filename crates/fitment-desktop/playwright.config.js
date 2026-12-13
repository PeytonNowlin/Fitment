import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "tests",
  workers: 1,
  retries: 0,
  timeout: 15_000,
  reporter: "line",
  use: {
    viewport: { width: 1100, height: 720 },
    reducedMotion: "reduce",
    ...(process.env.FITMENT_BROWSER === "webkit"
      ? { browserName: "webkit" }
      : { browserName: "chromium", channel: process.env.FITMENT_BROWSER || "chrome" }),
  },
});
