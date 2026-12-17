/** The formatting commands, as changes to the state of the editor. They work without a screen, so they can be tested. */
import { type ChangeSpec, EditorSelection, type EditorState, type TransactionSpec } from '@codemirror/state';

/** Adds the marks around each selection, or takes them away when they are already there. */
export function surround(state: EditorState, open: string, close: string, placeholder: string): TransactionSpec {
  return state.changeByRange((range) => {
    const doc = state.doc;
    let { from, to } = range;
    if (range.empty) {
      const word = state.wordAt(from);
      if (word && word.from < from && word.to > from) ({ from, to } = word);
    }
    const back = (n: number) => doc.sliceString(Math.max(0, from - n), from);
    const after = doc.sliceString(to, Math.min(doc.length, to + close.length));
    // `**bold**` also ends with `*`, which must not be read as italics.
    const bold = open === '*' && back(2) === '**' && back(3) !== '***';
    if (back(open.length) === open && after === close && !bold) {
      return {
        changes: [
          { from: from - open.length, to: from },
          { from: to, to: to + close.length },
        ],
        range: EditorSelection.range(from - open.length, to - open.length),
      };
    }
    const text = doc.sliceString(from, to);
    const marked = text.length > open.length + close.length && text.startsWith(open) && text.endsWith(close);
    if (marked && !(open === '*' && text.startsWith('**'))) {
      const inside = text.slice(open.length, text.length - close.length);
      return { changes: { from, to, insert: inside }, range: EditorSelection.range(from, from + inside.length) };
    }
    const inside = text || placeholder;
    const start = from + open.length;
    return { changes: { from, to, insert: open + inside + close }, range: EditorSelection.range(start, start + inside.length) };
  });
}

const PREFIX = /^(\s*)(#{1,6} |[-*+] \[[ xX]\] |[-*+] |\d+[.)] |> )?/;

export type Block = '# ' | '## ' | '### ' | '- ' | '1. ' | '- [ ] ' | '> ' | '';

/** Turns the selected lines into headings, lists or quotes. A second time turns them back. */
export function block(state: EditorState, prefix: Block): TransactionSpec {
  const lines = new Map<number, string>();
  for (const range of state.selection.ranges) {
    const last = state.doc.lineAt(range.to).number;
    for (let n = state.doc.lineAt(range.from).number; n <= last; n++) lines.set(n, state.doc.line(n).text);
  }
  // An empty line between two paragraphs does not become a list item.
  if (lines.size > 1) for (const [n, text] of lines) if (!text.trim()) lines.delete(n);
  const same = (found: string) => (prefix === '1. ' ? /^\d/.test(found) : prefix === '- [ ] ' ? found.includes('[') : found === prefix);
  const off = prefix !== '' && [...lines.values()].every((text) => same(PREFIX.exec(text)?.[2] ?? ''));
  let count = 0;
  const changes: ChangeSpec[] = [];
  for (const [n, text] of lines) {
    const [, indent = '', found = ''] = PREFIX.exec(text) ?? [];
    const start = state.doc.line(n).from + indent.length;
    count += 1;
    changes.push({ from: start, to: start + found.length, insert: off ? '' : prefix === '1. ' ? `${count}. ` : prefix });
  }
  const set = state.changes(changes);
  return { changes: set, selection: state.selection.map(set, 1) };
}

/** Puts a block of text on its own after the line of the cursor. `select` is the part left selected. */
export function insertBlock(state: EditorState, text: string, select?: string): TransactionSpec {
  const line = state.doc.lineAt(state.selection.main.to);
  const empty = !line.text.trim();
  const at = empty ? line.from : line.to;
  const previous = line.number > 1 ? state.doc.line(line.number - 1).text : '';
  const next = line.number < state.doc.lines ? state.doc.line(line.number + 1).text : '';
  const before = empty ? (previous.trim() ? '\n' : '') : '\n\n';
  const after = line.number === state.doc.lines || next.trim() ? '\n' : '';
  const start = at + before.length;
  const found = select ? text.indexOf(select) : -1;
  return {
    changes: { from: at, to: empty ? line.to : at, insert: before + text + after },
    selection:
      found < 0
        ? EditorSelection.cursor(start + text.length)
        : EditorSelection.range(start + found, start + found + (select?.length ?? 0)),
  };
}

/** `[text](address)`: the selection is the address when it looks like one, the text otherwise. */
export function link(state: EditorState, placeholder: string): TransactionSpec {
  return state.changeByRange(({ from, to }) => {
    const text = state.sliceDoc(from, to);
    if (/^(https?:\/\/|mailto:)\S+$/.test(text)) {
      return {
        changes: { from, to, insert: `[${placeholder}](${text})` },
        range: EditorSelection.range(from + 1, from + 1 + placeholder.length),
      };
    }
    const label = text || placeholder;
    const start = from + label.length + 3;
    return { changes: { from, to, insert: `[${label}](https://)` }, range: EditorSelection.range(start, start + 8) };
  });
}

/** Adds a footnote with the first free number, and goes to its text at the end of the note. */
export function footnote(state: EditorState): TransactionSpec {
  const text = state.doc.toString();
  const used = new Set([...text.matchAll(/\[\^(\d+)\]/g)].map((m) => Number(m[1])));
  let n = 1;
  while (used.has(n)) n += 1;
  const at = state.selection.main.to;
  const afterNote = /(^|\n)\[\^[^\]]+\]:[^\n]*\n?$/.test(text);
  const gap = text.endsWith('\n\n') || (afterNote && text.endsWith('\n')) ? '' : afterNote || text.endsWith('\n') ? '\n' : '\n\n';
  const mark = `[^${n}]`;
  const end = `${gap}${mark}: `;
  return {
    changes: [
      { from: at, insert: mark },
      { from: state.doc.length, insert: end },
    ],
    selection: EditorSelection.cursor(state.doc.length + mark.length + end.length),
  };
}

/** Ticks or clears the task written on a line (from zero). */
export function toggleTask(state: EditorState, line: number): TransactionSpec | null {
  if (line < 0 || line >= state.doc.lines) return null;
  const { from, text } = state.doc.line(line + 1);
  const found = /^([\s>]*(?:[-*+]|\d+[.)])\s+\[)([ xX])\]/.exec(text);
  if (!found) return null;
  const at = from + (found[1]?.length ?? 0);
  return { changes: { from: at, to: at + 1, insert: found[2] === ' ' ? 'x' : ' ' } };
}

/** The smallest change that turns one text into another, so the cursor and the history survive. */
export function difference(before: string, after: string): { from: number; to: number; insert: string } | null {
  if (before === after) return null;
  let start = 0;
  const shortest = Math.min(before.length, after.length);
  while (start < shortest && before[start] === after[start]) start += 1;
  let end = 0;
  while (end < shortest - start && before[before.length - 1 - end] === after[after.length - 1 - end]) end += 1;
  return { from: start, to: before.length - end, insert: after.slice(start, after.length - end) };
}
