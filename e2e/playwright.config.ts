import { defineConfig, devices } from "@playwright/test";
import os from "node:os";
import path from "node:path";

const root = path.join(__dirname, "..");
const loanPort = process.env.LOAN_ID_RESOLVER_PORT || "18501";
const canvasPort = process.env.STORY_CANVAS_PORT || "18765";
const loanUrl =
  process.env.LOAN_ID_RESOLVER_URL || `http://127.0.0.1:${loanPort}`;
const canvasUrl = process.env.STORY_CANVAS_URL || `http://127.0.0.1:${canvasPort}`;
const startLoan = !process.env.LOAN_ID_RESOLVER_URL;
const startCanvas = !process.env.STORY_CANVAS_URL;
const canvasData = path.join(
  os.tmpdir(),
  `story-canvas-e2e-${process.pid}-${Date.now()}`,
);

export default defineConfig({
  testDir: "./tests",
  fullyParallel: false,
  workers: 1,
  forbidOnly: !!process.env.CI,
  retries: 0,
  timeout: 30_000,
  expect: { timeout: 10_000 },
  reporter: [["list"], ["html", { open: "never" }]],
  use: {
    trace: "on-first-retry",
    screenshot: "only-on-failure",
    video: "off",
  },
  projects: [
    {
      name: "loan-id-resolver",
      testMatch: /loan-id-resolver/,
      use: { ...devices["Desktop Chrome"], baseURL: loanUrl },
    },
    {
      name: "story-canvas",
      testMatch: /story-canvas/,
      use: { ...devices["Desktop Chrome"], baseURL: canvasUrl },
    },
  ],
  webServer: [
    ...(startLoan
      ? [
          {
            command: `python3 -m uvicorn app:app --host 127.0.0.1 --port ${loanPort}`,
            cwd: path.join(root, "apps/loan-id-resolver"),
            url: `${loanUrl}/api/health`,
            reuseExistingServer: !process.env.CI,
            timeout: 60_000,
          },
        ]
      : []),
    ...(startCanvas
      ? [
          {
            command: `python3 serve.py --port ${canvasPort} --no-browser --data-dir "${canvasData}"`,
            cwd: path.join(root, "apps/story-canvas"),
            url: canvasUrl,
            reuseExistingServer: !process.env.CI,
            timeout: 60_000,
          },
        ]
      : []),
  ],
});
