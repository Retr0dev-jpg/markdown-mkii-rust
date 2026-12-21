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
/** A picture of one dot. */
const PNG = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==';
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
  await page.waitForSelector('[data-note-id]');
}

/** A real touch. The page covers the whole screen, so its pixels are those of the screen. */
async function tap(target) {
  const found = target.first();
  await found.waitFor();
  await found.scrollIntoViewIfNeeded();
  // What is still moving, like a menu that rises, is touched where it stops.
  await (await found.elementHandle()).waitForElementState('stable');
  const box = await found.boundingBox();
  const ratio = await page.evaluate(() => devicePixelRatio);
  await shell(`input tap ${Math.round((box.x + box.width / 2) * ratio)} ${Math.round((box.y + box.height / 2) * ratio)}`);
  await wait(250);
}

/** What the system shows, as it describes it. */
const screen = () => shell('uiautomator dump /sdcard/window.xml >/dev/null 2>&1; cat /sdcard/window.xml');

/** Finds something of the system by its words, such as a file in the list. Words with quotes in them are not found. */
async function seen(words) {
  const node = (await screen()).match(/<node [^>]*>/g)?.find((n) => [/ text="([^"]*)"/, / content-desc="([^"]*)"/].some((part) => words.test(part.exec(n)?.[1] ?? '')));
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

/** Chooses a folder of the downloads in the dialog of the system, and lets the app read it. */
async function pickFolder(name) {
  await until('The list of the folders', async () => (await shell('dumpsys activity activities | grep -i resumed')).includes('documentsui'));
  const words = new RegExp(`^${name}$`);
  // The dialog opens where it was left: in the folder, beside it, or at the top of the storage.
  if (!(await seen(words))) await touch(/^Downloads?$/);
  await touch(words);
  await touch(/^(Use this folder|Usa questa cartella)$/i);
  await touch(/^(Allow|Consenti)$/i);
}

const button = (name) => page.getByRole('button', { name, exact: true });
const menu = (name) => page.getByRole('menuitem', { name }).or(page.getByRole('menuitemcheckbox', { name }));
const type = (words) => shell(`input text '${words.replaceAll(' ', '%s')}'`);
const text = () => page.evaluate(() => [...document.querySelectorAll('.cm-line')].map((l) => l.textContent).join('\n'));
const saved = () => page.waitForFunction(() => document.querySelector('[data-saving]')?.textContent.trim() === 'Salvato');
const toast = (words) => page.locator('[role="status"]:not([role="dialog"] *)', { hasText: words }).waitFor();
const card = (title) => page.locator('[data-note-id]', { hasText: title });
// A list that a note is covering is still there for a moment: it does not count.
const list = () => until('The list', async () => (await page.locator('button:not([inert] *)', { hasText: 'Nuova nota' }).count()) || (await shell(BACK), await wait(500), false));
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
  const box = await page.getByRole('navigation', { name: 'Navigazione' }).boundingBox();
  assert.ok(box.y + box.height <= (await page.evaluate(() => innerHeight)) - bars[1] + 1);
});

test('a new note is written above the keyboard', async () => {
  const before = await page.evaluate(() => innerHeight);
  await tap(page.getByRole('button', { name: 'Nuova nota', exact: true }));
  await until('The keyboard', keyboard);
  await until('The smaller page', () => page.evaluate((h) => innerHeight < h - 150, before));
  const bar = await page.locator('[role="toolbar"]').boundingBox();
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
  await page.locator('[role="menu"]').waitFor();
  await until('The end of the menu', async () => {
    await shell(BACK);
    await wait(400);
    return !(await page.locator('[role="menu"]').count());
  });
  assert.equal(await page.locator('.cm-content').count(), 1);
  await list();
  await card('Dal telefono').waitFor();
});

test('nothing is lost when the system ends the app', async () => {
  await tap(card('Dal telefono'));
  await tap(button('Scrivi'));
  await tap(page.locator('.cm-line').last());
  await until('The keyboard', keyboard);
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
  assert.equal(await page.locator('[data-note-id] [aria-pressed="true"]').count(), 1);
  await shell(BACK);
  await page.getByRole('button', { name: 'Nuova nota', exact: true }).waitFor();
});

test('the selected notes are changed from a sheet that stays on the screen', async () => {
  await longTouch(card('Dal telefono'));
  await tap(button('Azioni sulle note selezionate'));
  // It is measured where it stops, not while it rises.
  await (await page.locator('[role="menu"]').elementHandle()).waitForElementState('stable');
  const sheet = await page.locator('[role="menu"]').boundingBox();
  const screen = await page.evaluate(() => innerHeight);
  assert.ok(sheet.y >= 0 && sheet.height > 200 && sheet.y + sheet.height <= screen + 1, `the sheet goes from ${sheet.y} for ${sheet.height} on a screen of ${screen}`);
  await tap(menu('Aggiungi ai preferiti'));
  await card('Dal telefono').locator('[data-star]').waitFor();
  await shell(BACK);
  await page.getByRole('button', { name: 'Nuova nota', exact: true }).waitFor();
});

test('the icon in the launcher changes when the app leaves the screen', async () => {
  const launcher = () => shell(`cmd package resolve-activity --brief -c android.intent.category.LAUNCHER ${APP}`);
  const choose = async (name, alias) => {
    await tap(button('Impostazioni'));
    await tap(page.getByRole('region', { name: /Impostazioni|Settings/ }).getByRole('button', { name: 'Aspetto', exact: true }));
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
  // A file written again keeps its old date in the list of the system, and newer ones push it out of sight.
  await shell('rm -f /sdcard/Download/prova-mkii.md');
  await shell("printf '# Dal file\\n\\nciao à\\n' > /sdcard/Download/prova-mkii.md");
  await tap(button('Modelli e importazione'));
  await tap(menu('Importa file'));
  await pick('prova-mkii.md');
  await card('Dal file').waitFor();
  assert.match(await card('Dal file').textContent(), /ciao à/);
});

test('a folder becomes notes, with its folders as categories and with its pictures', async () => {
  const folder = '/sdcard/Download/mkii-cartella';
  await shell(`rm -rf ${folder}; mkdir -p ${folder}/Viaggi ${folder}/.nascosta`);
  // Long enough to need more than one sheet when it is printed.
  await shell(`{ printf '# Lista\\n\\nVedi [Roma](Viaggi/roma.md).\\n'; for i in $(seq 90); do printf '\\nRiga %s\\n' $i; done; } > ${folder}/lista.md`);
  await shell(`printf '# Roma\\n\\n![piazza](foto.png)\\n' > ${folder}/Viaggi/roma.md`);
  await shell(`echo ${PNG} | base64 -d > ${folder}/Viaggi/foto.png`);
  await shell(`printf '# Nascosta\\n' > ${folder}/.nascosta/nascosta.md`);
  // The message about the file of the last test lies over the lower part of the menu.
  await page.locator('[role="status"]:not([role="dialog"] *)').waitFor({ state: 'detached' });
  await tap(button('Modelli e importazione'));
  await tap(menu('Importa cartella'));
  await pickFolder('mkii-cartella');
  await toast('Note importate: 2');
  assert.equal(await card('Nascosta').count(), 0);

  await tap(page.getByRole('navigation', { name: 'Navigazione' }).getByRole('button').nth(2));
  await tap(page.getByRole('navigation', { name: 'Libreria' }).getByRole('button', { name: 'Viaggi' }));
  await card('Roma').waitFor();
  assert.equal(await card('Lista').count(), 0);
  await tap(card('Roma'));
  await tap(button('Leggi'));
  await page.waitForFunction(() => document.querySelector('.doc img')?.naturalWidth === 1);
  await tap(button('Scrivi'));
  await list();
  await tap(page.getByRole('navigation', { name: 'Navigazione' }).getByRole('button').nth(2));
  await tap(page.getByRole('navigation', { name: 'Libreria' }).getByRole('button', { name: 'Tutte le note' }));
  await tap(card('Lista'));
  assert.match(await text(), /Vedi \[\[Roma\]\]\./);
  await list();
});

test('a note is given to the print service of the system', async () => {
  await tap(card('Lista'));
  await tap(button('Altre azioni'));
  await tap(menu('Stampa'));
  await until('The print dialog', async () => (await shell('dumpsys activity activities | grep -i resumed')).includes('printspooler'));
  // The preview numbers the sheets it was given. The screen of the app would be one; this note needs more.
  const sheets = await until('The preview', async () => / text="1\/(\d+)"/.exec(await screen())?.[1]);
  assert.ok(Number(sheets) > 1, sheets);
  // The sheet stays in the page as long as the system may ask for it again, and then goes.
  assert.equal(await page.locator('#print .doc').count(), 1);
  await shell(BACK);
  await page.locator('#print').waitFor({ state: 'detached' });
  await list();
});

test('a backup is written where the user wants and brings the notes back', async () => {
  await shell('rm -f /sdcard/Download/*.mkii');
  await tap(page.getByRole('navigation', { name: 'Navigazione' }).getByRole('button').nth(3));
  await tap(page.getByRole('region', { name: /Impostazioni|Settings/ }).getByRole('button', { name: 'Dati', exact: true }));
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
  await tap(page.getByRole('navigation', { name: 'Navigazione' }).getByRole('button').nth(3));
  if (!(await page.getByRole('button', { name: 'Scegli file' }).count())) await tap(page.getByRole('region', { name: /Impostazioni|Settings/ }).getByRole('button', { name: 'Dati', exact: true }));
  await tap(page.getByRole('button', { name: 'Scegli file' }));
  await tap(page.locator('[role="dialog"] button[type="submit"]'));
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
  await tap(page.locator('[role="dialog"] input').first());
  await type(SECRET);
  await tap(page.locator('[role="dialog"] input').nth(1));
  await type(SECRET);
  await tap(page.locator('[role="dialog"] button[type="submit"]'));
  await page.locator('[role="dialog"] code').waitFor({ timeout: 40_000 });
  await tap(page.locator('[role="dialog"] button[type="submit"]'));
  await toast('Nota protetta');
  await until('The protected screen', async () => /SECURE/.test(await shell(`dumpsys window windows | grep -A12 ${APP}/ | grep "fl="`)));

  await shell(`am force-stop ${APP}`);
  await start();
  await tap(card('Dal telefono'));
  await tap(page.locator('form:not([role="dialog"] *) input'));
  await type(SECRET);
  await shell('input keyevent 66');
  await page.locator('form:not([role="dialog"] *)').waitFor({ state: 'detached', timeout: 40_000 });
  await until('The text', () => page.evaluate(() => document.querySelector('.cm-content, .doc').textContent.includes('parola')));
  await list();
});

test('the page has no errors', () => assert.deepEqual(errors, []));
