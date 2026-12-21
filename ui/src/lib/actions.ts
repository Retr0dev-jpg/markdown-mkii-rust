/** What the user can do, with its questions and its messages. */
import { getCurrentWindow } from '@tauri-apps/api/window';
import { dialogs, type Field, menus, toasts, viewport } from 'mkii-ui';

import { printer } from './android';
import { api, type ImportReport, type Note, type OldArchive, type Patch, type Vault } from './api';
import { app } from './app.svelte';
import { dayTitle, isoDay, stamp } from './dates';
import { drawn } from './drawn';
import { block, type Block, footnote, insertBlock, link, surround, toggleTask } from './editing';
import { language, problem, t } from './i18n.svelte';
import { welcome } from './welcome';

/** Runs something and says what went wrong. */
export async function guard<T>(work: () => Promise<T>): Promise<T | undefined> {
  try {
    return await work();
  } catch (error) {
    toasts.say(problem(error));
    return undefined;
  }
}

// New notes

export async function newNote(): Promise<void> {
  const { template } = app.settings;
  const section = app.section;
  const now = new Date();
  const number = isoDay(now.getTime()).replaceAll('-', '') + now.toTimeString().slice(0, 5).replace(':', '');
  const text = template === 'blank' ? '' : template === 'zettel' ? `# \n\nID: ${number}\n\n` : '# ';
  const note = await app.create({
    text,
    category: section.startsWith('cat:') ? section.slice(4) : '',
    tags: section.startsWith('tag:') ? [section.slice(4)] : [],
  });
  if (note && section === 'favorites') {
    await app.patch([note.id], { favorite: true });
    app.section = section;
  }
}

/** Opens the note of today, or creates it. */
export async function dailyNote(): Promise<void> {
  const title = dayTitle(Date.now(), language.current);
  const found = app.live.find((n) => n.title === title);
  if (found) await app.open(found.id);
  else await app.create({ text: t('dailyText', { title }) }, 4);
}

export const meetingNote = () => app.create({ text: t('meetingText') }, 4);

export async function openTitle(title: string): Promise<boolean> {
  const wanted = title.split('#')[0]?.trim().toLowerCase() ?? '';
  const found = app.live.find((n) => n.title.trim().toLowerCase() === wanted);
  if (found) {
    await app.open(found.id);
    return true;
  }
  const clean = title.split('#')[0]?.trim() ?? title;
  const run = () => void app.create({ text: `# ${clean}\n\n` }, 2);
  toasts.say(t('noNoteCalled', { title: clean }), { action: { label: t('createIt'), run } });
  return false;
}

export async function duplicate(note: Note): Promise<void> {
  menus.close();
  await guard(async () => {
    await app.saver.flush();
    const copy = await api.duplicate(note.id, t('copySuffix', { title: app.titleOf(note) }));
    app.merge([copy]);
    await app.open(copy.id);
  });
}

// Lists

/** Moves notes to the archive or to the trash, or back when they are already there. */
export async function move(notes: Note[], to: 'archived' | 'trash'): Promise<void> {
  menus.close();
  const first = notes[0];
  if (!first) return toasts.say(t('selectFirst'));
  const back = notes.every((n) => n.state === to);
  const many = notes.length > 1;
  const text = back ? (many ? 'restoredMany' : 'restored') : to === 'archived' ? (many ? 'archivedMany' : 'archived') : many ? 'trashedMany' : 'trashed';
  app.select(false);
  await app.patch(notes.map((n) => n.id), { state: back ? 'live' : to }, { text: t(text), state: first.state });
  if (notes.some((n) => n.id === app.id) && app.note && !app.belongs(app.note)) openNeighbour();
}

/** After the open note left the list, shows the one that took its place. */
function openNeighbour(): void {
  const next = app.visible[0];
  if (viewport.kind === 'phone' || !next || (next.protected && !app.vault.unlocked)) app.close();
  else void app.open(next.id);
}

export async function erase(notes: Note[]): Promise<void> {
  menus.close();
  if (!notes.length) return toasts.say(t('selectFirst'));
  const all = notes.length > 1;
  const sure = await dialogs.ask({
    title: t(all ? 'emptyTrashAsk' : 'deleteAsk'),
    text: all ? t('emptyTrashText', { n: notes.length }) : t('deleteText'),
    confirm: t('deleteForever'),
    danger: true,
  });
  if (!sure) return;
  await guard(async () => {
    const ids = notes.map((n) => n.id);
    await api.remove(ids);
    app.select(false);
    app.removed(ids);
    toasts.say(t('deleted'));
  });
}

/** Changes the selected notes together. Those that leave the list leave the selection too. */
export async function changeMany(notes: Note[], patch: Patch): Promise<void> {
  if (!notes.length) return toasts.say(t('selectFirst'));
  await guard(async () => {
    await app.saver.flush();
    app.merge(await api.patch(notes.map((n) => n.id), patch));
    const here = new Set(app.visible.map((n) => n.id));
    app.selected = new Set([...app.selected].filter((id) => here.has(id)));
    if (notes.length > 1) toasts.say(t('changedMany', { n: notes.length }));
  });
}

export async function renameLabel(kind: 'category' | 'tag', from: string): Promise<void> {
  await dialogs.ask({
    title: t('rename'),
    fields: [{ key: 'name', label: t('name'), value: from }],
    confirm: t('rename'),
    act: (values) => changeLabel(kind, from, values.name?.trim() || from),
  });
}

export async function removeLabel(kind: 'category' | 'tag', name: string): Promise<void> {
  await dialogs.ask({
    title: t('removeLabelAsk', { name: kind === 'tag' ? `#${name}` : name }),
    text: t(kind === 'tag' ? 'removeTagText' : 'removeCategoryText'),
    confirm: t('remove'),
    danger: true,
    act: () => changeLabel(kind, name, ''),
  });
}

async function changeLabel(kind: 'category' | 'tag', from: string, to: string): Promise<void> {
  if (from === to) return;
  await app.saver.flush();
  app.merge(await (kind === 'tag' ? api.renameTag : api.renameCategory)(from, to));
  if (app.section === `${kind === 'tag' ? 'tag' : 'cat'}:${from}`) app.section = to ? `${kind === 'tag' ? 'tag' : 'cat'}:${to}` : 'all';
  await app.reload();
}

export async function addLabel(kind: 'category' | 'tag', notes: Note[]): Promise<void> {
  await dialogs.ask({
    title: t(kind === 'tag' ? 'newTag' : 'newCategory'),
    fields: [{ key: 'name', label: t('name') }],
    confirm: t('add'),
    act: async (values) => {
      const name = values.name?.trim();
      if (name) await changeMany(notes, kind === 'tag' ? { addTags: [name] } : { category: name });
    },
  });
}

// Text

/** Changes the text of the open note, showing the editor if it is hidden. */
export function edit(change: Parameters<typeof app.editor.apply>[0]): void {
  if (!app.editable) return;
  menus.close();
  app.searching = false;
  if (!app.showSource) app.setView(app.writing);
  app.editor.apply(change);
  requestAnimationFrame(() => app.editor.focus());
}

const mark = (open: string, close = open, placeholder?: () => string) => () =>
  edit((s) => surround(s, open, close, placeholder?.() ?? t('phText')));
const line = (prefix: Block) => () => edit((s) => block(s, prefix));
const piece = (text: () => string, select?: () => string) => () => edit((s) => insertBlock(s, text(), select?.()));

const FENCE = '```';

export const format = {
  bold: mark('**'),
  italic: mark('*'),
  strike: mark('~~'),
  highlight: mark('=='),
  code: mark('`', '`', () => t('code').toLowerCase()),
  link: () => edit((s) => link(s, t('phLink'))),
  noteLink: mark('[[', ']]', () => t('phNote')),
  h1: line('# '),
  h2: line('## '),
  h3: line('### '),
  plain: line(''),
  bullets: line('- '),
  numbers: line('1. '),
  tasks: line('- [ ] '),
  quote: line('> '),
  footnote: () => edit(footnote),
  table: piece(() => t('phTable')),
  callout: piece(() => t('phCallout')),
  codeBlock: piece(() => `${FENCE}rust\nlet x = 1;\n${FENCE}`, () => 'let x = 1;'),
  formula: piece(() => '$$\n\\int_{-\\infty}^{+\\infty} e^{-x^2}\\,dx = \\sqrt{\\pi}\n$$', () => '\\int_{-\\infty}^{+\\infty} e^{-x^2}\\,dx = \\sqrt{\\pi}'),
  diagram: piece(() => `${FENCE}mermaid\n${t('phDiagram')}\n${FENCE}`),
  rule: piece(() => '---'),
  dateTime: () => edit((s) => s.replaceSelection(stamp(Date.now(), language.current))),
};

export const tick = (at: number) => {
  if (app.editable) app.editor.apply((s) => toggleTask(s, at));
};

/** Commands that rewrite the text in Rust. */
export async function rewrite(tool: 'format' | 'number' | 'toc' | 'sort'): Promise<void> {
  if (!app.editable) return;
  menus.close();
  app.searching = false;
  if (!app.showSource) app.setView(app.writing);
  const { id, text } = app;
  const { line: row, column } = app.editor.place;
  try {
    const result = await api.tool(tool, text, row, column);
    if (app.id === id && app.text === text) app.editor.replace(result);
  } catch {
    toasts.say(t(tool === 'sort' ? 'noTable' : 'err_invalid'));
  }
}

export async function csvTable(): Promise<void> {
  if (!app.editable) return;
  let table = '';
  const yes = await dialogs.ask({
    title: t('csvTable'),
    text: t('csvHint'),
    fields: [{ key: 'csv', label: t('csvData'), kind: 'area', mono: true }],
    confirm: t('insert'),
    act: async (values) => {
      table = await api.csvTable(values.csv ?? '');
    },
  });
  if (yes && table.trim()) edit((s) => insertBlock(s, table.trimEnd()));
}

/** Moves the selected text to a new note and leaves a link in its place. */
export async function extract(): Promise<void> {
  if (!app.editable || !app.note) return;
  const text = app.editor.selected.trim();
  if (!text) return toasts.say(t('extractFirst'));
  const from = app.note;
  const heading = /^\s*#{1,6}\s+(.+)$/m.exec(text.split('\n')[0] ?? '')?.[1];
  const title = (heading ?? text.split('\n')[0] ?? '').replace(/[[\]#*`_~=|]/g, '').replace(/^[\s>\-+\d.)]*/, '').trim().slice(0, 80) || t('untitled');
  const taken = new Set(app.notes.map((n) => n.title.toLowerCase()));
  let name = title;
  for (let n = 2; taken.has(name.toLowerCase()); n++) name = `${title} ${n}`;
  const body = heading ? text.split('\n').slice(1).join('\n').trim() : text;
  const note = await app.create({ text: `# ${name}\n\n${body}\n`, category: from.category, protected: from.protected }, 0, false);
  if (note && app.id === from.id) edit((s) => s.replaceSelection(`[[${name}]]`));
}

export async function saveNow(): Promise<void> {
  if (await app.saver.flush()) toasts.say(t('savedToast'));
}

export function find(): void {
  if (app.status !== 'ready') return;
  app.searching = false;
  if (!app.showSource) app.setView(app.writing);
  requestAnimationFrame(() => app.editor.find());
}

export async function slides(): Promise<void> {
  if (app.status !== 'ready') return;
  menus.close();
  app.searching = false;
  await guard(async () => {
    const id = app.id;
    const found = await api.slides(app.text, app.look);
    if (app.id === id) app.slides = found;
  });
}

// Out of the app

export async function copy(text: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text);
    toasts.say(t('copied'));
  } catch {
    toasts.say(t('err_invalid'));
  }
}

export async function share(): Promise<void> {
  menus.close();
  if (app.status !== 'ready' || !app.note) return;
  const { note, text } = app;
  if (viewport.mobile) await guard(() => api.share(note.title, text));
  else await copy(text);
}

export async function exportMarkdown(notes: Note[]): Promise<void> {
  menus.close();
  await guard(async () => {
    await app.saver.flush();
    if (await api.exportMarkdown(notes.map((n) => n.id))) toasts.say(t('exported'));
  });
}

export async function exportHtml(note: Note): Promise<void> {
  menus.close();
  await guard(async () => {
    await app.saver.flush();
    if (await api.exportHtml(note.id, { ...app.look, dark: app.settings.htmlDark }, app.settings.htmlToc)) toasts.say(t('exported'));
  });
}

/** A computer prints from the page, Android through its activity. */
export const canPrint = () => !viewport.mobile || printer.available;

/** Draws the note in light colours in a part of the page that only the printer sees. */
export async function printNote(): Promise<void> {
  menus.close();
  app.searching = false;
  if (app.status !== 'ready' || !canPrint()) return;
  await guard(async () => {
    const { html } = await api.render(app.text, { ...app.look, dark: false });
    const name = document.title;
    const title = app.note?.title || name;
    app.print = html;
    try {
      await new Promise((done) => setTimeout(done, 60));
      await Promise.all([...document.querySelectorAll<HTMLImageElement>('#print img')].map((i) => i.decode().catch(() => undefined)));
      // The title of the page is the heading of each sheet and the name a PDF is saved with.
      document.title = title;
      if (printer.available) await printer.print(title);
      else window.print();
    } finally {
      document.title = name;
      app.print = '';
    }
  });
}

// Into the app

function report(found: ImportReport | null | undefined): void {
  if (!found) return toasts.hide();
  const parts = [t('imported', { n: found.added })];
  if (found.known) parts.push(t('importedKnown', { n: found.known }));
  if (found.failed.length) parts.push(t('importedFailed', { n: found.failed.length }));
  toasts.say(found.added || found.known || found.failed.length ? parts.join('. ') : t('nothingToImport'));
}

async function importWith(work: () => Promise<ImportReport | null>): Promise<void> {
  menus.close();
  app.searching = false;
  await guard(async () => {
    const found = await work();
    if (found) app.notes = (await api.boot()).notes;
    report(found);
  });
}

export const importFiles = () => importWith(api.importFiles);
export const importFolder = () => importWith(api.importFolder);

/** Files dropped on the window: notes are imported, the others go into the open note. */
export async function dropped(notes: number, others: number): Promise<void> {
  if (notes && !others) return importWith(api.importDropped);
  const { id } = app;
  if (!app.editable || !id) return toasts.say(t('attachNeedsNote'));
  await guard(async () => insertAttachments(id, await api.attachDropped(id)));
}

function insertAttachments(id: string, found: string[]): void {
  if (found.length && app.id === id) edit((s) => s.replaceSelection(found.join('\n')));
}

export async function attach(): Promise<void> {
  const { id } = app;
  if (!app.editable || !id) return;
  menus.close();
  await guard(async () => insertAttachments(id, await api.attachFiles(id)));
}

app.attachFiles = async (files) => {
  const { id } = app;
  if (!app.editable || !id) return;
  await guard(async () => {
    const found: string[] = [];
    for (const file of files) found.push(await api.attachBytes(id, file.name || 'image.png', await file.arrayBuffer()));
    insertAttachments(id, found);
  });
};

/** Brings in the notes of the previous program. */
export async function importOld(): Promise<void> {
  menus.close();
  const here = await api.oldFind().catch(() => false);
  let other = !here;
  if (here) {
    const yes = await dialogs.ask({
      title: t('oldTitle'),
      text: t('oldFound'),
      confirm: t('importNow'),
      other: { label: t('otherFile'), run: () => (other = true) },
    });
    if (!yes) return;
  }
  const found = await guard(() => api.oldPick(!other));
  if (found) await importOldNotes(found);
}

async function importOldNotes(found: OldArchive): Promise<void> {
  const numbers = t('oldSummary', { n: found.notes, p: found.protected });
  let withProtected = found.protected > 0;
  const go = await dialogs.ask({
    title: t('oldTitle'),
    text: numbers,
    confirm: t('import'),
    ...(withProtected && { other: { label: t('skipProtected'), run: () => (withProtected = false) } }),
  });
  if (!go || (withProtected && !(await openVault()))) return void api.oldCancel();
  const bring = async (secret: string | null) => {
    toasts.say(t('importing'), { stay: true });
    try {
      const { report: result, notes } = await api.oldImport(secret);
      app.notes = notes;
      report(result);
    } catch (error) {
      toasts.hide();
      throw error;
    }
  };
  if (!withProtected) return void (await guard(() => bring(null)));
  const done = await dialogs.ask({
    title: t('oldTitle'),
    text: t('oldPasswordText'),
    fields: [{ key: 'secret', label: t('legacySecret'), kind: 'password' }],
    confirm: t('import'),
    act: (values) => bring(values.secret ?? ''),
  });
  if (!done) await api.oldCancel();
}

// Protected notes

const same = (values: Record<string, string>) => {
  if (values.password !== values.again) throw { code: 'mismatch' };
  return values.password ?? '';
};

const twice = (): Field[] => [
  { key: 'password', label: t('newPassword'), kind: 'password' },
  { key: 'again', label: t('repeatPassword'), kind: 'password' },
];

const hintField = (value = ''): Field => ({ key: 'hint', label: t('hintOptional'), optional: true, max: 120, value });

/** The hint, for the questions that ask the password. */
const hintLine = () => (app.vault.hint ? { more: { label: t('showHint'), read: async () => (await api.vaultHint()) ?? '' } } : {});

const showCode = (code: string | null) =>
  code ? dialogs.ask({ title: t('codeTitle'), text: t('codeText'), code, confirm: t('codeDone'), cancel: null }) : Promise.resolve(true);

/** Asks what is needed to use protected notes: a new password the first time, then the password. */
export async function openVault(): Promise<boolean> {
  if (app.vault.unlocked) return true;
  let opened: Vault | null = null;
  if (!app.vault.configured) {
    await dialogs.ask({
      title: t('setupTitle'),
      text: t('setupText'),
      fields: [...twice(), hintField()],
      confirm: t('create'),
      act: async (values) => {
        opened = await api.vaultSetup(same(values), values.hint ?? '');
        await app.vaultChanged(opened);
      },
    });
    await showCode((opened as Vault | null)?.code ?? null);
    return app.vault.unlocked;
  }
  if (app.vault.device && app.device && (await unlockWithDevice(true))) return true;
  await dialogs.ask({
    title: t('unlockNotes'),
    fields: [{ key: 'password', label: t('password'), kind: 'password' }],
    confirm: t('unlock'),
    ...hintLine(),
    act: (values) => unlock(values.password ?? ''),
  });
  return app.vault.unlocked;
}

export async function unlock(password: string): Promise<void> {
  await app.vaultChanged(await api.vaultUnlock(password));
}

export async function unlockWithDevice(quiet = false): Promise<boolean> {
  try {
    await app.vaultChanged(await api.vaultUnlockDevice(t('helloReason'), t('cancel')));
    return true;
  } catch (error) {
    if (!quiet) toasts.say(problem(error));
    return false;
  }
}

export async function lock(): Promise<void> {
  menus.close();
  app.searching = false;
  await guard(async () => {
    await app.saver.flush();
    await app.vaultChanged(await api.vaultLock());
    toasts.say(t('lockedNow'));
  });
}

export const toggleLock = () => (app.vault.unlocked ? lock() : openVault());

export async function recover(): Promise<void> {
  let opened: Vault | null = null;
  await dialogs.ask({
    title: t('recoverTitle'),
    text: t('recoverText'),
    fields: [{ key: 'code', label: t('recoverCode') }, ...twice(), hintField()],
    confirm: t('recover'),
    act: async (values) => {
      opened = await api.vaultRecover(values.code ?? '', same(values), values.hint ?? '');
      await app.vaultChanged(opened);
    },
  });
  await showCode((opened as Vault | null)?.code ?? null);
}

export async function changePassword(): Promise<void> {
  if (!app.vault.configured) return void openVault();
  const done = await dialogs.ask({
    title: t('changePassword'),
    fields: [{ key: 'old', label: t('oldPassword'), kind: 'password' }, ...twice(), hintField()],
    confirm: t('changePassword'),
    ...hintLine(),
    act: async (values) => app.vaultChanged(await api.vaultChange(values.old ?? '', same(values), values.hint ?? '')),
  });
  if (done) toasts.say(t('passwordChanged'));
}

/** Sets, changes or removes the words that help to remember the password. */
export async function setHint(): Promise<void> {
  const now = (await guard(api.vaultHint)) ?? '';
  let left = false;
  const done = await dialogs.ask({
    title: t('hint'),
    text: t('hintText'),
    fields: [{ key: 'password', label: t('password'), kind: 'password' }, { ...hintField(now), label: t('hint') }],
    confirm: t('save'),
    act: async (values) => {
      const vault = await api.vaultSetHint(values.password ?? '', values.hint ?? '');
      left = vault.status.hint;
      app.vault = vault.status;
    },
  });
  if (done) toasts.say(t(left ? 'hintSaved' : 'hintRemoved'));
}

/** Gives the protected notes back in the clear and forgets the password. */
export async function removePassword(): Promise<void> {
  const ids = app.notes.filter((n) => n.protected).map((n) => n.id);
  const done = await dialogs.ask({
    title: t('removePasswordAsk'),
    text: t('removePasswordText', { n: ids.length }),
    fields: [{ key: 'password', label: t('password'), kind: 'password' }],
    confirm: t('removePassword'),
    danger: true,
    ...hintLine(),
    act: async (values) => {
      await app.saver.flush();
      await app.vaultChanged(await api.vaultRemove(values.password ?? ''));
      await app.reread(ids);
    },
  });
  if (done) toasts.say(t('passwordRemoved'));
}

export async function newCode(): Promise<void> {
  let code: string | null = null;
  await dialogs.ask({
    title: t('newCode'),
    text: t('newCodeText'),
    fields: [{ key: 'password', label: t('password'), kind: 'password' }],
    confirm: t('newCode'),
    act: async (values) => {
      const vault = await api.vaultNewCode(values.password ?? '');
      code = vault.code;
      await app.vaultChanged(vault);
    },
  });
  await showCode(code);
}

/** Protects the notes, or takes the protection away when all of them have it. */
export async function protect(notes: Note[]): Promise<void> {
  menus.close();
  if (!notes.length) return toasts.say(t('selectFirst'));
  if (!(await openVault())) return;
  const on = !notes.every((n) => n.protected);
  if (!on) {
    const sure = await dialogs.ask({ title: t('unprotectAsk'), text: t('unprotectText'), confirm: t('unprotect') });
    if (!sure) return;
  }
  await guard(async () => {
    await app.saver.flush();
    const ids = notes.filter((n) => n.protected !== on).map((n) => n.id);
    app.merge(await api.protect(ids, on));
    await app.reread(ids);
    toasts.say(ids.length === 1 ? t(on ? 'protectedDone' : 'unprotectedDone') : t(on ? 'protectedMany' : 'unprotectedMany', { n: ids.length }));
  });
}

export async function setDevice(on: boolean): Promise<void> {
  if (on && !(await openVault())) return;
  await guard(async () => app.vaultChanged(await api.vaultDevice(on)));
}

export async function setHidden(hide: boolean): Promise<void> {
  if (!(await openVault())) return;
  await guard(async () => {
    await app.saver.flush();
    await app.vaultChanged(await api.vaultHide(hide));
  });
}

// The archive

export async function backup(): Promise<void> {
  app.searching = false;
  await guard(async () => {
    await app.saver.flush();
    if (await api.backupCreate(`Markdown MkII ${isoDay(Date.now())}.mkii`)) toasts.say(t('backupDone'));
  });
}

async function restart(): Promise<void> {
  app.close();
  app.settingsOpen = false;
  const { first } = await app.start();
  if (first) await welcomeNote();
}

export async function restoreBackup(): Promise<void> {
  const yes = await dialogs.ask({ title: t('restoreAsk'), text: t('restoreText'), confirm: t('chooseFile') });
  if (!yes) return;
  await guard(async () => {
    await app.saver.flush();
    if (!(await api.backupRestore())) return;
    await restart();
    toasts.say(t('restoreDone'));
  });
}

export async function resetAll(): Promise<void> {
  await dialogs.ask({
    title: t('resetAllAsk'),
    text: t('resetAllText'),
    fields: [{ key: 'word', label: t('resetWord') }],
    confirm: t('deleteForever'),
    danger: true,
    act: async (values) => {
      if (values.word?.trim().toUpperCase() !== t('resetWord')) throw { code: 'word' };
      for (const n of app.notes) app.saver.forget(n.id);
      await api.resetAll();
      await restart();
    },
  });
}

export async function resetSettings(): Promise<void> {
  await app.set({ ...app.defaults, lang: app.settings.lang });
}

// New versions

/** Asks whether there is a newer version. The check at the start is `quiet`: it speaks only when there is one. */
export async function checkUpdate(quiet = false): Promise<void> {
  if (app.updates === 'checking') return;
  app.updates = 'checking';
  try {
    app.update = await api.updateCheck(quiet);
    app.updates = app.update || quiet ? 'unknown' : 'none';
  } catch (error) {
    app.updates = 'unknown';
    if (!quiet) toasts.say(problem(error));
    return;
  }
  if (!app.update) return;
  if (quiet) toasts.say(t('updateFound', { v: app.update.version }), { action: { label: t('see'), run: () => void showUpdate() } });
  else await showUpdate();
}

/** Shows what the new version brings and installs it, or opens its page when the app cannot. */
export async function showUpdate(): Promise<void> {
  const offer = app.update;
  if (!offer) return;
  const notes = offer.notes ? await api.render(offer.notes, app.look).catch(() => null) : null;
  app.downloaded = null;
  await dialogs.ask({
    title: t(offer.beta ? 'updateTitleBeta' : 'updateTitle', { v: offer.version }),
    text: t(!offer.direct ? 'updateByHand' : viewport.mobile ? 'updateTextPhone' : 'updateText'),
    body: notes ? drawn(notes.html, true) : undefined,
    size: 'brief',
    confirm: t(offer.direct ? 'updateNow' : 'openPage'),
    cancel: t('later'),
    status: () => (app.downloaded === null ? t('updateStarting') : t('updateDownloading', { n: app.downloaded })),
    act: async () => {
      if (!offer.direct) return api.updatePage();
      // On Windows the app closes to be replaced: nothing typed may be left behind.
      if (!(await app.saver.flush())) throw { code: 'unsaved' };
      await api.updateInstall((done, total) => (app.downloaded = total ? Math.min(100, Math.floor((done / total) * 100)) : 0));
    },
  });
}

/** The versions to look for. A found one belongs to the old choice. */
export async function setChannel(channel: 'stable' | 'beta'): Promise<void> {
  app.update = null;
  app.updates = 'unknown';
  await app.set({ updateChannel: channel });
}

// Start and end

/** The first note, which shows what the app can do. */
async function welcomeNote(): Promise<void> {
  await app.set({});
  for (const text of welcome(language.current)) {
    const made = await api.create({ text });
    app.merge([made.note]);
  }
}

export async function start(): Promise<void> {
  const { first } = await app.start();
  if (first) await guard(welcomeNote);
  const recent = app.visible.find((n) => !n.protected);
  if (recent && viewport.kind !== 'phone') {
    await app.open(recent.id);
    app.screen = 'list';
  }
  if (first && (await api.oldFind().catch(() => false))) void importOld();
  // After the first moments, which belong to the notes.
  setTimeout(() => void checkUpdate(true), 4000);
}

/** Called when the window is about to close. Returns whether it can. */
export async function leaveApp(): Promise<boolean> {
  if (await app.saver.flush()) return true;
  return dialogs.ask({ title: t('closeUnsavedAsk'), text: t('closeUnsavedText'), confirm: t('closeAnyway'), danger: true });
}

export const windowControls = {
  minimize: () => void getCurrentWindow().minimize(),
  maximize: () => void getCurrentWindow().toggleMaximize(),
  close: () => void getCurrentWindow().close(),
};
