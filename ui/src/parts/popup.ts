import { app } from '../lib/app.svelte';

/** A menu: takes the keyboard when it opens, moves with the arrows and gives the keyboard back when it closes. */
export function popup(menu: HTMLElement): { destroy: () => void } {
  let before: HTMLElement | null = null;
  const items = () => [...menu.querySelectorAll<HTMLElement>('.mi')];
  const keydown = (e: KeyboardEvent) => {
    const all = items();
    const at = all.indexOf(document.activeElement as HTMLElement);
    const next = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: all.length - 1 }[e.key];
    if (next !== undefined) {
      e.preventDefault();
      e.stopPropagation();
      all[(next + all.length) % all.length]?.focus();
    } else if (e.key === 'Tab') {
      app.menu = null;
    }
  };
  menu.addEventListener('keydown', keydown);
  // A menu too close to the edge moves back inside.
  const edge = (menu.closest('.sheet') ?? document.body).getBoundingClientRect().right - 8;
  const beyond = menu.getBoundingClientRect().right - edge;
  if (beyond > 0 && app.kind !== 'tel' && !menu.classList.contains('at')) menu.style.translate = `${-Math.ceil(beyond)}px`;
  const back = () => {
    const inside = menu.contains(document.activeElement) || document.activeElement === document.body;
    if (inside && !app.mobile) before?.focus({ preventScroll: true });
  };
  const open = () => {
    if (app.menuClosed === back) return;
    before = document.activeElement as HTMLElement | null;
    app.menuClosed = back;
    // On a phone this would take away the keyboard used to write.
    if (!app.mobile) items()[0]?.focus({ preventScroll: true });
  };
  open();
  // A menu opened again while it was leaving is the same one coming back.
  menu.addEventListener('introstart', open);
  return {
    destroy: () => {
      if (app.menuClosed !== back) return;
      app.menuClosed = null;
      back();
    },
  };
}
