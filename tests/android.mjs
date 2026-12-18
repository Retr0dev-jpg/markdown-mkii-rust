// Uses the app on an Android emulator or phone connected with adb. THE DATA OF THE APP ON THAT DEVICE IS DELETED.
// It needs a debug package already installed and the keyboard of Google.
import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { after, afterEach, before, test } from 'node:test';
import { setTimeout as wait } from 'node:timers/promises';
import { promisify } from 'node:util';

import { chromium } from 'playwright';

const APP = 'io.github.retr0devjpg.mkii';
const SECRET = 'una frase lunga e facile 7';
const BACK = 'input keyevent 4';

const errors = [];
let browser;
let page;

const ADB = process.env.ANDROID_HOME ? join(process.env.ANDROID_HOME, 'platform-tools', 'adb') : 'adb';
const PORT = 9334;
const adb = (args, options) => promisify(execFile)(ADB, args, { maxBuffer: 1 << 26, timeout: 60_000, ...options });
const shell = async (command) => {
  // Commands that find nothing end with an error.
  const { stdout } = await adb(['shell', command]).catch((e) => (typeof e.stdout === 'string' && !e.killed ? e : Promise.reject(e)));
  return stdout.trim();
};

async function until(what, check, time = 12_000) {
  for (const end = Date.now() + time; Date.now() < end; await wait(200)) {
    const found = await check();
    if (found) return found;
  }
  throw new Error(`${what} did not happen`);
}

async function start() {
  await shell(`am start -W -n ${APP}/.MainActivity`);
  await browser?.close();
  browser = undefined;
  const pid = await shell(`pidof ${APP}`);
  await adb(['forward', `tcp:${PORT}`, `localabstract:webview_devtools_remote_${pid}`]);
  page = await until(
    'The page of the app',
    async () => {
      browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`, { timeout: 5_000 }).catch(() => undefined);
      const found = browser?.contexts()[0]?.pages()[0];
      if (!found) await browser?.close();
      return found;
    },
    30_000,
  );
  page.setDefaultTimeout(8_000);
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await page.waitForSelector('.card');
}

/** A real touch. The page covers the whole screen, so its pixels are those of the screen. */
async function tap(target) {
  const found = target.first();
  await found.waitFor();
  await found.scrollIntoViewIfNeeded();
  const box = await found.boundingBox();
  const ratio = await page.evaluate(() => devicePixelRatio);
  await shell(`input tap ${Math.round((box.x + box.width / 2) * ratio)} ${Math.round((box.y + box.height / 2) * ratio)}`);
  await wait(250);
}

/** Finds something of the system by its words, such as a file in the list. */
async function seen(words) {
  const tree = await shell('uiautomator dump /sdcard/window.xml >/dev/null 2>&1; cat /sdcard/window.xml');
  const node = tree.match(/<node [^>]*>/g)?.find((n) => [/ text="([^"]*)"/, / content-desc="([^"]*)"/].some((part) => words.test(part.exec(n)[1])));
  return node && /bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"/.exec(node);
}

async function touch(words) {
  const [, x1, y1, x2, y2] = (await until(`"${words.source}" on the screen`, () => seen(words), 20_000)).map(Number);
  await shell(`input tap ${(x1 + x2) >> 1} ${(y1 + y2) >> 1}`);
}

/** Chooses a file of the folder of the downloads in the dialog of the system. */
async function pick(name) {
  await until('The list of the files', async () => (await shell('dumpsys activity activities | grep -i resumed')).includes('documentsui'));
  const words = new RegExp(`^${name.replaceAll('.', '\\.')}$`);
  if (!(await seen(words))) {
    await touch(/^(Show roots|Mostra directory principali)$/);
    await touch(/^Downloads?$/);
  }
  await touch(words);
}

const button = (name) => page.getByRole('button', { name, exact: true });
const menu = (name) => page.getByRole('menuitem', { name });
const type = (words) => shell(`input text '${words.replaceAll(' ', '%s')}'`);
const text = () => page.evaluate(() => [...document.querySelectorAll('.cm-line')].map((l) => l.textContent).join('\n'));
const saved = () => page.waitForFunction(() => document.querySelector('.nh .kb')?.textContent.trim() === 'Salvato');
const toast = (words) => page.locator('.toast', { hasText: words }).waitFor();
const card = (title) => page.locator('.card', { hasText: title });
const list = () => until('The list', async () => (await page.locator('.fab').count()) || (await shell(BACK), await wait(500), false));
const keyboard = async () => (await shell('dumpsys input_method')).includes('mInputShown=true');

before(async () => {
  await shell(`pm clear ${APP}`);
  await shell(`cmd locale set-app-locales ${APP} --locales it-IT`);
  await start();
});

afterEach(async (context) => {
  const shots = process.env.MKII_SHOTS;
  if (shots && !context.passed) await writeFile(join(shots, `android ${context.name.slice(0, 30)}.png`), (await adb(['exec-out', 'screencap', '-p'], { encoding: 'buffer' })).stdout);
});

after(async () => {
  await browser?.close();
  await adb(['forward', '--remove', `tcp:${PORT}`]).catch(() => {});
});

test('the page stays clear of the system bars', async () => {
  const bars = await page.evaluate(() => ['top', 'bottom'].map((s) => parseFloat(document.documentElement.style.getPropertyValue(`--bar-${s}`))));
  assert.ok(bars.every((b) => b > 0), bars.join());
  const box = await page.locator('.bar').boundingBox();
  assert.ok(box.y + box.height <= (await page.evaluate(() => innerHeight)) - bars[1] + 1);
});

test('a new note is written above the keyboard', async () => {
  const before = await page.evaluate(() => innerHeight);
  await tap(page.locator('.fab'));
  await until('The keyboard', keyboard);
  await until('The smaller page', () => page.evaluate((h) => innerHeight < h - 150, before));
  const bar = await page.locator('.fb').boundingBox();
  assert.ok(bar.y + bar.height <= (await page.evaluate(() => innerHeight)) + 1);
  await type('Dal telefono');
  await shell('input keyevent 66');
  await type('parola');
  await saved();
  assert.equal(await text(), '# Dal telefono\nparola');
  await tap(button('Elenco di attività'));
  assert.equal(await text(), '# Dal telefono\n- [ ] parola');
  assert.ok(await keyboard(), 'the keyboard stays');
});

test('the back button closes one thing at a time', async () => {
  await tap(button('Altre azioni'));
  await page.locator('.pop').waitFor();
  await until('The end of the menu', async () => {
    await shell(BACK);
    await wait(400);
    return !(await page.locator('.pop').count());
  });
  assert.equal(await page.locator('.cm-content').count(), 1);
  await list();
  await card('Dal telefono').waitFor();
});

test('nothing is lost when the system ends the app', async () => {
  await tap(card('Dal telefono'));
  await tap(button('Scrivi'));
  await tap(page.locator('.cm-line').last());
  await shell('input keyevent 123');
  await type(' ultima');
  await shell('input keyevent 3');
  await wait(700);
  await shell(`am force-stop ${APP}`);
  await start();
  await tap(card('Dal telefono'));
  await tap(button('Scrivi'));
  await until('The text', async () => (await text()).endsWith('ultima'));
  await list();
});

test('the line being written stays in sight when the keyboard opens', async () => {
  await tap(card('Benvenuto'));
  await tap(button('Scrivi'));
  const line = page.locator('.cm-line').filter({ hasText: /\S/ });
  const height = await page.evaluate(() => innerHeight);
  const low = await line.evaluateAll((all, limit) => all.findLastIndex((l) => l.getBoundingClientRect().bottom < limit), height - 90);
  assert.ok((await line.nth(low).boundingBox()).y > height - 330, 'the line is where the keyboard will be');
  await tap(line.nth(low));
  await until('The keyboard', keyboard);
  await until('The line in sight', () => page.evaluate(() => {
    const at = document.querySelector('.cm-activeLine').getBoundingClientRect();
    const pane = document.querySelector('.cm-scroller').getBoundingClientRect();
    return innerHeight < 750 && at.top >= pane.top - 1 && at.bottom <= pane.bottom + 1;
  }));
  await list();
});

async function longTouch(target) {
  const box = await target.boundingBox();
  const ratio = await page.evaluate(() => devicePixelRatio);
  const at = `${Math.round((box.x + 80) * ratio)} ${Math.round((box.y + 20) * ratio)}`;
  await shell(`input swipe ${at} ${at} 900`);
  await page.locator('.bulk').waitFor();
}

test('a long touch selects notes', async () => {
  await longTouch(card('Dal telefono'));
  assert.equal(await page.locator('.card.on').count(), 1);
  await shell(BACK);
  await page.locator('.fab').waitFor();
});

test('the selected notes are changed from a sheet that stays on the screen', async () => {
  await longTouch(card('Dal telefono'));
  await tap(button('Azioni sulle note selezionate'));
  const sheet = await page.locator('.pop').boundingBox();
  const screen = await page.evaluate(() => innerHeight);
  assert.ok(sheet.y >= 0 && sheet.height > 200 && sheet.y + sheet.height <= screen + 1, `the sheet goes from ${sheet.y} for ${sheet.height} on a screen of ${screen}`);
  await tap(menu('Aggiungi ai preferiti'));
  await card('Dal telefono').locator('.st2').waitFor();
  await shell(BACK);
  await page.locator('.fab').waitFor();
});

test('the icon in the launcher changes when the app leaves the screen', async () => {
  const launcher = () => shell(`cmd package resolve-activity --brief -c android.intent.category.LAUNCHER ${APP}`);
  const choose = async (name, alias) => {
    await tap(button('Impostazioni'));
    await tap(page.locator('.sn .si', { hasText: 'Aspetto' }));
    await tap(page.locator('.aics').getByRole('button', { name, exact: true }));
    await list();
    // Changing it at once would close the app under the eyes of the user.
    assert.doesNotMatch(await launcher(), alias);
    await shell('input keyevent 3');
    await until(`The icon ${name}`, async () => alias.test(await launcher()));
    await start();
  };
  assert.match(await launcher(), /\.IconA01$/);
  await choose('Notte', /\.IconA02$/);
  assert.equal(await page.evaluate(() => globalThis.androidScreen.icon()), 'a02');
  await choose('Grafite', /\.IconA01$/);
});

test('a file becomes a note', async () => {
  await shell("printf '# Dal file\\n\\nciao à\\n' > /sdcard/Download/prova-mkii.md");
  await tap(button('Modelli e importazione'));
  await tap(menu('Importa file'));
  await pick('prova-mkii.md');
  await card('Dal file').waitFor();
  assert.match(await card('Dal file').textContent(), /ciao à/);
});

test('a backup is written where the user wants and brings the notes back', async () => {
  await shell('rm -f /sdcard/Download/*.mkii');
  await tap(page.locator('.bar .nv').nth(3));
  await tap(page.locator('.sn .si', { hasText: 'Dati' }));
  await tap(page.getByRole('button', { name: 'Crea backup' }));
  await touch(/^(Salva|Save)$/i);
  await toast('Backup salvato');
  const name = await shell('ls /sdcard/Download/ | grep mkii$');
  assert.match(name, /\.mkii$/);
  assert.match(await shell(`head -c 15 "/sdcard/Download/${name}"`), /^SQLite format 3/);

  await list();
  await tap(card('Dal file'));
  await tap(button('Altre azioni'));
  await tap(menu('Sposta nel cestino'));
  await until('The note in the trash', async () => !(await card('Dal file').count()));
  await list();
  await tap(page.locator('.bar .nv').nth(3));
  if (!(await page.getByRole('button', { name: 'Scegli file' }).count())) await tap(page.locator('.sn .si', { hasText: 'Dati' }));
  await tap(page.getByRole('button', { name: 'Scegli file' }));
  await tap(page.locator('.dlg .yes'));
  await pick(name);
  await card('Dal file').waitFor();
});

test('the text is shared with another app', async () => {
  await tap(card('Dal file'));
  await tap(button('Altre azioni'));
  await tap(menu('Condividi'));
  await until('The list of the apps', async () => /ChooserActivity|intentresolver/i.test(await shell('dumpsys activity activities | grep -i resumed')));
  await until('The app again', async () => (await shell('dumpsys activity activities | grep topResumed')).includes(APP) || (await shell(BACK), await wait(800), false));
  await list();
});

test('protected notes lock, and their text stays out of the screenshots', async () => {
  await tap(card('Dal telefono'));
  await tap(button('Altre azioni'));
  await tap(menu('Proteggi nota'));
  await tap(page.locator('.dlg input').first());
  await type(SECRET);
  await tap(page.locator('.dlg input').nth(1));
  await type(SECRET);
  await tap(page.locator('.dlg .yes'));
  await page.locator('.rc code').waitFor({ timeout: 40_000 });
  await tap(page.locator('.dlg .yes'));
  await toast('Nota protetta');
  await until('The protected screen', async () => /SECURE/.test(await shell(`dumpsys window windows | grep -A12 ${APP}/ | grep "fl="`)));

  await shell(`am force-stop ${APP}`);
  await start();
  await tap(card('Dal telefono'));
  await tap(page.locator('.lock input'));
  await type(SECRET);
  await shell('input keyevent 66');
  await page.locator('.lock').waitFor({ state: 'detached', timeout: 40_000 });
  await until('The text', () => page.evaluate(() => document.querySelector('.cm-content, .doc').textContent.includes('parola')));
  await list();
});

test('the page has no errors', () => assert.deepEqual(errors, []));
