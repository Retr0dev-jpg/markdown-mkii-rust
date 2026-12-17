/** The text editor. One is created for the whole app and follows the open note, so the history survives a change of view. */
import {
  autocompletion,
  closeBrackets,
  closeBracketsKeymap,
  type CompletionContext,
  completionKeymap,
  type CompletionResult,
} from '@codemirror/autocomplete';
import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands';
import { markdown, markdownLanguage } from '@codemirror/lang-markdown';
import { indentUnit, syntaxHighlighting } from '@codemirror/language';
import { languages } from '@codemirror/language-data';
import { closeSearchPanel, openSearchPanel, search, searchKeymap } from '@codemirror/search';
import { Compartment, EditorSelection, EditorState, type Extension, type StateEffect, type TransactionSpec } from '@codemirror/state';
import {
  drawSelection,
  dropCursor,
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  keymap,
  lineNumbers,
  type Panel,
} from '@codemirror/view';
import { showMinimap } from '@replit/codemirror-minimap';
import { flushSync, mount, unmount } from 'svelte';

import Find from '../parts/Find.svelte';
import { difference } from './editing';
import { colours, extras } from './syntax';

export interface EditorLook {
  lineNumbers: boolean;
  currentLine: boolean;
  wrap: boolean;
  closeBrackets: boolean;
  spellcheck: boolean;
  typewriter: boolean;
  minimap: boolean;
  readOnly: boolean;
  touch: boolean;
  label: string;
  lang: string;
}

export interface EditorEvents {
  changed: (text: string) => void;
  moved: (line: number) => void;
  files: (files: File[]) => void;
  titles: () => string[];
  tags: () => string[];
}

interface Kept {
  state: EditorState;
  scroll: StateEffect<unknown>;
}

/** Notes whose history is kept after leaving them. */
const KEPT = 12;

const look = new Compartment();

export class NoteEditor {
  readonly view: EditorView;
  private id: string | null = null;
  private kept = new Map<string, Kept>();
  private current: Extension = [];
  private loading = false;
  private typewriter = false;

  constructor(private events: EditorEvents) {
    this.view = new EditorView({ state: this.fresh('') });
    let height = 0;
    new ResizeObserver(() => {
      const before = height;
      height = this.view.dom.clientHeight;
      // The keyboard of a phone has opened: the line being written must not stay behind it.
      if (before - height > 100 && this.view.hasFocus) {
        this.view.dispatch({ effects: EditorView.scrollIntoView(this.view.state.selection.main.head, { y: 'nearest', yMargin: 12 }) });
      }
    }).observe(this.view.dom);
  }

  get text(): string {
    return this.view.state.doc.toString();
  }

  get selected(): string {
    const { from, to } = this.view.state.selection.main;
    return this.view.state.sliceDoc(from, to);
  }

  /** Where the cursor is, from zero. */
  get place(): { line: number; column: number } {
    const head = this.view.state.selection.main.head;
    const line = this.view.state.doc.lineAt(head);
    return { line: line.number - 1, column: head - line.from };
  }

  /** Shows another note. The history of the last notes is kept while their text is the same. */
  load(id: string, text: string): void {
    this.keep();
    this.id = id;
    this.loading = true;
    const kept = this.kept.get(id);
    if (kept && kept.state.doc.toString() === text) {
      this.view.setState(kept.state);
      this.view.dispatch({ effects: [look.reconfigure(this.current), kept.scroll] });
    } else {
      this.view.setState(this.fresh(text));
      this.view.scrollDOM.scrollTop = 0;
    }
    this.kept.delete(id);
    this.loading = false;
    this.events.moved(this.place.line);
  }

  /** Forgets what is kept of some notes. */
  forget(ids: string[]): void {
    for (const id of ids) this.kept.delete(id);
  }

  /** Takes the text away from the screen and forgets what is kept of `ids`. */
  unload(ids: string[] = []): void {
    this.keep();
    this.id = null;
    this.forget(ids);
    this.loading = true;
    this.view.setState(this.fresh(''));
    this.loading = false;
  }

  private keep(): void {
    if (!this.id) return;
    this.kept.set(this.id, { state: this.view.state, scroll: this.view.scrollSnapshot() });
    const oldest = this.kept.keys().next();
    if (this.kept.size > KEPT && !oldest.done) this.kept.delete(oldest.value);
  }

  apply(change: (state: EditorState) => TransactionSpec | null): void {
    const spec = change(this.view.state);
    if (spec && !this.view.state.readOnly) this.view.dispatch(spec, { scrollIntoView: true, userEvent: 'input' });
  }

  /** Replaces the text with a small change, as if it had been typed. */
  replace(text: string): void {
    const change = difference(this.text, text);
    if (change) this.view.dispatch({ changes: change, userEvent: 'input' });
  }

  insert(text: string): void {
    this.apply((state) => state.replaceSelection(text));
  }

  focus(): void {
    this.view.focus();
  }

  /** While another note is on its way no key reaches this one. */
  set waiting(on: boolean) {
    if (on) this.view.contentDOM.blur();
    this.view.dom.inert = on;
  }

  /** Puts the cursor at the end of a line, counted from zero. */
  cursor(line: number): void {
    const doc = this.view.state.doc;
    this.view.dispatch({ selection: EditorSelection.cursor(doc.line(Math.min(doc.lines, Math.max(1, line + 1))).to) });
  }

  goTo(line: number): void {
    this.cursor(line);
    const { from } = this.view.state.doc.lineAt(this.view.state.selection.main.head);
    this.view.dispatch({ effects: EditorView.scrollIntoView(from, { y: 'start', yMargin: 16 }) });
  }

  find(open = true): void {
    if (open) openSearchPanel(this.view);
    else closeSearchPanel(this.view);
  }

  /** The line at the top of the visible part, with how much of it is above. */
  get top(): number {
    const at = this.view.scrollDOM.scrollTop;
    const block = this.view.lineBlockAtHeight(at);
    const part = Math.min(1, Math.max(0, (at - block.top) / Math.max(1, block.height)));
    return this.view.state.doc.lineAt(block.from).number - 1 + part;
  }

  scrollTo(line: number): void {
    const doc = this.view.state.doc;
    const whole = Math.min(doc.lines - 1, Math.max(0, Math.floor(line)));
    const block = this.view.lineBlockAt(doc.line(whole + 1).from);
    this.view.scrollDOM.scrollTop = block.top + (line - whole) * block.height;
  }

  configure(wanted: EditorLook): void {
    this.typewriter = wanted.typewriter;
    this.current = [
      wanted.lineNumbers ? [lineNumbers(), wanted.currentLine ? highlightActiveLineGutter() : []] : [],
      wanted.currentLine ? highlightActiveLine() : [],
      wanted.wrap ? EditorView.lineWrapping : [],
      wanted.closeBrackets ? closeBrackets() : [],
      // On a touch screen the handles of the system select better than ours.
      wanted.touch ? [] : [drawSelection(), dropCursor()],
      wanted.readOnly ? [EditorState.readOnly.of(true), EditorView.editable.of(false)] : [],
      EditorView.contentAttributes.of({
        'aria-label': wanted.label,
        spellcheck: String(wanted.spellcheck),
        autocorrect: wanted.spellcheck ? 'on' : 'off',
        autocapitalize: 'sentences',
        lang: wanted.lang,
      }),
      EditorView.editorAttributes.of({ class: wanted.typewriter ? 'typewriter' : '' }),
      wanted.minimap
        ? showMinimap.of({
            create: () => ({ dom: Object.assign(document.createElement('div'), { className: 'mini' }) }),
            displayText: 'blocks',
            showOverlay: 'always',
          })
        : [],
    ];
    this.view.dispatch({ effects: look.reconfigure(this.current) });
  }

  private fresh(doc: string): EditorState {
    return EditorState.create({
      doc,
      extensions: [
        look.of(this.current),
        history(),
        indentUnit.of('  '),
        EditorState.tabSize.of(4),
        EditorState.allowMultipleSelections.of(true),
        markdown({ base: markdownLanguage, codeLanguages: languages, extensions: extras }),
        syntaxHighlighting(colours),
        autocompletion({ override: [(context) => this.complete(context)], icons: false }),
        search({ top: true, createPanel }),
        keymap.of([...closeBracketsKeymap, ...defaultKeymap, ...searchKeymap, ...historyKeymap, ...completionKeymap, indentWithTab]),
        EditorView.domEventHandlers({ paste: (event) => this.paste(event) }),
        EditorView.updateListener.of((update) => {
          if (this.loading) return;
          if (update.docChanged) this.events.changed(update.state.doc.toString());
          if (!update.docChanged && !update.selectionSet) return;
          this.events.moved(this.place.line);
          if (this.typewriter && update.view.hasFocus) {
            queueMicrotask(() => {
              const { head } = this.view.state.selection.main;
              this.view.dispatch({ effects: EditorView.scrollIntoView(head, { y: 'center' }) });
            });
          }
        }),
      ],
    });
  }

  private paste(event: ClipboardEvent): boolean {
    const files = [...(event.clipboardData?.files ?? [])];
    // A copy from a word processor has both the text and a picture of it: the text wins.
    if (!files.length || event.clipboardData?.getData('text/plain')) return false;
    event.preventDefault();
    this.events.files(files);
    return true;
  }

  /** Titles after `[[` and tags after `#`. */
  private complete(context: CompletionContext): CompletionResult | null {
    const link = context.matchBefore(/\[\[[^\]\n]*$/);
    if (link) {
      const options = this.events.titles().map((title) => ({
        label: title,
        apply: (view: EditorView, _: unknown, from: number, to: number) => {
          const closed = view.state.sliceDoc(to, to + 2) === ']]';
          view.dispatch({
            changes: { from, to, insert: title + (closed ? '' : ']]') },
            selection: EditorSelection.cursor(from + title.length + 2),
            userEvent: 'input.complete',
          });
        },
      }));
      return { from: link.from + 2, options, validFor: /^[^\]\n]*$/ };
    }
    const tag = context.matchBefore(/(^|\s)#[\p{L}\p{N}_/-]+$/u);
    if (!tag) return null;
    const from = tag.from + tag.text.indexOf('#') + 1;
    return { from, options: this.events.tags().map((label) => ({ label })), validFor: /^[\p{L}\p{N}_/-]*$/u };
  }
}

function createPanel(view: EditorView): Panel {
  const dom = document.createElement('div');
  const panel = mount(Find, { target: dom, props: { view } });
  // The panel is used at once, so its field must be there already.
  flushSync();
  return {
    dom,
    top: true,
    mount: () => panel.focus(),
    update: (update) => panel.changed(update),
    destroy: () => void unmount(panel),
  };
}
