// Uses the real Windows app from the outside, one long session: each test starts where the previous one ended.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { after, afterEach, test } from 'node:test';
import { setTimeout as wait } from 'node:timers/promises';

import { open as openApp } from './helpers.mjs';

const SECRET = 'una frase lunga e facile 7';

const app = await openApp({ after, afterEach });
const { button, create, menu, open, press, restart, run, saved, text, titles, toast } = app;
const page = new Proxy({}, { get: (_, name) => (typeof app.page[name] === 'function' ? app.page[name].bind(app.page) : app.page[name]) });

test('a new archive opens with the welcome notes', async () => {
  assert.equal((await titles()).length, 2);
  await page.locator('.doc h1').waitFor();
  // Both formulas and diagrams are drawn.
  assert.ok(await page.locator('.doc .md-m svg').count());
  assert.ok(await page.evaluate(() => [...document.querySelectorAll('.doc .md-dia img')].every((i) => i.naturalWidth > 0)));
});

test('what is typed is drawn, saved and still there after a restart', async () => {
  await create('# Prova di scrittura\n\nTesto con **grassetto** e àèìòù 🎉');
  await page.locator('.doc strong', { hasText: 'grassetto' }).waitFor();
  assert.equal((await titles())[0], 'Prova di scrittura');
  // Closing right after a key must not lose it.
  await page.keyboard.type('!');
  await restart();
  await open('Prova di scrittura');
  assert.match(await text(), /🎉!$/);
});

test('formatting works with the bar and with the keyboard', async () => {
  await create('# Formati\n\nparola');
  await page.locator('.cm-line', { hasText: 'parola' }).dblclick();
  await press('Control+b');
  assert.match(await text(), /\*\*parola\*\*$/);
  await press('Control+b');
  assert.match(await text(), /\nparola$/);
  await page.locator('.fb').getByRole('button', { name: 'Elenco di attività' }).click();
  assert.match(await text(), /- \[ \] parola$/);
  await press('Control+z');
  assert.match(await text(), /\nparola$/);
  await button('Inserisci').click();
  await menu('Nota a piè di pagina').click();
  assert.match(await text(), /parola\[\^1\]\n\n\[\^1\]: $/);
});

test('tasks are ticked in the preview and on the board', async () => {
  await create('# Lavori\n\n## Da fare\n\n- [ ] uno\n- [ ] due\n\n## Fatti\n\n- [x] tre');
  await page.locator('.doc .md-task input').first().click();
  await page.waitForFunction(() => document.querySelector('.cm-content').textContent.includes('[x] uno'));
  await press('F6');
  await page.locator('.bc').nth(1).waitFor();
  assert.deepEqual(await page.locator('.bc h3 span:first-child').allTextContents(), ['Da fare', 'Fatti']);
  await page.locator('.bk', { hasText: 'due' }).click();
  await page.locator('.bk.done', { hasText: 'due' }).waitFor();
  await press('F6');
  assert.match(await text(), /- \[x\] uno\n- \[x\] due/);
  await saved();
});

test('links open notes and offer to create the missing ones', async () => {
  await create('# Partenza\n\nVai a [[Lavori]] o a [[Nota che manca]].');
  await page.locator('.doc .md-wl', { hasText: 'Lavori' }).click();
  await page.locator('.doc h1', { hasText: 'Lavori' }).waitFor();
  await button('Pannello della nota').click();
  await page.locator('.insp').getByRole('button', { name: 'Link' }).click();
  await page.locator('.insp .oi.go', { hasText: 'Partenza' }).click();
  await page.locator('.doc .md-miss').click();
  await page.locator('.toast button').click();
  await page.locator('.doc h1', { hasText: 'Nota che manca' }).waitFor();
  await button('Pannello della nota').click();
});

test('an empty note disappears when it is left', async () => {
  // The note made from the link was never written in: it goes too, and must be gone before the count.
  await open('Partenza');
  await page.waitForFunction(() => ![...document.querySelectorAll('.card .ct')].some((c) => c.textContent === 'Nota che manca'));
  const before = (await titles()).length;
  await press('Control+n');
  await page.waitForFunction((n) => document.querySelectorAll('.card').length === n, before + 1);
  await open('Partenza');
  await page.waitForFunction((n) => document.querySelectorAll('.card').length === n, before);
});

test('the search finds titles, words inside the notes and commands', async () => {
  await press('Control+p');
  await page.locator('.spot input').fill('grassetto');
  await page.locator('.ri', { hasText: 'Prova di scrittura' }).waitFor();
  await page.locator('.ri', { hasText: 'Ctrl B' }).waitFor();
  await press('Escape');
  assert.equal(await page.locator('.spot').count(), 0);
  await button('Filtra l’elenco').click();
  await page.locator('.sf2 input').fill('tre');
  await page.waitForFunction(() => document.querySelectorAll('.card').length === 1);
  await button('Filtra l’elenco').click();
});

test('find and replace changes the whole note', async () => {
  await create('# Cerca\n\ncane gatto cane');
  await press('Control+h');
  await page.locator('.fnd input').first().fill('cane');
  await page.locator('.fnd input').nth(1).fill('topo');
  assert.equal(await page.locator('.fnd .kb').textContent(), '2');
  await page.locator('.fnd').getByRole('button', { name: 'Tutti' }).click();
  assert.match(await text(), /topo gatto topo$/);
  await press('Escape');
  assert.equal(await page.locator('.fnd').count(), 0);
});

test('the commands rewrite the text', async () => {
  await create('# Ordine\n\n## Primo\n\n## Secondo\n\n| n |\n| --- |\n| 2 |\n| 10 |\n| 1 |');
  await run('Ordina tabella');
  await page.waitForFunction(() => /1\s*\|[^]*2\s*\|[^]*10\s*\|/.test([...document.querySelectorAll('.cm-line')].map((l) => l.textContent).join('\n').split('---')[1]));
  await run('Numera i titoli');
  await page.locator('.doc h2', { hasText: '1. Primo' }).or(page.locator('.doc h2', { hasText: '1 Primo' })).waitFor();
});

test('notes go to the trash, come back and are deleted for ever', async () => {
  await open('Cerca');
  await button('Altre azioni').click();
  await menu('Sposta nel cestino').click();
  await page.locator('.toast button', { hasText: 'Annulla' }).click();
  await page.locator('.card', { hasText: 'Cerca' }).waitFor();
  await open('Cerca');
  await button('Altre azioni').click();
  await menu('Sposta nel cestino').click();
  await page.locator('.side .si', { hasText: 'Cestino' }).click();
  await open('Cerca');
  await page.locator('.note-bar').waitFor();
  assert.equal(await page.locator('.fb').count(), 0);
  await button('Svuota il cestino').click();
  await page.locator('.dlg .yes').click();
  await toast('eliminata');
  // The row takes a moment to leave.
  await page.locator('.card').first().waitFor({ state: 'detached' });
  assert.equal((await titles()).length, 0);
  await page.locator('.side .si', { hasText: 'Tutte le note' }).click();
});

test('the printer gets the note and nothing of the window', async () => {
  await open('Lavori');
  await button('Altre azioni').click();
  await menu('Stampa').waitFor();
  // The dialog of the system cannot be driven: this stands where it opens and looks at the page as the printer would.
  await page.evaluate(() => {
    window.print = () => {
      const sheet = document.querySelector('#print');
      const drawn = (part) => getComputedStyle(part).display !== 'none' && part.getBoundingClientRect().height > 0;
      const others = [...document.body.querySelectorAll('*')].filter((part) => !sheet.contains(part) && !part.contains(sheet));
      window.printed = { sheet: drawn(sheet), words: sheet.innerText, others: others.filter(drawn).length, title: document.title };
    };
  });
  await page.emulateMedia({ media: 'print' });
  await page.evaluate(() => [...document.querySelectorAll('[role=menuitem]')].find((item) => item.textContent.includes('Stampa')).click());
  const printed = await (await page.waitForFunction(() => window.printed)).jsonValue();
  await page.emulateMedia({ media: null });
  await page.evaluate(() => delete window.print);
  assert.ok(printed.sheet);
  assert.match(printed.words, /Da fare[^]*uno[^]*Fatti/);
  assert.equal(printed.others, 0);
  assert.equal(printed.title, 'Lavori');
  assert.equal(await page.locator('#print').count(), 0);
  assert.equal(await page.title(), 'Markdown MkII');
});

test('versions and details of a note', async () => {
  await open('Lavori');
  await button('Pannello della nota').click();
  const panel = page.locator('.insp');
  await panel.getByRole('button', { name: 'Dettagli' }).click();
  await panel.getByRole('button', { name: 'Aggiungi categoria' }).click();
  await page.locator('.dlg input').fill('Ufficio');
  await press('Enter');
  await page.locator('.side .si', { hasText: 'Ufficio' }).waitFor();
  await panel.getByRole('button', { name: 'Verde' }).click();
  await page.locator('.card.on .tile.c-verde').waitFor();
  await panel.getByRole('button', { name: 'Indice' }).click();
  assert.equal(await panel.locator('.oi').count(), 3);
  await button('Pannello della nota').click();
});

test('protected notes: password, lock, wrong password, unlock', async () => {
  await create('# Segreto\n\nIl tesoro è sotto il pozzo.');
  await button('Altre azioni').click();
  await menu('Proteggi nota').click();
  await page.locator('.dlg input').first().fill(SECRET);
  await page.locator('.dlg input').nth(1).fill('diversa');
  await page.locator('.dlg .yes').click();
  await page.locator('.dlg .warn').waitFor();
  await page.locator('.dlg input').nth(1).fill(SECRET);
  await page.locator('.dlg .yes').click();
  const code = await page.locator('.rc code').textContent({ timeout: 20_000 });
  assert.match(code, /^[A-Z0-9]+(-[A-Z0-9]+)+$/);
  await page.locator('.dlg .yes').click();
  await toast('Nota protetta');
  assert.match(await text(), /tesoro/);

  await button('Blocca note').click();
  await page.locator('.lock').waitFor();
  assert.doesNotMatch(await page.evaluate(() => document.body.textContent), /tesoro/);
  await press('Control+p');
  await page.locator('.spot input').fill('tesoro');
  await page.locator('.spot .empty').waitFor();
  await press('Escape');

  await page.locator('.lock input').fill('sbagliata davvero');
  await press('Enter');
  await page.locator('.lock .warn').waitFor({ timeout: 20_000 });
  await page.locator('.lock input').fill(SECRET);
  await press('Enter');
  await page.waitForFunction(() => document.querySelector('.cm-content')?.textContent.includes('tesoro'), undefined, { timeout: 20_000 });
  await page.keyboard.press('Control+End');
});

test('the text of a protected note is not readable in the files of the archive', async () => {
  await app.app.close();
  for (const name of ['notes.mkii', 'notes.mkii-wal']) {
    let data = Buffer.alloc(0);
    try {
      data = readFileSync(join(app.dir, 'data', name));
    } catch {
      continue;
    }
    assert.equal(data.includes('tesoro'), false, name);
  }
  await app.start();
  await open('Segreto');
  await page.locator('.lock').waitFor();
});

test('the settings change the app at once and are kept', async () => {
  await button('Impostazioni').click();
  await page.locator('.set').getByRole('button', { name: 'Scuro' }).click();
  await page.locator('.app.dark').waitFor();
  await page.locator('.set').getByRole('button', { name: 'Prugna' }).click();
  await page.locator('.app.a-prugna').waitFor();
  await page.locator('.set').getByRole('button', { name: 'English' }).click();
  await page.locator('.sbi h2', { hasText: 'Appearance' }).waitFor();
  await restart();
  await page.locator('.app.dark.a-prugna').waitFor();
  await page.getByRole('button', { name: 'New note', exact: true }).waitFor();
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.locator('.set').getByRole('button', { name: 'Italiano' }).click();
  await page.locator('.set').getByRole('button', { name: 'Chiaro' }).click();
});

test('a shortcut can be changed', async () => {
  await page.locator('.sn .si', { hasText: 'Scorciatoie' }).click();
  const row = page.locator('.sw-r', { hasText: 'Diapositive' });
  await row.locator('.btn').click();
  await press('Control+b');
  await toast('Già usata');
  await press('F9');
  await row.locator('.btn', { hasText: 'F9' }).waitFor();
  await button('Torna alle note').click();
  await open('Lavori');
  await press('F9');
  await page.locator('.show h1', { hasText: 'Lavori' }).waitFor();
  await press('ArrowRight');
  await press('Escape');
  assert.equal(await page.locator('.show').count(), 0);
});

test('the page has no errors', async () => {
  await wait(300);
  assert.deepEqual(app.errors, []);
});
