/** The commands of the Rust side, with their types. Errors arrive as `{ code, message }`. */
import { Channel, invoke } from '@tauri-apps/api/core';

import type { Accent } from './gen/Accent';
import type { Hit } from './gen/Hit';
import type { ImportReport } from './gen/ImportReport';
import type { Lang } from './gen/Lang';
import type { Links } from './gen/Links';
import type { NewNote } from './gen/NewNote';
import type { Note } from './gen/Note';
import type { OldArchive } from './gen/OldArchive';
import type { OpenNote } from './gen/OpenNote';
import type { Outline } from './gen/Outline';
import type { Patch } from './gen/Patch';
import type { Rendered } from './gen/Rendered';
import type { Settings } from './gen/Settings';
import type { VaultStatus } from './gen/VaultStatus';
import type { Version } from './gen/Version';

export type { Accent, Hit, ImportReport, Lang, Links, NewNote, Note, OldArchive, OpenNote, Outline, Patch, Rendered, Settings, VaultStatus, Version };
export type { Heading } from './gen/Heading';
export type { NoteRef } from './gen/NoteRef';
export type { State } from './gen/State';
export type { Task } from './gen/Task';

export interface Boot {
  notes: Note[];
  settings: Settings;
  defaults: Settings;
  /** The archive has just been created. */
  first: boolean;
  vault: VaultStatus;
  platform: string;
  device: boolean;
  version: string;
  folder: string;
}

export interface Vault {
  status: VaultStatus;
  notes: Note[];
  code: string | null;
}

export interface Look {
  accent: Accent;
  dark: boolean;
  lang: Lang;
  remoteImages: boolean;
}

/** A version newer than the installed one. */
export interface Offer {
  version: string;
  beta: boolean;
  /** What changed, in Markdown. */
  notes: string;
  /** The app can install it by itself. */
  direct: boolean;
}

export interface Failure {
  code: string;
  message: string;
}

export const api = {
  boot: () => invoke<Boot>('boot'),
  settingsSet: (settings: Settings) => invoke<void>('settings_set', { settings }),

  open: (id: string) => invoke<OpenNote>('note_open', { id }),
  create: (note: NewNote) => invoke<OpenNote>('note_create', { note }),
  save: (id: string, rev: number, text: string) => invoke<Note>('note_save', { id, rev, text }),
  patch: (ids: string[], patch: Patch) => invoke<Note[]>('notes_patch', { ids, patch }),
  remove: (ids: string[]) => invoke<void>('notes_delete', { ids }),
  duplicate: (id: string, title: string) => invoke<Note>('note_duplicate', { id, title }),
  protect: (ids: string[], on: boolean) => invoke<Note[]>('notes_protect', { ids, on }),
  links: (id: string) => invoke<Links>('note_links', { id }),
  versions: (id: string) => invoke<Version[]>('versions', { id }),
  versionText: (id: string, version: number) => invoke<string>('version_text', { id, version }),
  versionRestore: (id: string, version: number) => invoke<OpenNote>('version_restore', { id, version }),
  search: (query: string) => invoke<Hit[]>('search', { query }),
  renameCategory: (from: string, to: string) => invoke<Note[]>('rename_category', { from, to }),
  renameTag: (from: string, to: string) => invoke<Note[]>('rename_tag', { from, to }),

  render: (text: string, look: Look) => invoke<Rendered>('render', { text, look }),
  outline: (text: string) => invoke<Outline>('outline', { text }),
  slides: (text: string, look: Look) => invoke<string[]>('slides', { text, look }),
  tool: (name: 'format' | 'number' | 'toc' | 'sort', text: string, line: number, column: number) =>
    invoke<string>('tool', { name, text, line, column }),
  csvTable: (csv: string) => invoke<string>('csv_table', { csv }),

  touch: () => invoke<void>('touch'),
  vaultSetup: (password: string, hint: string) => invoke<Vault>('vault_setup', { password, hint }),
  vaultUnlock: (password: string) => invoke<Vault>('vault_unlock', { password }),
  vaultUnlockDevice: (reason: string, cancel: string) => invoke<Vault>('vault_unlock_device', { reason, cancel }),
  vaultRecover: (code: string, password: string, hint: string) => invoke<Vault>('vault_recover', { code, password, hint }),
  vaultChange: (old: string, password: string, hint: string) => invoke<Vault>('vault_change', { old, password, hint }),
  vaultHint: () => invoke<string | null>('vault_hint'),
  vaultSetHint: (password: string, hint: string) => invoke<Vault>('vault_set_hint', { password, hint }),
  vaultRemove: (password: string) => invoke<Vault>('vault_remove', { password }),
  vaultNewCode: (password: string) => invoke<Vault>('vault_new_code', { password }),
  vaultLock: () => invoke<Vault>('vault_lock'),
  vaultHide: (hide: boolean) => invoke<Vault>('vault_hide', { hide }),
  vaultDevice: (on: boolean) => invoke<Vault>('vault_device', { on }),

  importFiles: () => invoke<ImportReport | null>('import_files'),
  importFolder: () => invoke<ImportReport | null>('import_folder'),
  importDropped: () => invoke<ImportReport>('import_dropped'),
  attachFiles: (id: string) => invoke<string[]>('attach_files', { id }),
  attachDropped: (id: string) => invoke<string[]>('attach_dropped', { id }),
  attachBytes: (id: string, name: string, data: ArrayBuffer) =>
    invoke<string>('attach_bytes', data, { headers: { 'x-note': encodeURIComponent(id), 'x-name': encodeURIComponent(name) } }),
  fileSave: (id: string) => invoke<boolean>('file_save', { id }),
  exportMarkdown: (ids: string[]) => invoke<boolean>('export_markdown', { ids }),
  exportHtml: (id: string, look: Look, toc: boolean) => invoke<boolean>('export_html', { id, look, toc }),
  backupCreate: (name: string) => invoke<boolean>('backup_create', { name }),
  backupRestore: () => invoke<boolean>('backup_restore'),
  resetAll: () => invoke<void>('reset_all'),

  oldFind: () => invoke<boolean>('old_archive_find'),
  oldPick: (found: boolean) => invoke<OldArchive | null>('old_archive_pick', { found }),
  oldImport: (secret: string | null) => invoke<{ report: ImportReport; notes: Note[] }>('old_archive_import', { secret }),
  oldCancel: () => invoke<void>('old_archive_cancel'),

  updateCheck: (quiet: boolean) => invoke<Offer | null>('update_check', { quiet }),
  updateInstall: (step: (done: number, total: number | null) => void) => {
    const progress = new Channel<{ done: number; total: number | null }>();
    progress.onmessage = ({ done, total }) => step(done, total);
    return invoke<void>('update_install', { progress });
  },
  updatePage: () => invoke<void>('update_page'),

  openUrl: (url: string) => invoke<void>('open_url', { url }),
  share: (title: string, text: string) => invoke<void>('share', { title, text }),
  windowReady: () => invoke<void>('window_ready'),
};
