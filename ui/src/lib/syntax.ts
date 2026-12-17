/** What our Markdown adds to the one of the editor: links between notes, highlights, formulas, tags, front matter. */
import { HighlightStyle } from '@codemirror/language';
import { Tag, tags } from '@lezer/highlight';
import type { BlockContext, InlineContext, Line, MarkdownConfig } from '@lezer/markdown';

const own = { link: Tag.define(), mark: Tag.define(), math: Tag.define(), tag: Tag.define(), meta: Tag.define() };

const code = (c: string) => c.charCodeAt(0);

/** Finds `open … close` on one line, with something between that does not touch the marks. */
function between(cx: InlineContext, pos: number, open: string, close: string): number {
  if (cx.slice(pos, Math.min(cx.end, pos + open.length)) !== open) return -1;
  const rest = cx.slice(pos + open.length, cx.end);
  const end = rest.indexOf(close);
  const inside = rest.slice(0, Math.max(0, end));
  return end > 0 && !inside.includes('\n') && inside.trim() === inside ? pos + open.length + end + close.length : -1;
}

const TAG = /^#[\p{L}\p{N}_][\p{L}\p{N}_/-]*/u;

export const extras: MarkdownConfig = {
  defineNodes: [
    { name: 'NoteLink', style: own.link },
    { name: 'Highlighted', style: own.mark },
    { name: 'Formula', style: own.math },
    { name: 'HashTag', style: own.tag },
    { name: 'FormulaBlock', block: true, style: own.math },
    { name: 'FrontMatter', block: true, style: own.meta },
  ],
  parseInline: [
    {
      name: 'NoteLink',
      before: 'Link',
      parse(cx, next, pos) {
        if (next !== code('[')) return -1;
        const end = between(cx, pos, '[[', ']]');
        return end < 0 ? -1 : cx.addElement(cx.elt('NoteLink', pos, end));
      },
    },
    {
      name: 'Highlighted',
      before: 'Emphasis',
      parse(cx, next, pos) {
        if (next !== code('=')) return -1;
        const end = between(cx, pos, '==', '==');
        return end < 0 ? -1 : cx.addElement(cx.elt('Highlighted', pos, end));
      },
    },
    {
      name: 'Formula',
      before: 'Escape',
      parse(cx, next, pos) {
        if (next !== code('$')) return -1;
        const double = cx.char(pos + 1) === code('$');
        const end = double ? between(cx, pos, '$$', '$$') : between(cx, pos, '$', '$');
        // `5 $ and 6 $` are prices, not formulas.
        if (end < 0 || /\d/.test(cx.slice(end, Math.min(end + 1, cx.end)))) return -1;
        return cx.addElement(cx.elt('Formula', pos, end));
      },
    },
    {
      name: 'HashTag',
      parse(cx, next, pos) {
        if (next !== code('#') || (pos > cx.offset && /[\p{L}\p{N}&/#]/u.test(cx.slice(pos - 1, pos)))) return -1;
        const found = TAG.exec(cx.slice(pos, cx.end));
        if (!found || /^#\d+$/.test(found[0])) return -1;
        return cx.addElement(cx.elt('HashTag', pos, pos + found[0].length));
      },
    },
  ],
  parseBlock: [
    {
      name: 'FrontMatter',
      before: 'HorizontalRule',
      parse(cx: BlockContext, line: Line) {
        if (cx.lineStart !== 0 || line.text.trimEnd() !== '---') return false;
        let to = line.text.length;
        while (cx.nextLine()) {
          to = cx.lineStart + line.text.length;
          if (line.text.trimEnd() === '---') {
            cx.nextLine();
            break;
          }
        }
        cx.addElement(cx.elt('FrontMatter', 0, to));
        return true;
      },
    },
    {
      name: 'FormulaBlock',
      before: 'FencedCode',
      parse(cx: BlockContext, line: Line) {
        if (line.text.slice(line.pos).trim() !== '$$') return false;
        const from = cx.lineStart + line.pos;
        let to = cx.lineStart + line.text.length;
        while (cx.nextLine()) {
          to = cx.lineStart + line.text.length;
          if (line.text.trim() === '$$') {
            cx.nextLine();
            break;
          }
        }
        cx.addElement(cx.elt('FormulaBlock', from, to));
        return true;
      },
      endLeaf: (_cx, line) => line.text.slice(line.pos).trim() === '$$',
    },
  ],
};

/** Class names, so that the colours follow the theme without rebuilding the editor. */
export const colours = HighlightStyle.define([
  { tag: tags.heading, class: 't-h' },
  { tag: [tags.processingInstruction, tags.contentSeparator, tags.comment, own.meta], class: 't-m' },
  { tag: tags.strong, class: 't-b' },
  { tag: tags.emphasis, class: 't-i' },
  { tag: tags.strikethrough, class: 't-x' },
  { tag: tags.monospace, class: 't-c' },
  { tag: [tags.link, tags.url, own.link, own.tag], class: 't-l' },
  { tag: own.mark, class: 't-y' },
  { tag: own.math, class: 't-n' },
  { tag: [tags.keyword, tags.operatorKeyword, tags.modifier, tags.tagName], class: 't-k' },
  { tag: [tags.string, tags.special(tags.string), tags.regexp], class: 't-s' },
  { tag: [tags.number, tags.bool, tags.null, tags.atom], class: 't-n' },
  { tag: [tags.typeName, tags.className, tags.function(tags.variableName), tags.propertyName, tags.attributeName], class: 't-k' },
]);
