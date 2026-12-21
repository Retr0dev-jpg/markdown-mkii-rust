// New versions: a small server stands in for GitHub. Nothing is installed here: the only installer is one the app must refuse.
import assert from 'node:assert/strict';
import { randomBytes } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { after, afterEach, test } from 'node:test';
import { setTimeout as wait } from 'node:timers/promises';

import { debug } from './driver.mjs';
import { open as openApp } from './helpers.mjs';

const skip = !debug && 'needs a debug build of the app';

const release = (version) => ({
  tag_name: `v${version}`,
  prerelease: version.includes('-'),
  body: `- La prima novità di ${version}\n- La seconda\n\n### Files\n\n- un file`,
  assets: [],
});
const INSTALLER = 'markdown-mkii-rust_97.0.0_windows-x64-setup.exe';
const FILES = '/releases/download/v97.0.0/';

/** A signature as the Tauri CLI writes it, with the name of the real key and no knowledge of its secret half. */
function forged() {
  const key = JSON.parse(readFileSync(new URL('../app/tauri.conf.json', import.meta.url), 'utf8')).plugins.updater.pubkey;
  const id = Buffer.from(Buffer.from(key, 'base64').toString().trim().split('\n')[1], 'base64').subarray(2, 10);
  const lines = [
    'untrusted comment: signature from tauri secret key',
    Buffer.concat([Buffer.from('ED'), id, randomBytes(64)]).toString('base64'),
    `trusted comment: timestamp:1800000000\tfile:${INSTALLER}\tversion:97.0.0`,
    randomBytes(64).toString('base64'),
  ];
  return Buffer.from(`${lines.join('\n')}\n`).toString('base64');
}

// Until the settings choose a channel it is the one of the installed version: a trial one looks for trial ones too.
const trial = /^version = "[^"]*-/m.test(readFileSync(new URL('../Cargo.toml', import.meta.url), 'utf8'));
const first = trial ? '99.0.0-beta.1' : '98.0.0';
const heading = (version) => `Versione ${version}${version.includes('-') ? ', di prova' : ''}`;

/** What the server answers: a list of releases, or `null` for an error. */
let answer = [release('99.0.0-beta.1'), release('98.0.0'), release('0.0.1')];
const asked = [];
const server = createServer((request, response) => {
  asked.push(request.url);
  const base = `http://${request.headers.host}`;
  if (request.url === `${FILES}latest.json`) {
    const platforms = { 'windows-x86_64': { signature: forged(), url: `${base}${FILES}${INSTALLER}` } };
    return void response.writeHead(200, { 'content-type': 'application/json' }).end(JSON.stringify({ version: '97.0.0', platforms }));
  }
  if (request.url === `${FILES}${INSTALLER}`) return void response.writeHead(200).end('not an installer');
  if (!answer || request.url !== '/releases.json') return void response.writeHead(500).end();
  response.writeHead(200, { 'content-type': 'application/json' }).end(JSON.stringify(answer));
});
await new Promise((ready) => server.listen(0, '127.0.0.1', ready));
// The tests end when they are done, whatever the server is doing.
server.unref();
process.env.MKII_UPDATE_URL = `http://127.0.0.1:${server.address().port}/`;

const app = await openApp({ after, afterEach });
const { button, toast } = app;
const page = new Proxy({}, { get: (_, name) => (typeof app.page[name] === 'function' ? app.page[name].bind(app.page) : app.page[name]) });

const row = () => page.locator('[data-row]', { hasText: 'Nuova versione' });
const channel = (name) => page.getByRole('group', { name: 'Canale' }).getByRole('button', { name }).click();
const about = async () => {
  await button('Impostazioni').click();
  await page.getByRole('region', { name: /Impostazioni|Settings/ }).getByRole('button', { name: 'Informazioni', exact: true }).click();
};
const later = () => page.locator('[role="dialog"]').getByRole('button', { name: 'Più tardi' }).click();

test('the app says at the start that there is a new version', { skip }, async () => {
  await page.locator('[role="status"]:not([role="dialog"] *)', { hasText: `È disponibile la versione ${first}.` }).waitFor({ timeout: 20_000 });
  await page.locator('[role="status"]:not([role="dialog"] *) button', { hasText: 'Vedi' }).click();
  await page.locator('[role="dialog"] h2', { hasText: heading(first) }).waitFor();
  assert.deepEqual(await page.locator('[role="dialog"] .doc li').allTextContents(), [`La prima novità di ${first}`, 'La seconda']);
  // This release has no installer, so the app only shows where the version is.
  await page.locator('[role="dialog"]').getByRole('button', { name: 'Apri la pagina' }).waitFor();
  await later();
  assert.equal(await page.locator('button[data-news][aria-label="Impostazioni"]').count(), 1);
});

test('the beta channel offers the trial versions too', { skip }, async () => {
  await about();
  await row().getByText(`È disponibile la versione ${first}.`).waitFor();
  await channel('Beta');
  await row().getByRole('button', { name: 'Cerca ora' }).click();
  await page.locator('[role="dialog"] h2', { hasText: 'Versione 99.0.0-beta.1, di prova' }).waitFor();
  await later();
  await channel('Stabile');
  await row().getByRole('button', { name: 'Cerca ora' }).click();
  await page.locator('[role="dialog"] h2', { hasText: 'Versione 98.0.0' }).waitFor();
  await later();
});

test('nothing newer and a server that fails are told apart', { skip }, async () => {
  answer = [release('0.0.1')];
  await channel('Beta');
  await row().getByRole('button', { name: 'Cerca ora' }).click();
  await row().getByText('Hai già l’ultima versione.').waitFor();
  assert.equal(await page.locator('button[data-news]').count(), 0);
  answer = null;
  await row().getByRole('button', { name: 'Cerca ora' }).click();
  await toast('GitHub non risponde');
});

test('an installer that the key of the updater did not sign is refused', { skip: skip || (process.platform !== 'win32' && 'the updater is for Windows') }, async () => {
  answer = [{ ...release('97.0.0'), assets: [{ name: INSTALLER, size: 16 }, { name: 'latest.json', size: 1 }] }];
  await row().getByRole('button', { name: 'Cerca ora' }).click();
  await page.locator('[role="dialog"] h2', { hasText: 'Versione 97.0.0' }).waitFor();
  await page.locator('[role="dialog"]').getByRole('button', { name: 'Aggiorna' }).click();
  await page.locator('[role="dialog"]', { hasText: 'L’aggiornamento non è riuscito.' }).waitFor({ timeout: 30_000 });
  // It was downloaded and then thrown away: the refusal is about the signature, not about the network.
  assert.ok(asked.includes(`${FILES}${INSTALLER}`));
  await later();
  await row().getByText('È disponibile la versione 97.0.0.').waitFor();
});

test('the check at the start can be turned off', { skip }, async () => {
  answer = [release('98.0.0')];
  await page.getByRole('switch', { name: 'Cerca all’avvio' }).click();
  await app.saved().catch(() => {});
  await app.restart();
  asked.length = 0;
  await wait(7000);
  assert.deepEqual(asked, []);
  assert.equal(await page.locator('[role="status"]:not([role="dialog"] *)').count(), 0);
});

test('the page has no errors', () => assert.deepEqual(app.errors, []));
