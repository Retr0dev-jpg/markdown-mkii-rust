/** What the app shows and the note that is open. Everything the user starts is in `actions.ts`. */
import { api, type Look, type NewNote, type Note, type Offer, type Outline, type Patch, type Settings, type State, type Vault, type VaultStatus } from './api';
import { dialogs, toasts } from './dialog.svelte';
import { NoteEditor } from './editor';
import { language, problem, t } from './i18n.svelte';
import { Saver, type SaveState } from './saver';

export type Section = 'all' | 'favorites' | 'archive' | 'trash' | `cat:${string}` | `tag:${string}`;
export type View = 'write' | 'split' | 'read' | 'board';
export type PanelTab = 'outline' | 'links' | 'versions' | 'details';
export type Page = 'look' | 'editor' | 'writing' | 'preview' | 'export' | 'keys' | 'labels' | 'security' | 'data' | 'about';
export type Menu = 'new' | 'headings' | 'insert' | 'more' | 'card' | 'bulk' | null;
export type Place = 'list' | 'note' | 'library' | 'search' | 'settings';

/** The colours a note can have. The first is none. */
export const COLOURS = ['', 'rosso', 'arancio', 'giallo', 'verde', 'turchese', 'blu', 'viola', 'rosa'] as const;

const NOTHING: Outline = { headings: [], tasks: [], words: 0, chars: 0 };

const code = (error: unknown) => (error as { code?: string } | null)?.code;

const count = (values: string[]) => {
  const found = new Map<string, number>();
  for (const v of values) found.set(v, (found.get(v) ?? 0) + 1);
  return [...found].sort(([a], [b]) => a.localeCompare(b, undefined, { sensitivity: 'base' }));
};

class App {
  ready = $state(false);
  platform = $state('');
  /** Windows Hello or the biometrics of Android exist. */
  device = $state(false);
  version = $state('');
  folder = $state('');
  /** The newer version the last check found. */
  update = $state.raw<Offer | null>(null);
  /** `checking` while GitHub is asked, `none` when it answered that nothing is newer. */
  updates = $state<'unknown' | 'checking' | 'none'>('unknown');
  /** How much of the new version has arrived, from 0 to 100. */
  downloaded = $state<number | null>(null);
  settings = $state<Settings>({} as Settings);
  defaults = {} as Settings;
  vault = $state.raw<VaultStatus>({ configured: false, unlocked: false, hideDetails: false, device: false, hint: false });
  notes = $state.raw<Note[]>([]);

  // The window
  width = $state(innerWidth);
  systemDark = $state(false);
  kind = $derived<'tel' | 'tab' | 'pc'>(this.width < 720 ? 'tel' : this.width < 1100 ? 'tab' : 'pc');
  /** Not enough room for the panel of the note beside the text. */
  narrow = $derived(this.kind === 'pc' ? this.width < 1280 : this.kind === 'tab' && this.width < 1000);
  mobile = $derived(this.platform === 'android' || this.platform === 'ios');
  dark = $derived(this.settings.theme === 'dark' || (this.settings.theme === 'auto' && this.systemDark));
  look = $derived<Look>({
    accent: this.settings.accent,
    dark: this.dark,
    lang: language.current,
    remoteImages: this.settings.remoteImages,
  });

  // Where the user is
  screen = $state<'list' | 'note' | 'library'>('list');
  settingsOpen = $state(false);
  page = $state<Page>('look');
  /** On a phone a page of the settings covers the list of the pages. */
  pageOpen = $state(false);
  /** The command whose shortcut is being chosen: the keys do nothing else. */
  listening = $state<string | null>(null);
  searching = $state(false);
  #menu = $state<Menu>(null);
  /** Gives the keyboard back to where it was before the open menu took it. Set by the menu. */
  menuClosed: (() => void) | null = null;
  panel = $state(false);
  tab = $state<PanelTab>('outline');
  focus = $state(false);
  sideHidden = $state(false);
  slides = $state.raw<string[] | null>(null);
  print = $state('');
  /** What a phone shows: one thing at a time. */
  place = $derived<Place>(this.searching ? 'search' : this.settingsOpen ? 'settings' : this.screen);

  get menu(): Menu {
    return this.#menu;
  }

  set menu(next: Menu) {
    if (next === this.#menu) return;
    // At once: the menu may stay on the screen a moment more, while it leaves.
    this.menuClosed?.();
    this.menuClosed = null;
    this.#menu = next;
  }

  // The list
  section = $state<Section>('all');
  filtering = $state(false);
  query = $state('');
  /** Notes found by the filter, with the words around the match. */
  hits = $state.raw<Map<string, string> | null>(null);
  selecting = $state(false);
  selected = $state.raw<Set<string>>(new Set());
  /** The note under the menu opened from the list, with the place of the pointer. */
  card = $state.raw<{ note: Note; x: number; y: number } | null>(null);

  live = $derived(this.notes.filter((n) => n.state === 'live'));
  categories = $derived(count(this.live.map((n) => n.category).filter(Boolean)));
  tags = $derived(count(this.live.flatMap((n) => n.tags)));
  visible = $derived.by(() => {
    const found = this.notes.filter((n) => this.belongs(n) && (!this.query.trim() || !this.hits || this.hits.has(n.id)));
    return found.sort((a, b) => b.updated - a.updated);
  });

  // The open note
  id = $state<string | null>(null);
  status = $state<'none' | 'ready' | 'locked' | 'failed'>('none');
  text = $state.raw('');
  line = $state(0);
  saving = $state<SaveState>('saved');
  html = $state.raw('');
  outline = $state.raw<Outline>(NOTHING);
  /** The preview could not be drawn. */
  broken = $state(false);
  /** The preview is older than the text, because the live preview is off. */
  stale = $state(false);
  view = $state<View>('split');

  note = $derived(this.notes.find((n) => n.id === this.id) ?? null);
  editable = $derived(this.status === 'ready' && this.note?.state !== 'trash');
  shown = $derived<View>(this.kind === 'tel' && this.view === 'split' ? 'read' : this.view);
  showSource = $derived(this.status === 'ready' && (this.shown === 'write' || this.shown === 'split'));
  showPreview = $derived(this.status === 'ready' && (this.shown === 'read' || this.shown === 'split'));

  readonly saver = new Saver({
    save: (id, rev, text) => api.save(id, rev, text),
    saved: (note) => this.merge([note]),
    orphan: (id, text) => this.rescue(id, text),
    changed: (id, state) => {
      if (id === this.id) this.saving = state;
    },
    failed: (_, error) => toasts.say(code(error) === 'locked' ? t('lockedEdit') : `${t('saveFailed')} ${problem(error)}`),
  });

  readonly editor = new NoteEditor({
    changed: (text) => this.typed(text),
    moved: (line) => (this.line = line),
    files: (files) => void this.attachFiles(files),
    titles: () => this.live.filter((n) => n.id !== this.id && n.title).map((n) => n.title),
    tags: () => this.tags.map(([name]) => name),
  });

  // Filled in by the parts that know how.
  attachFiles: (files: File[]) => Promise<void> = async () => {};
  openTitle: (title: string) => Promise<boolean> = async () => false;
  /** Scrolls text and preview to a line. */
  jump: (line: number) => void = () => {};
  /** The heading to show as soon as the note that is opening is drawn. */
  target: string | null = null;

  private opening = 0;
  private drawing = false;
  private again = false;
  private cost = 0;
  private drawn: { id: string; text: string } | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;
  /** A note created and not written yet: leaving it takes it away. */
  private untouched: { id: string; text: string } | null = null;

  async start(): Promise<{ first: boolean }> {
    const boot = await api.boot();
    Object.assign(this, {
      notes: boot.notes,
      settings: boot.settings,
      defaults: boot.defaults,
      vault: boot.vault,
      platform: boot.platform,
      device: boot.device,
      version: boot.version,
      folder: boot.folder,
      view: boot.settings.view,
    });
    language.set(boot.settings.lang);
    this.ready = true;
    return { first: boot.first };
  }

  belongs(note: Note): boolean {
    switch (this.section) {
      case 'all':
        return note.state === 'live';
      case 'favorites':
        return note.state === 'live' && note.favorite;
      case 'archive':
        return note.state === 'archived';
      case 'trash':
        return note.state === 'trash';
      default: {
        const name = this.section.slice(4);
        return note.state === 'live' && (this.section.startsWith('cat:') ? note.category === name : note.tags.includes(name));
      }
    }
  }

  titleOf(note: Note): string {
    return note.title || t(note.hidden && !this.vault.unlocked ? 'hiddenNote' : 'untitled');
  }

  async set(change: Partial<Settings>): Promise<void> {
    Object.assign(this.settings, change);
    if (change.lang) language.set(change.lang);
    try {
      await api.settingsSet($state.snapshot(this.settings) as Settings);
    } catch (error) {
      toasts.say(problem(error));
    }
  }

  // Notes

  /** Takes in notes that changed, leaving the others as they are. */
  merge(changed: Note[]): void {
    const found = new Map(changed.map((n) => [n.id, n]));
    const list = this.notes.map((n) => {
      const next = found.get(n.id);
      found.delete(n.id);
      return next ?? n;
    });
    this.notes = [...found.values(), ...list];
    for (const n of changed) if (this.saver.pending(n.id) === undefined) this.saver.base(n.id, n.rev);
  }

  async open(id: string): Promise<void> {
    this.menu = null;
    this.searching = false;
    this.settingsOpen = false;
    this.screen = 'note';
    if (this.id === id && (this.status === 'ready' || this.status === 'locked')) {
      this.opening += 1;
      return;
    }
    await this.load(id);
  }

  /** Reads the open note again when it is one of `ids`. Protecting a note, or the opposite, rewrites its links to the
   *  attachments, and a note that was locked may have become readable. */
  async reread(ids: string[]): Promise<void> {
    if (this.id && ids.includes(this.id) && (this.status === 'ready' || this.status === 'locked')) await this.load(this.id);
  }

  /** The note and its text change together: until then what is typed belongs to the note before. */
  private async load(id: string): Promise<void> {
    const turn = ++this.opening;
    try {
      const opened = await api.open(id);
      if (turn !== this.opening) return;
      this.leave(id);
      this.merge([opened.note]);
      this.show(id, this.saver.pending(id) ?? opened.text);
    } catch (error) {
      if (turn !== this.opening) return;
      this.leave(id);
      this.hideText();
      this.id = id;
      this.status = code(error) === 'locked' ? 'locked' : 'failed';
      if (this.status === 'failed') toasts.say(problem(error));
    }
  }

  private show(id: string, text: string): void {
    this.id = id;
    this.saving = this.saver.pending(id) === undefined ? 'saved' : 'pending';
    this.text = text;
    this.status = 'ready';
    this.editor.load(id, text);
    this.html = '';
    this.outline = NOTHING;
    this.drawn = null;
    void this.draw();
  }

  private hideText(ids: string[] = []): void {
    this.editor.unload(ids);
    clearTimeout(this.timer);
    this.text = '';
    this.html = '';
    this.outline = NOTHING;
    this.drawn = null;
    this.broken = false;
    this.stale = false;
    this.slides = null;
    this.print = '';
  }

  /** The open note is about to change: what was typed goes to the archive, an empty note goes away. */
  private leave(next?: string): void {
    const { untouched, id } = this;
    if (id === null || id === next) return;
    this.untouched = null;
    if (untouched && untouched.id === id && this.text === untouched.text) {
      void this.drop(untouched.id);
    } else {
      void this.saver.flush();
    }
  }

  private async drop(id: string): Promise<void> {
    try {
      await api.patch([id], { state: 'trash' });
      await api.remove([id]);
      this.removed([id]);
    } catch {
      // An empty note that stays is not worth a message.
    }
  }

  removed(ids: string[]): void {
    const gone = new Set(ids);
    for (const id of ids) this.saver.forget(id);
    this.notes = this.notes.filter((n) => !gone.has(n.id));
    if (this.id && gone.has(this.id)) this.close();
  }

  close(): void {
    this.leave();
    this.opening += 1;
    this.hideText();
    this.id = null;
    this.status = 'none';
    if (this.kind === 'tel') this.screen = 'list';
  }

  /** Creates a note and opens it ready to write. `line` is where the cursor goes. */
  async create(note: NewNote, line = 0, open = true): Promise<Note | null> {
    this.editor.waiting = open;
    try {
      const made = await api.create(note);
      this.merge([made.note]);
      if (!open) return made.note;
      this.leave();
      this.opening += 1;
      if (!this.belongs(made.note)) this.section = 'all';
      this.query = '';
      this.filtering = false;
      this.settingsOpen = false;
      this.searching = false;
      this.menu = null;
      this.screen = 'note';
      this.show(made.note.id, made.text);
      this.untouched = { id: made.note.id, text: made.text };
      if (this.shown === 'read' || this.shown === 'board') this.view = this.writing;
      this.editor.cursor(line);
      // The editor is put on the page with the next drawing.
      requestAnimationFrame(() => this.editor.focus());
      return made.note;
    } catch (error) {
      toasts.say(problem(error));
      return null;
    } finally {
      this.editor.waiting = false;
    }
  }

  /** The view where the text can be written. */
  get writing(): View {
    return this.kind === 'tel' ? 'write' : 'split';
  }

  setView(view: View): void {
    this.view = view;
    if (view !== 'board') void this.set({ view });
  }

  private typed(text: string): void {
    if (!this.id || this.status !== 'ready') return;
    this.text = text;
    this.saver.edit(this.id, text);
    this.later();
  }

  /** Called when the archive has a newer text than the screen, for example after renaming a tag. */
  async reload(): Promise<void> {
    if (!this.id || this.status !== 'ready') return;
    const id = this.id;
    const opened = await api.open(id);
    if (this.id !== id) return;
    this.merge([opened.note]);
    if (opened.text !== this.text) this.show(id, opened.text);
  }

  /** The note changed or went away while it was being written: the text goes into a new note. */
  private async rescue(id: string, text: string): Promise<void> {
    const old = this.notes.find((n) => n.id === id);
    const made = await api.create({ text, category: old?.category ?? '', tags: old?.tags ?? [], protected: old?.protected ?? false });
    this.merge([made.note]);
    toasts.say(t('savedCopy'));
    if (this.id === id) {
      this.id = made.note.id;
      this.editor.load(made.note.id, this.text);
      if (this.text !== text) this.saver.edit(made.note.id, this.text);
      this.saver.forget(id);
    }
  }

  /** Changes some notes and, with `undo`, offers to put them back. */
  async patch(ids: string[], patch: Patch, undo?: { text: string; state: State }): Promise<void> {
    try {
      await this.saver.flush();
      this.merge(await api.patch(ids, patch));
      if (!undo) return;
      const back = () => void this.patch(ids, { state: undo.state });
      toasts.say(undo.text, { action: { label: t('undo'), run: back } });
    } catch (error) {
      toasts.say(problem(error));
    }
  }

  // Preview

  private later(): void {
    clearTimeout(this.timer);
    // A long note takes longer to draw, so it waits for a longer pause.
    this.timer = setTimeout(() => void this.draw(), Math.min(900, Math.max(90, this.cost * 2)));
  }

  /** Draws the preview when it is on the screen, and in any case reads headings, tasks and words. */
  async draw(force = false): Promise<void> {
    clearTimeout(this.timer);
    if (this.status !== 'ready' || !this.id) return;
    if (this.drawing) {
      this.again = true;
      return;
    }
    const { id, text } = this;
    const draw = this.showPreview && (force || this.settings.live || this.drawn?.id !== id);
    this.drawing = true;
    const start = performance.now();
    const current = () => this.id === id && this.status === 'ready';
    try {
      if (draw) {
        const { html, outline } = await api.render(text, this.look);
        if (current()) {
          Object.assign(this, { html, outline, broken: false, stale: false });
          this.drawn = { id, text };
        }
      } else {
        const outline = await api.outline(text);
        if (current()) {
          this.outline = outline;
          this.stale = !this.settings.live && this.showPreview && this.drawn?.text !== text;
        }
      }
    } catch {
      if (current()) {
        this.html = '';
        this.broken = true;
      }
    } finally {
      this.cost = performance.now() - start;
      this.drawing = false;
      if (this.again) {
        this.again = false;
        this.later();
      }
    }
  }

  // Protected notes

  async vaultChanged(vault: Vault): Promise<void> {
    this.vault = vault.status;
    this.notes = vault.notes;
    if (vault.status.unlocked) {
      await this.saver.flush();
      if (this.id && this.status === 'locked') await this.load(this.id);
    } else {
      this.locked();
    }
  }

  /** Takes away from the screen everything that comes from protected notes. */
  private locked(): void {
    const ids = this.notes.filter((n) => n.protected).map((n) => n.id);
    if (this.note?.protected) {
      this.opening += 1;
      this.hideText(ids);
      this.status = 'locked';
      dialogs.close(false);
    } else {
      this.editor.forget(ids);
    }
    this.hits = null;
    this.query = '';
    this.searching = false;
  }

  // Going back, for the button of Android and for Esc

  canBack = $derived(
    !!dialogs.current ||
      !!this.slides ||
      !!this.menu ||
      this.searching ||
      this.settingsOpen ||
      this.selecting ||
      (this.kind === 'tel' && (this.panel || this.screen !== 'list')),
  );

  back(): boolean {
    if (dialogs.current) dialogs.close(false);
    else if (this.slides) this.slides = null;
    else if (this.menu) this.menu = null;
    else if (this.searching) this.searching = false;
    else if (this.kind === 'tel' && this.panel && !this.settingsOpen) this.panel = false;
    else if (this.settingsOpen && this.kind === 'tel' && this.pageOpen) this.pageOpen = false;
    else if (this.settingsOpen) this.settingsOpen = false;
    else if (this.selecting) this.select(false);
    else if (this.kind === 'tel' && this.screen !== 'list') this.toList();
    else return false;
    return true;
  }

  toList(): void {
    this.leave();
    this.panel = false;
    this.menu = null;
    this.screen = 'list';
  }

  select(on: boolean): void {
    this.selecting = on;
    this.selected = new Set();
  }

  go(section: Section): void {
    this.section = section;
    this.settingsOpen = false;
    this.searching = false;
    this.menu = null;
    this.select(false);
    if (this.kind !== 'pc') this.screen = 'list';
  }
}

export const app = new App();
