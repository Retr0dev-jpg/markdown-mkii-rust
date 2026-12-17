/**
 * Puts new HTML on the page touching only the blocks that changed, so pictures do not blink and the page does not
 * jump while writing. The HTML has already been cleaned in Rust.
 */

const PLACES = ['data-l', 'data-t'];

/** What a block looked like when it was drawn, without the line numbers: these change at every new line. */
const drawn = new WeakMap<Node, string>();

const look = (node: Node) =>
  node instanceof Element ? node.outerHTML.replace(/ data-[lt]="\d+"/g, '') : `${node.nodeType}:${node.textContent ?? ''}`;

/** Links without an address are followed by us, so the keyboard must be able to reach them. */
function reachable(node: Node): void {
  if (!(node instanceof Element)) return;
  for (const el of [node, ...node.querySelectorAll('a:not([href]), [data-tag]')]) {
    if (!el.matches('a:not([href]), [data-tag]')) continue;
    el.setAttribute('tabindex', '0');
    el.setAttribute('role', 'link');
  }
}

/** The two blocks are the same except for the lines they come from. */
function move(old: Node, fresh: Node): void {
  if (!(old instanceof Element) || !(fresh instanceof Element)) return;
  const pairs = (root: Element) => [root, ...root.querySelectorAll('[data-l], [data-t]')];
  const [from, to] = [pairs(fresh), pairs(old)];
  from.forEach((el, i) => {
    for (const name of PLACES) {
      const value = el.getAttribute(name);
      if (value !== null) to[i]?.setAttribute(name, value);
    }
  });
}

export function patch(page: HTMLElement, html: string): void {
  const template = document.createElement('template');
  template.innerHTML = html;
  const before = [...page.childNodes];
  const after = [...template.content.childNodes];
  const looks = after.map(look);
  const same = (i: number, j: number) => {
    const [old, fresh] = [before[i], after[j]];
    if (!old || !fresh || drawn.get(old) !== looks[j]) return false;
    move(old, fresh);
    return true;
  };
  const shortest = Math.min(before.length, after.length);
  let start = 0;
  while (start < shortest && same(start, start)) start += 1;
  let end = 0;
  while (end < shortest - start && same(before.length - 1 - end, after.length - 1 - end)) end += 1;
  for (const old of before.slice(start, before.length - end)) old.remove();
  const anchor = before[before.length - end] ?? null;
  for (let j = start; j < after.length - end; j++) {
    const fresh = after[j];
    if (!fresh) continue;
    drawn.set(fresh, looks[j] ?? '');
    reachable(fresh);
    page.insertBefore(fresh, anchor);
  }
}
