// Starts the Windows app with its own data folder and drives it through the debugging port of WebView2.
import { execFile, execFileSync, spawn } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { setTimeout as wait } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';

import { chromium } from 'playwright';

const PORT = 9333;
const root = fileURLToPath(new URL('..', import.meta.url));
const program = process.env.MKII_APP ?? ['release', 'debug'].map((kind) => join(root, 'target', kind, 'markdown-mkii.exe')).find(existsSync);

/** A debug build listens to `MKII_UPDATE_URL`, so the tests can stand in for GitHub. */
export const debug = /[\\/]debug[\\/]/.test(program ?? '');

export const newFolder = () => mkdtempSync(join(tmpdir(), 'mkii-test-'));
/** The web view lets go of its files a moment after the app is gone. */
export async function removeFolder(dir) {
  for (let tries = 0; ; tries++) {
    try {
      return rmSync(dir, { recursive: true, force: true });
    } catch (error) {
      if (tries === 40) throw error;
      await wait(250);
    }
  }
}

async function until(what, test, time = 30_000) {
  for (const end = Date.now() + time; Date.now() < end; await wait(100)) {
    const found = await test().catch(() => undefined);
    if (found) return found;
  }
  throw new Error(`${what} did not happen`);
}

export async function launch(dir, errors = []) {
  if (!program) throw new Error('Build the app first: npm run tauri build -- --debug --no-bundle');
  const child = spawn(program, [], {
    stdio: 'ignore',
    env: {
      ...process.env,
      MKII_DATA_DIR: join(dir, 'data'),
      WEBVIEW2_USER_DATA_FOLDER: join(dir, 'webview'),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}`,
    },
  });
  const closed = new Promise((done) => child.once('exit', done));
  const browser = await until('The start of the app', () => chromium.connectOverCDP(`http://127.0.0.1:${PORT}`));
  const page = await until('The page', async () => browser.contexts()[0]?.pages().find((p) => p.url().includes('tauri.localhost')));
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  page.setDefaultTimeout(6_000);
  await page.waitForSelector('.mkii');
  return {
    page,
    errors,
    /** Answers the file dialog that `open` makes appear. Without paths it cancels. */
    async choose(open, ...files) {
      const list = files.length > 1 ? files.map((f) => `"${f}"`).join(' ') : (files[0] ?? '');
      const script = join(root, 'tests', 'dialog.ps1');
      const answer = promisify(execFile)('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', script, '-ProcessId', String(child.pid), ...(list ? ['-Files', list] : [])]);
      await open();
      await answer;
    },
    /** Closes the window as the user does, and waits for the program to end. */
    async close() {
      await page.locator('header').getByRole('button', { name: /^(Chiudi|Close)$/ }).click();
      await Promise.race([closed, wait(8_000).then(() => Promise.reject(new Error('The app did not close')))]);
      await browser.close().catch(() => {});
    },
    async kill() {
      if (child.exitCode === null) execFileSync('taskkill', ['/PID', String(child.pid), '/T', '/F'], { stdio: 'ignore' });
      await closed;
      await browser.close().catch(() => {});
    },
  };
}
