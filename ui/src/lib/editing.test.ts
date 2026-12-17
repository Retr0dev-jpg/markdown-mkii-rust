import { EditorSelection, EditorState, type TransactionSpec } from '@codemirror/state';
import { describe, expect, it } from 'vitest';

import { block, difference, footnote, insertBlock, link, surround, toggleTask } from './editing';

/** `|` marks the two ends of the selection. */
function state(text: string): EditorState {
  const a = text.indexOf('|');
  const b = text.lastIndexOf('|');
  const at = a === b ? EditorSelection.cursor(a) : EditorSelection.range(a, b - 1);
  return EditorState.create({ doc: text.replaceAll('|', ''), selection: at });
}

function show(s: EditorState): string {
  const { from, to } = s.selection.main;
  const t = s.doc.toString();
  return from === to ? `${t.slice(0, from)}|${t.slice(from)}` : `${t.slice(0, from)}|${t.slice(from, to)}|${t.slice(to)}`;
}

function apply(text: string, change: (s: EditorState) => TransactionSpec): string {
  const s = state(text);
  return show(s.update(change(s)).state);
}

describe('marks', () => {
  const bold = (s: EditorState) => surround(s, '**', '**', 'testo');
  const italic = (s: EditorState) => surround(s, '*', '*', 'testo');

  it('go on and off', () => {
    expect(apply('un |testo| qui', bold)).toBe('un **|testo|** qui');
    expect(apply('un **|testo|** qui', bold)).toBe('un |testo| qui');
    expect(apply('un |**testo**| qui', bold)).toBe('un |testo| qui');
  });

  it('take the word around the cursor, or a placeholder', () => {
    expect(apply('una par|ola', bold)).toBe('una **|parola|**');
    expect(apply('una |', bold)).toBe('una **|testo|**');
  });

  it('do not confuse bold with italics', () => {
    expect(apply('**|testo|**', italic)).toBe('***|testo|***');
    expect(apply('***|testo|***', italic)).toBe('**|testo|**');
  });
});

describe('blocks', () => {
  it('replace one kind with another and turn back', () => {
    expect(apply('## Ti|tolo', (s) => block(s, '# '))).toBe('# Ti|tolo');
    expect(apply('# Ti|tolo', (s) => block(s, '# '))).toBe('Ti|tolo');
    expect(apply('- uno|', (s) => block(s, '- [ ] '))).toBe('- [ ] uno|');
    expect(apply('- [x] uno|', (s) => block(s, '- [ ] '))).toBe('uno|');
  });

  it('number the lines and skip the empty ones', () => {
    expect(apply('|uno\n\ndue|', (s) => block(s, '1. '))).toBe('1. |uno\n\n2. due|');
  });

  it('keep the indentation', () => {
    expect(apply('  - uno|', (s) => block(s, '1. '))).toBe('  1. uno|');
  });
});

describe('insertion', () => {
  it('leaves an empty line around a block', () => {
    expect(apply('te|sto\nsotto', (s) => insertBlock(s, '---'))).toBe('testo\n\n---|\n\nsotto');
    expect(apply('|', (s) => insertBlock(s, '---'))).toBe('---|\n');
    expect(apply('sopra\n|', (s) => insertBlock(s, '---'))).toBe('sopra\n\n---|\n');
  });

  it('selects what must be changed', () => {
    expect(apply('|', (s) => insertBlock(s, '$$\nx\n$$', 'x'))).toBe('$$\n|x|\n$$\n');
  });

  it('makes links from text and from addresses', () => {
    expect(apply('|qui|', (s) => link(s, 'testo'))).toBe('[qui](|https://|)');
    expect(apply('|https://a.it|', (s) => link(s, 'testo'))).toBe('[|testo|](https://a.it)');
  });

  it('numbers footnotes', () => {
    expect(apply('uno[^1] due|\n\n[^1]: a', footnote)).toBe('uno[^1] due[^2]\n\n[^1]: a\n[^2]: |');
    expect(apply('uno[^1] due|\n\n[^1]: a\n', footnote)).toBe('uno[^1] due[^2]\n\n[^1]: a\n[^2]: |');
    expect(apply('uno|', footnote)).toBe('uno[^1]\n\n[^1]: |');
  });
});

describe('tasks', () => {
  const tick = (text: string, line: number) => {
    const s = EditorState.create({ doc: text });
    const change = toggleTask(s, line);
    return change && s.update(change).state.doc.toString();
  };

  it('are ticked on their own line', () => {
    expect(tick('- [ ] a\n> 1. [x] b', 0)).toBe('- [x] a\n> 1. [x] b');
    expect(tick('- [ ] a\n> 1. [x] b', 1)).toBe('- [ ] a\n> 1. [ ] b');
    expect(tick('testo [ ] a', 0)).toBeNull();
    expect(tick('- [ ] a', 7)).toBeNull();
  });
});

describe('difference', () => {
  it('finds the smallest change', () => {
    expect(difference('abcd', 'abXcd')).toEqual({ from: 2, to: 2, insert: 'X' });
    expect(difference('aaa', 'aa')).toEqual({ from: 2, to: 3, insert: '' });
    expect(difference('a', 'a')).toBeNull();
  });
});
