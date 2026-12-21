// Everything that goes through the file dialogs of Windows.
import assert from 'node:assert/strict';
import { copyFileSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { after, afterEach, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { deflateSync } from 'node:zlib';

import { open as openApp } from './helpers.mjs';

const app = await openApp({ after, afterEach });
const { button, create, menu, open, press, saved, text, titles, toast } = app;

const place = (...parts) => join(app.dir, ...parts);
const choose = (action, ...files) => app.app.choose(action, ...files);
const count = (n) => app.page.waitForFunction((wanted) => document.querySelectorAll('[data-note-id]').length === wanted, n);

/** A small red picture. */
function png() {
  const crc = (data) => {
    let c = ~0;
    for (const byte of data) {
      c ^= byte;
      for (let k = 0; k < 8; k++) c = c & 1 ? (c >>> 1) ^ 0xedb88320 : c >>> 1;
    }
    return ~c >>> 0;
  };
  const part = (name, data) => {
    const body = Buffer.concat([Buffer.from(name), data]);
    const [size, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
    size.writeUInt32BE(data.length);
    sum.writeUInt32BE(crc(body));
    return Buffer.concat([size, body, sum]);
  };
  const header = Buffer.from([0, 0, 0, 40, 0, 0, 0, 30, 8, 2, 0, 0, 0]);
  const rows = Buffer.concat(Array.from({ length: 30 }, () => Buffer.from([0, ...Array.from({ length: 40 }, () => [200, 30, 30]).flat()])));
  return Buffer.concat([Buffer.from('89504e470d0a1a0a', 'hex'), part('IHDR', header), part('IDAT', deflateSync(rows)), part('IEND', Buffer.alloc(0))]);
}

test('markdown files become notes', async () => {
  mkdirSync(place('in'));
  writeFileSync(place('in', 'uno.md'), '# Da file\r\n\r\nriga à\r\n');
  writeFileSync(place('in', 'due.txt'), 'solo testo');
  await choose(() => press('Control+o'), place('in', 'uno.md'), place('in', 'due.txt'));
  await count(4);
  await open('Da file');
  assert.match(await text(), /^# Da file\n\nriga à/);
  // The same files again add nothing.
  await choose(() => press('Control+o'), place('in', 'uno.md'), place('in', 'due.txt'));
  await toast('già');
  await count(4);
});

test('a cancelled dialog changes nothing', async () => {
  await choose(() => press('Control+o'));
  await count(4);
  assert.deepEqual(app.errors, []);
});

test('a picture is attached, drawn and saved again', async () => {
  writeFileSync(place('in', 'foto rossa.png'), png());
  await create('# Con immagine\n\n');
  await choose(async () => {
    await button('Inserisci').click();
    await menu('Immagine o allegato').click();
  }, place('in', 'foto rossa.png'));
  await app.page.waitForFunction(() => document.querySelector('.doc img')?.naturalWidth === 40);
  assert.match(await text(), /!\[.*\]\(.*\)/);
  await saved();
});

test('a note with its picture is exported and comes back the same', async () => {
  mkdirSync(place('out'));
  const before = await text();
  await choose(async () => {
    await button('Altre azioni').click();
    await menu('Esporta Markdown').click();
  }, place('out', 'nota.zip'));
  await toast('File salvato');
  assert.equal(readFileSync(place('out', 'nota.zip')).subarray(0, 2).toString(), 'PK');
  await button('Altre azioni').click();
  await menu('Sposta nel cestino').click();
  await app.page.getByRole('navigation', { name: 'Libreria' }).getByRole('button', { name: 'Cestino' }).click();
  await button('Svuota il cestino').click();
  await app.page.locator('[role="dialog"] button[type="submit"]').click();
  await count(0);
  await app.page.getByRole('navigation', { name: 'Libreria' }).getByRole('button', { name: 'Tutte le note' }).click();
  await choose(() => press('Control+o'), place('out', 'nota.zip'));
  await count(5);
  await open('Con immagine');
  await app.page.waitForFunction(() => document.querySelector('.doc img')?.naturalWidth === 40);
  assert.equal((await text()).replace(/\(.*\)/, ''), before.replace(/\(.*\)/, ''));
});

test('the HTML page stands alone', async () => {
  await choose(async () => {
    await button('Altre azioni').click();
    await menu('Esporta HTML').click();
  }, place('out', 'nota.html'));
  await toast('File salvato');
  const page = readFileSync(place('out', 'nota.html'), 'utf8');
  assert.match(page, /<h1[^>]*>Con immagine<\/h1>/);
  assert.match(page, /src="data:image\/png;base64,/);
  assert.doesNotMatch(page, /<script|att\.localhost/);
});

test('a backup brings everything back', async () => {
  await button('Impostazioni').click();
  await app.page.getByRole('region', { name: /Impostazioni|Settings/ }).getByRole('button', { name: 'Dati', exact: true }).click();
  await choose(() => app.page.locator('[data-row]', { hasText: 'Backup' }).getByRole('button').first().click(), place('out', 'tutto.mkii'));
  await toast('ackup');
  assert.deepEqual(readdirSync(place('out')).sort(), ['nota.html', 'nota.zip', 'tutto.mkii']);

  await button('Torna alle note').click();
  await open('Da file');
  await button('Altre azioni').click();
  await menu('Sposta nel cestino').click();
  await create('# Dopo il backup');
  await button('Impostazioni').click();
  await choose(async () => {
    await app.page.locator('[data-row]', { hasText: 'Ripristina' }).getByRole('button').first().click();
    await app.page.locator('[role="dialog"] button[type="submit"]').click();
  }, place('out', 'tutto.mkii'));
  await toast('Archivio ripristinato');
  await count(5);
  const found = await titles();
  assert.ok(found.includes('Da file') && !found.includes('Dopo il backup'), found.join());
});

test('a file that is not a backup is refused and nothing is lost', async () => {
  await button('Impostazioni').click();
  await app.page.getByRole('region', { name: /Impostazioni|Settings/ }).getByRole('button', { name: 'Dati', exact: true }).click();
  await choose(async () => {
    await app.page.locator('[data-row]', { hasText: 'Ripristina' }).getByRole('button').first().click();
    await app.page.locator('[role="dialog"] button[type="submit"]').click();
  }, place('in', 'uno.md'));
  await app.page.locator('[role="status"]:not([role="dialog"] *)').waitFor();
  await button('Torna alle note').click();
  await count(5);
});

test('the reset leaves an empty archive', async () => {
  await button('Impostazioni').click();
  await app.page.getByRole('region', { name: /Impostazioni|Settings/ }).getByRole('button', { name: 'Dati', exact: true }).click();
  await app.page.locator('[data-row]').getByRole('button', { name: 'Elimina tutto…' }).click();
  await app.page.locator('[role="dialog"] input').fill('elimina');
  await app.page.locator('[role="dialog"] button[type="submit"]').click();
  await count(2);
  assert.ok(!(await titles()).includes('Da file'));
});

test('the archive of the previous program comes in, protected notes too', async () => {
  // A copy: the program must not even touch the file of the user.
  const old = place('in', 'notes.db');
  copyFileSync(fileURLToPath(new URL('../crates/core/tests/data/old-archive.db', import.meta.url)), old);
  const before = readFileSync(old);
  const yes = app.page.locator('[role="dialog"] button[type="submit"]');
  const fields = app.page.locator('[role="dialog"] input');
  await choose(async () => {
    await button('Modelli e importazione').click();
    await menu('Importa dalla versione precedente').click();
  }, old);
  await app.page.locator('[role="dialog"]', { hasText: 'Protette: 1' }).waitFor();
  await yes.click();
  await fields.nth(1).waitFor();
  for (const i of [0, 1]) await fields.nth(i).fill('la nuova password 9');
  await yes.click();
  await app.page.locator('[role="dialog"] code').waitFor({ timeout: 30_000 });
  await yes.click();
  await app.page.locator('[role="dialog"]', { hasText: 'vecchia password' }).waitFor();
  await fields.first().fill('sbagliata');
  await yes.click();
  await app.page.locator('[role="dialog"] [role="alert"]').waitFor({ timeout: 30_000 });
  await fields.first().fill('Una frase lunga 42!');
  await yes.click();
  await app.page.locator('[role="dialog"]').waitFor({ state: 'detached', timeout: 30_000 });
  await count(4);
  assert.ok((await titles()).includes('Spesa'));
  await open('Segreta');
  assert.match(await text(), /^# Segreta\n\nsecondo testo/);
  assert.deepEqual(readFileSync(old), before);
});

test('the page has no errors', () => assert.deepEqual(app.errors, []));
