import { test, expect } from "@playwright/test";
import { spawn, ChildProcess } from "node:child_process";
import { mkdtempSync, readFileSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import WebSocket from "ws";

// Repo root is three levels up from tests/e2e.
const REPO_ROOT = join(__dirname, "..", "..");

/**
 * Spawn the real os-monitor WebSocket+blocking server (examples/qa_block_server)
 * and wait until it reports its chosen port.
 */
function startBlockServer(blockDomains: string, redirectUrl: string): Promise<{
  proc: ChildProcess;
  port: number;
}> {
  const portFile = join(mkdtempSync(join(tmpdir(), "osmon-qa-")), "port");

  const proc = spawn(
    "cargo",
    ["run", "--quiet", "--example", "qa_block_server"],
    {
      cwd: REPO_ROOT,
      env: {
        ...process.env,
        QA_BLOCK_DOMAINS: blockDomains,
        QA_REDIRECT_URL: redirectUrl,
        QA_PORT_FILE: portFile,
      },
      stdio: ["ignore", "pipe", "pipe"],
    }
  );

  proc.stdout?.on("data", (d) => process.stdout.write(`[server] ${d}`));
  proc.stderr?.on("data", (d) => process.stderr.write(`[server] ${d}`));

  return new Promise((resolve, reject) => {
    const deadline = Date.now() + 90_000; // cargo may compile first
    const poll = setInterval(() => {
      if (existsSync(portFile)) {
        const port = parseInt(readFileSync(portFile, "utf8").trim(), 10);
        if (!Number.isNaN(port)) {
          clearInterval(poll);
          resolve({ proc, port });
        }
      } else if (Date.now() > deadline) {
        clearInterval(poll);
        proc.kill("SIGKILL");
        reject(new Error("block server did not report a port in time"));
      }
    }, 300);
  });
}

/**
 * Simulated browser extension.
 *
 * Mirrors ebb-browser-extension/background.ts behavior without loading an
 * MV3 service worker (unsupported headlessly): it connects to the server,
 * reports the page's URL as `url_change`, and when the server replies with
 * `redirect_tab`, it drives the real Chromium page to the redirect URL.
 */
class ExtensionSim {
  private ws: WebSocket;
  public redirects: { tabId: number; redirectTo: string }[] = [];

  constructor(port: number, private onRedirect: (url: string) => Promise<void>) {
    this.ws = new WebSocket(`ws://127.0.0.1:${port}`);
  }

  ready(): Promise<void> {
    return new Promise((resolve, reject) => {
      this.ws.on("open", () => {
        this.ws.send(JSON.stringify({ type: "connection_init" }));
        resolve();
      });
      this.ws.on("error", reject);
      this.ws.on("message", async (raw) => {
        const msg = JSON.parse(raw.toString());
        if (msg.type === "redirect_tab") {
          this.redirects.push({ tabId: msg.tabId, redirectTo: msg.redirectTo });
          await this.onRedirect(msg.redirectTo);
        }
      });
    });
  }

  reportUrl(url: string, tabId = 1) {
    this.ws.send(
      JSON.stringify({
        type: "url_change",
        url,
        title: "page",
        tabId,
        timestamp: Date.now(),
      })
    );
  }

  close() {
    this.ws.close();
  }
}

const REDIRECT_URL = "https://safe.test/blocked";

// Serve every http(s) request locally so the suite is hermetic (no network).
async function stubNetwork(page: import("@playwright/test").Page) {
  await page.route("**/*", async (route) => {
    const url = route.request().url();
    await route.fulfill({
      status: 200,
      contentType: "text/html",
      body: `<!doctype html><title>stub</title><body data-url="${url}">stub</body>`,
    });
  });
}

test.describe("website blocking (headless browser)", () => {
  let server: { proc: ChildProcess; port: number };

  test.beforeAll(async () => {
    server = await startBlockServer("blocked.test", REDIRECT_URL);
  });

  test.afterAll(() => {
    server?.proc.kill("SIGKILL");
  });

  test("blocked domain navigation is redirected in a real browser", async ({
    page,
  }) => {
    await stubNetwork(page);

    const ext = new ExtensionSim(server.port, async (url) => {
      await page.goto(url);
    });
    await ext.ready();

    await page.goto("https://start.test/");
    ext.reportUrl("https://blocked.test/feed", 1);

    await expect
      .poll(() => ext.redirects.length, { timeout: 10_000 })
      .toBeGreaterThan(0);

    expect(ext.redirects[0].redirectTo).toBe(REDIRECT_URL);
    await expect.poll(() => page.url(), { timeout: 10_000 }).toContain("safe.test");

    ext.close();
  });

  test("allowed domain navigation is NOT redirected", async ({ page }) => {
    await stubNetwork(page);

    const ext = new ExtensionSim(server.port, async (url) => {
      await page.goto(url);
    });
    await ext.ready();

    await page.goto("https://start.test/");
    ext.reportUrl("https://allowed.test/page", 2);

    // Must not redirect: give the server a window to (wrongly) react.
    await page.waitForTimeout(1500);
    expect(ext.redirects.length).toBe(0);

    ext.close();
  });
});
