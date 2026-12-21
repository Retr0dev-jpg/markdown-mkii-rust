/** Every command with its name, icon and shortcut. The search, the menus and the settings read this list. */
import { type IconName, menus, viewport } from 'mkii-ui';

import * as act from './actions';
import { app, type Page } from './app.svelte';
import type { Key } from './i18n.svelte';
import { t } from './i18n.svelte';

export interface Command {
  id: string;
  name: Key;
  icon: IconName;
  keys?: string;
  run: () => unknown;
  /** Where the command makes sense. */
  when?: 'note' | 'text' | 'pc';
}

const view = (v: 'write' | 'split' | 'read' | 'board') => () => {
  app.searching = false;
  app.setView(v);
};

const settings = (page: Page) => () => {
  app.searching = false;
  app.page = page;
  app.pageOpen = true;
  app.settingsOpen = true;
};

function panel(): void {
  app.searching = false;
  app.tab = 'versions';
  app.panel = true;
}

function focus(): void {
  app.searching = false;
  menus.close();
  app.focus = !app.focus;
}

export function search(): void {
  menus.close();
  app.searching = true;
}

const only = (run: (note: NonNullable<typeof app.note>) => unknown) => () => app.note && run(app.note);

export const commands: Command[] = [
  { id: 'new', name: 'newNote', icon: 'compose', keys: 'Ctrl+N', run: act.newNote },
  { id: 'daily', name: 'dailyNote', icon: 'cal', run: act.dailyNote },
  { id: 'meeting', name: 'fromTemplate', icon: 'quote', run: act.meetingNote },
  { id: 'search', name: 'search', icon: 'search', keys: 'Ctrl+P', run: search },
  { id: 'import', name: 'importFiles', icon: 'notes', keys: 'Ctrl+O', run: act.importFiles },
  { id: 'save', name: 'saveNow', icon: 'check', keys: 'Ctrl+S', run: act.saveNow },
  { id: 'write', name: 'viewWrite', icon: 'pen', run: view('write'), when: 'note' },
  { id: 'split', name: 'viewSplit', icon: 'side', run: view('split'), when: 'note' },
  { id: 'read', name: 'viewRead', icon: 'eye', run: view('read'), when: 'note' },
  { id: 'board', name: 'viewBoard', icon: 'board', keys: 'F6', run: () => view(app.view === 'board' ? app.writing : 'board')(), when: 'note' },
  { id: 'slides', name: 'slides', icon: 'eye', keys: 'F7', run: act.slides, when: 'note' },
  { id: 'focus', name: 'focusMode', icon: 'focus', keys: 'F10', run: focus, when: 'pc' },
  { id: 'find', name: 'findReplace', icon: 'search', keys: 'Ctrl+H', run: act.find, when: 'note' },
  { id: 'bold', name: 'bold', icon: 'pen', keys: 'Ctrl+B', run: act.format.bold, when: 'text' },
  { id: 'italic', name: 'italic', icon: 'pen', keys: 'Ctrl+I', run: act.format.italic, when: 'text' },
  { id: 'strike', name: 'strike', icon: 'pen', run: act.format.strike, when: 'text' },
  { id: 'highlight', name: 'highlight', icon: 'pen', run: act.format.highlight, when: 'text' },
  { id: 'link', name: 'link', icon: 'link', keys: 'Ctrl+K', run: act.format.link, when: 'text' },
  { id: 'h1', name: 'h1', icon: 'pen', keys: 'Ctrl+1', run: act.format.h1, when: 'text' },
  { id: 'h2', name: 'h2', icon: 'pen', keys: 'Ctrl+2', run: act.format.h2, when: 'text' },
  { id: 'h3', name: 'h3', icon: 'pen', keys: 'Ctrl+3', run: act.format.h3, when: 'text' },
  { id: 'tasks', name: 'tasks', icon: 'checks', run: act.format.tasks, when: 'text' },
  { id: 'bullets', name: 'bullets', icon: 'list', run: act.format.bullets, when: 'text' },
  { id: 'numbers', name: 'numbers', icon: 'nums', run: act.format.numbers, when: 'text' },
  { id: 'attach', name: 'attachment', icon: 'image', run: act.attach, when: 'text' },
  { id: 'noteLink', name: 'noteLink', icon: 'notes', run: act.format.noteLink, when: 'text' },
  { id: 'table', name: 'table', icon: 'table', run: act.format.table, when: 'text' },
  { id: 'csv', name: 'csvTable', icon: 'table', run: act.csvTable, when: 'text' },
  { id: 'sort', name: 'sortTable', icon: 'table', run: () => act.rewrite('sort'), when: 'text' },
  { id: 'codeBlock', name: 'codeBlock', icon: 'code', run: act.format.codeBlock, when: 'text' },
  { id: 'callout', name: 'callout', icon: 'info', run: act.format.callout, when: 'text' },
  { id: 'formula', name: 'formula', icon: 'sigma', run: act.format.formula, when: 'text' },
  { id: 'diagram', name: 'diagram', icon: 'diagram', run: act.format.diagram, when: 'text' },
  { id: 'toc', name: 'toc', icon: 'list', run: () => act.rewrite('toc'), when: 'text' },
  { id: 'footnote', name: 'footnote', icon: 'foot', run: act.format.footnote, when: 'text' },
  { id: 'dateTime', name: 'dateTime', icon: 'clock', run: act.format.dateTime, when: 'text' },
  { id: 'extract', name: 'extract', icon: 'copy', keys: 'Ctrl+Shift+E', run: act.extract, when: 'text' },
  { id: 'number', name: 'numberHeadings', icon: 'nums', run: () => act.rewrite('number'), when: 'text' },
  { id: 'format', name: 'format', icon: 'pen', keys: 'Ctrl+Shift+I', run: () => act.rewrite('format'), when: 'text' },
  { id: 'duplicate', name: 'duplicate', icon: 'copy', run: only(act.duplicate), when: 'note' },
  { id: 'protect', name: 'protect', icon: 'lock', run: only((n) => act.protect([n])), when: 'note' },
  { id: 'history', name: 'history', icon: 'clock', run: panel, when: 'note' },
  { id: 'lock', name: 'lockNotes', icon: 'lock', run: act.lock },
  { id: 'exportMarkdown', name: 'exportMarkdown', icon: 'share', run: only((n) => act.exportMarkdown([n])), when: 'note' },
  { id: 'exportHtml', name: 'exportHtml', icon: 'share', run: only(act.exportHtml), when: 'note' },
  { id: 'print', name: 'print', icon: 'print', run: act.printNote, when: 'note' },
  { id: 'refresh', name: 'refresh', icon: 'refresh', keys: 'F5', run: () => app.draw(true), when: 'note' },
  { id: 'backup', name: 'backup', icon: 'data', run: act.backup },
  { id: 'settings', name: 'settings', icon: 'sliders', run: settings('look') },
  { id: 'shortcuts', name: 'shortcuts', icon: 'keys', run: settings('keys'), when: 'pc' },
  { id: 'theme', name: 'toggleTheme', icon: 'sun', run: () => app.set({ theme: app.dark ? 'light' : 'dark' }) },
];

export const command = (id: string) => commands.find((c) => c.id === id);

/** The shortcut in use, which the user may have changed or taken away. */
export function shortcut(id: string): string {
  return app.settings.shortcuts[id] ?? command(id)?.keys ?? '';
}

export function available(c: Command): boolean {
  if (c.id === 'print' && !act.canPrint()) return false;
  if (c.id === 'split' && viewport.kind === 'phone') return false;
  if (c.id === 'lock') return app.vault.unlocked;
  if (c.when === 'pc') return viewport.kind === 'pc' && !viewport.mobile;
  // Behind the settings the note is not on the screen.
  if (c.when === 'text') return app.editable && !app.settingsOpen;
  if (c.when === 'note') return app.status === 'ready' && !app.settingsOpen;
  return true;
}

/** The name to show, which for some commands depends on the note. */
export function nameOf(c: Command): string {
  if (c.id === 'protect' && app.note?.protected) return t('unprotect');
  if (c.id === 'focus' && app.focus) return t('leaveFocus');
  if (c.id === 'share' && !viewport.mobile) return t('copyText');
  return t(c.name);
}

/** Runs the command of a shortcut. Returns whether there was one. */
export function press(keys: string, writing: boolean): boolean {
  if (!keys) return false;
  const found = commands.find((c) => shortcut(c.id) === keys);
  if (!found || !available(found) || (found.when === 'text' && !writing)) return false;
  void found.run();
  return true;
}
