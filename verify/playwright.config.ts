// scripts/verify.sh runs this. Each flow leaves a trace, a recording and its captures as evidence.
import { createHash } from "node:crypto";
import { defineConfig } from "@playwright/test";

const evidence = `../${process.env.EVIDENCE_DIR ?? ".evidence"}`;
// Ports of this checkout's own, so that two checkouts can be verified at once.
const port = 20_000 + (Number.parseInt(createHash("sha256").update(process.cwd()).digest("hex").slice(0, 6), 16) % 10_000);
const baseURL = `http://127.0.0.1:${port}`;

export default defineConfig({
  testDir: ".",
  outputDir: `${evidence}/flows`,
  reporter: [["list"], ["html", { outputFolder: `${evidence}/report`, open: "never" }]],
  forbidOnly: true,
  // A flow that needs a second try is a flow nobody can trust. Wait for the thing instead.
  retries: 0,
  workers: 1,
  use: { baseURL, locale: "id-ID", timezoneId: "Asia/Jakarta", trace: "on", video: "on", screenshot: "on" },
  webServer: {
    command: "./serve.sh",
    env: {
      BELAJAR_ADDR: `127.0.0.1:${port}`,
      FAKE_UPSTREAM_ADDR: `127.0.0.1:${port + 10_000}`,
    },
    url: baseURL,
    // Time for serve.sh to stop the servers and drop its database.
    gracefulShutdown: { signal: "SIGTERM", timeout: 5_000 },
    // Never reuse a server that is already running: a recording of an old build is not evidence.
    reuseExistingServer: false,
    timeout: 600_000, // a first build of the server on a CI machine
  },
});
