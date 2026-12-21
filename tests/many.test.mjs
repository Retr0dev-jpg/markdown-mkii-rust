// Several notes at once, then the password: its hint and its removal. One long session, as in app.test.mjs.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { after, afterEach, test } from 'node:test';

import { open as openApp } from './helpers.mjs';

const SECRET = 'una frase lunga e facile 7';
// The smallest picture there is: one transparent pixel.
const PIXEL = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=', 'base64');

const app = await openApp({ after, afterEach });
const { button, create, menu, open, press, saved, text, toast } = app;
const page = new Proxy({}, { get: (_, name) => (typeof app.page[name] === 'function' ? app.page[name].bind(app.page) : app.page[name]) });

const card = (title) => page.locator(`[data-note-id][data-title*="${title}"]`);
const picked = () => page.locator('[data-note-id]:has([aria-pressed="true"])').evaluateAll((rows) => rows.map((row) => row.dataset.title));
const act = async (...names) => {
  await button('Azioni sulle note selezionate').click();
  for (const name of names) await menu(name).click();
};
const answer = async (...values) => {
  for (const [i, value] of values.entries()) await page.locator('[role="dialog"] input').nth(i).fill(value);
  await page.locator('[role="dialog"] button[type="submit"]').click();
};
const settings = async (name) => {
  await button('Impostazioni').click();
  await page.getByRole('region', { name: /Impostazioni|Settings/ }).getByRole('button', { name: name, exact: true }).click();
};

test('several notes change together', async () => {
  for (const title of ['Uno', 'Due', 'Tre']) await create(`# ${title}\n\ntesto di ${title.toLowerCase()}`);
  await button('Seleziona più note').click();
  await card('Uno').click();
  await card('Due').click();
  await page.locator('.bulk', { hasText: '2 selezionate' }).waitFor();

  await act('Aggiungi ai preferiti');
  await toast('2 note modificate');
  assert.equal(await page.locator('[data-note-id] [data-star]').count(), 2);

  await act('Categoria', 'Nuova categoria');
  await answer('Lavoro');
  await page.getByRole('navigation', { name: 'Libreria' }).getByRole('button', { name: /^Lavoro\s*2$/ }).waitFor();

  await act('Tag', 'Nuovo tag');
  await answer('urgente');
  await page.getByRole('navigation', { name: 'Libreria' }).getByRole('button', { name: '#urgente' }).waitFor();
  // The menu of the tags stays open: one click takes the tag away from all, the next gives it back.
  await act('Tag', '#urgente');
  await page.getByRole('navigation', { name: 'Libreria' }).getByRole('button', { name: '#urgente' }).waitFor({ state: 'detached' });
  await press('Escape');

  await button('Azioni sulle note selezionate').click();
  await page.locator('[role="menu"]').getByRole('button', { name: 'Verde' }).click();
  await button('Fine').click();
  assert.equal(await page.locator('[data-note-id][data-color="verde"] [style*="t-verde"]').count(), 2);
  assert.equal(await page.locator('.bulk').count(), 0);
});

test('Ctrl and Shift choose notes without the button', async () => {
  await open('Tre');
  await card('Uno').click({ modifiers: ['Control'] });
  assert.deepEqual((await picked()).sort(), ['Tre', 'Uno']);
  await card('Uno').click({ modifiers: ['Control'] });
  assert.deepEqual(await picked(), ['Tre']);
  // Shift takes the notes from the last one clicked to this one.
  const titles = await app.titles();
  await card(titles.at(-1)).click({ modifiers: ['Shift'] });
  assert.deepEqual(await picked(), titles.filter((title, at) => title === 'Tre' || at >= titles.indexOf('Uno')));
  await card(titles[0]).click();
  await press('Control+a');
  assert.equal((await picked()).length, titles.length);
  await press('Escape');
  assert.equal(await page.locator('.bulk').count(), 0);
});

test('several notes are protected together, with a hint for the password', async () => {
  await button('Seleziona più note').click();
  await card('Uno').click();
  await card('Due').click();
  await act('Proteggi');
  // A hint that holds the password is refused.
  await answer(SECRET, SECRET, `è ${SECRET.toUpperCase()}`);
  await page.locator('[role="dialog"] [role="alert"]', { hasText: 'suggerimento' }).waitFor({ timeout: 20_000 });
  await answer(SECRET, SECRET, 'quella del quaderno');
  await page.locator('[role="dialog"] code').waitFor({ timeout: 20_000 });
  await page.locator('[role="dialog"] button[type="submit"]').click();
  await toast('2 note protette');
  await button('Fine').click();

  await button('Blocca note').click();
  await open('Uno');
  await page.locator('form:not([role="dialog"] *)').getByRole('button', { name: 'Mostra il suggerimento' }).click();
  await page.locator('form:not([role="dialog"] *)').getByText('quella del quaderno').waitFor();
  // The same line is in the question that asks the password.
  await button('Sblocca note').click();
  await page.locator('[role="dialog"]').getByRole('button', { name: 'Mostra il suggerimento' }).click();
  await page.locator('[role="dialog"]').getByText('quella del quaderno').waitFor();
  await answer(SECRET);
  await page.waitForFunction(() => document.querySelector('.cm-content')?.textContent.includes('testo di uno'), undefined, { timeout: 20_000 });
});

test('the hint can be changed and taken away', async () => {
  await settings('Sicurezza');
  const row = page.locator('[data-row]', { hasText: 'Suggerimento per la password' });
  await row.getByRole('button', { name: 'Cambia…' }).click();
  assert.equal(await page.locator('[role="dialog"] input').nth(1).inputValue(), 'quella del quaderno');
  await answer('sbagliata davvero', 'altro');
  await page.locator('[role="dialog"] [role="alert"]').waitFor({ timeout: 20_000 });
  await answer(SECRET, '');
  await toast('Suggerimento tolto');
  await row.getByRole('button', { name: 'Imposta…' }).click();
  await answer(SECRET, 'sul quaderno blu');
  await toast('Suggerimento salvato');
  await row.getByRole('button', { name: 'Cambia…' }).waitFor();
  await button('Torna alle note').click();
});

test('a picture stays in its note when the protection changes', async () => {
  writeFileSync(join(app.dir, 'punto.png'), PIXEL);
  await create('# Con figura\n\n');
  await app.app.choose(async () => {
    await button('Inserisci').click();
    await menu('Immagine o allegato').click();
  }, join(app.dir, 'punto.png'));
  const drawn = () => page.waitForFunction(() => document.querySelector('.doc img')?.naturalWidth === 1);
  await drawn();
  await saved();
  for (const [command, done] of [['Proteggi nota', 'Nota protetta'], ['Rimuovi protezione', 'Protezione rimossa']]) {
    await button('Altre azioni').click();
    await menu(command).click();
    if (command.startsWith('Rimuovi')) await page.locator('[role="dialog"] button[type="submit"]').click();
    await toast(done);
    // What is typed next is saved over the text the archive rewrote.
    await app.editor().click();
    await press('Control+End');
    await page.keyboard.type(' poi');
    await saved();
    await drawn();
  }
  assert.match(await text(), /poi poi$/);
});

test('removing the password gives the notes back in the clear', async () => {
  await settings('Sicurezza');
  await page.locator('[data-row]', { hasText: 'non più cifrate' }).getByRole('button', { name: 'Togli…' }).click();
  await page.locator('[role="dialog"] p', { hasText: 'Le note protette (2)' }).waitFor();
  await answer('sbagliata davvero');
  await page.locator('[role="dialog"] [role="alert"]').waitFor({ timeout: 20_000 });
  await answer(SECRET);
  await toast('Password tolta');
  await page.locator('[data-row]', { hasText: 'Password' }).getByRole('button', { name: 'Scegli password' }).waitFor();
  assert.equal(await page.locator('[data-row]', { hasText: 'Suggerimento per la password' }).count(), 0);
  await button('Torna alle note').click();
  await open('Due');
  assert.match(await text(), /testo di due/);

  await app.app.close();
  const archive = ['notes.mkii', 'notes.mkii-wal'].map((name) => {
    try {
      return readFileSync(join(app.dir, 'data', name));
    } catch {
      return Buffer.alloc(0);
    }
  });
  assert.ok(Buffer.concat(archive).includes('testo di due'), 'the text is in the clear in the archive');
  await app.start();
  await open('Uno');
  assert.match(await text(), /testo di uno/);
});

test('the page has no errors', () => assert.deepEqual(app.errors, []));
