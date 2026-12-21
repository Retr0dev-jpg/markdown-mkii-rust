/**
 * How the parts of the screen come and go. Each transition is decided when it starts, so it knows which way it goes
 * and what the app shows by then. With the setting off, or a system that asks for less motion, nothing moves.
 * The states that change in place, such as a switch, are in `app.css`.
 */
import { cubicOut, quartOut } from 'svelte/easing';
import { slide, type TransitionConfig } from 'svelte/transition';

import { app, type Place, type View } from './app.svelte';
import { dialogs } from './dialog.svelte';

/** Svelte says which way a transition goes when it starts it. Its types leave that out, hence the default. */
type Way = { direction: 'in' | 'out' };
const IN: Way = { direction: 'in' };

const VIEWS: View[] = ['write', 'split', 'read', 'board'];

/** What the app showed before its last change of place, focus or view. Kept by `App.svelte`. */
export const nav = { from: 'list' as Place, view: 'split' as View };

const calm = matchMedia('(prefers-reduced-motion: reduce)');

export const still = (): boolean => !app.settings.animations || calm.matches;

const NONE: TransitionConfig = { duration: 0 };
/** How long a screen of the phone takes to cover the one before. */
const PUSH = 260;

const motion =
  (choose: (leaving: boolean, node: HTMLElement) => TransitionConfig | null) =>
  (node: HTMLElement) =>
  ({ direction }: Way = IN): TransitionConfig =>
    still() ? NONE : (choose(direction === 'out', node) ?? NONE);

const fade = (duration: number): TransitionConfig => ({ duration, easing: cubicOut, css: (t) => `opacity:${t}` });

/** Fades while it arrives from `x` and `y` pixels away. */
const drift = (duration: number, x: number, y: number): TransitionConfig => ({
  duration,
  easing: cubicOut,
  css: (t, u) => `opacity:${t};transform:translate(${u * x}px,${u * y}px)`,
});

/** Travels its whole size: `0, 1` from below, `1, 0` from the right. For sheets and drawers. */
const travel = (duration: number, x: number, y: number): TransitionConfig => ({
  duration,
  easing: quartOut,
  css: (_, u) => `transform:translate(${u * x * 100}%,${u * y * 100}%)`,
});

/** Gives up its room on the left, so what is beside it moves along. `keep` pixels of it stay. */
const fold = (node: HTMLElement, keep = 0): TransitionConfig => {
  const width = node.offsetWidth - keep;
  return { duration: 200, easing: cubicOut, css: (t, u) => `opacity:${t};margin-left:${-u * width}px` };
};

/** A screen of the phone that slides over another. While it moves it stays above what waits under it. */
const cover = (duration: number): TransitionConfig => ({
  duration,
  easing: quartOut,
  css: (_, u) => `transform:translateX(${u * 100}%);z-index:1`,
});

/** Stays as it is while a screen covers it, and goes just before that one stops: by then nothing of it shows. */
const hold: TransitionConfig = { duration: PUSH - 40 };

/** The shade of a question. Only its colour changes, so the question on it is not dimmed with it. */
const dusk = (duration: number): TransitionConfig => ({
  duration,
  easing: cubicOut,
  css: (t) => `background-color:color-mix(in srgb,var(--dim) ${t * 100}%,transparent)`,
});

const phone = () => app.kind === 'tel';
/** On a phone held upright menus and panels are sheets that rise from the bottom. */
const sheets = () => phone() && !(app.mobile && innerHeight <= 480);
/** One of the places of the bar at the bottom of a phone. */
const arrive = () => drift(170, 0, 8);

export const pop = motion((out, node) => {
  if (sheets()) return travel(out ? 180 : 230, 0, 1);
  return out ? fade(90) : drift(130, 0, node.classList.contains('up') ? 6 : -6);
});

/** The shade behind a menu, a panel or the search. */
export const shade = motion((out) => (phone() ? fade(out ? 180 : 230) : out ? null : fade(130)));

// A question that takes the place of another finds the shade already there.
export const dialogShade = motion((out) => ((out ? dialogs.current : dialogs.follows) ? null : dusk(out ? (phone() ? 180 : 100) : phone() ? 230 : 150)));

export const dialog = motion((out) => {
  if (out && dialogs.current) return null;
  if (phone()) return travel(out ? 180 : 240, 0, 1);
  return out ? fade(100) : drift(160, 0, 10);
});

// `translate`, because `transform` keeps the message in the middle.
export const toast = motion((out) => (out ? fade(130) : { duration: 170, easing: cubicOut, css: (t, u) => `opacity:${t};translate:0 ${u * 10}px` }));

/** The search: a box that drops on a wide window, a screen on a phone. It closes at once, so a command never waits. */
export const palette = motion((out) => {
  if (phone()) return out ? (app.place === 'note' ? hold : null) : arrive();
  return out ? null : drift(140, 0, -8);
});

/** The panel of the note: a sheet on a phone, a drawer where there is no room beside the text, else a column. */
export const panel = motion((out) => {
  if (phone()) return travel(out ? 180 : 240, 0, 1);
  if (app.narrow) return travel(out ? 160 : 200, 1, 0);
  return out ? null : drift(150, 10, 0);
});

export const noteScreen = motion((out) => {
  if (phone()) return cover(out ? 220 : PUSH);
  return !out && nav.from === 'settings' ? fade(140) : null;
});

export const listScreen = motion((out, node) => {
  if (phone()) return out ? (app.place === 'note' ? hold : null) : nav.from === 'note' ? null : arrive();
  if (app.kind === 'tab') return out ? null : fade(140);
  if (out) return app.focus && !app.settingsOpen ? fold(node) : null;
  return nav.from === 'settings' ? fade(140) : fold(node);
});

export const sideScreen = motion((out, node) => {
  // The sheet beside it keeps ten pixels from the edge of the window.
  if (app.kind === 'pc') return fold(node, 10);
  return out ? null : phone() ? arrive() : fade(140);
});

export const settingsScreen = motion((out) => (out ? null : phone() ? arrive() : fade(140)));

/** A page of the settings, which on a phone covers the list of the pages. */
export const settingsPage = motion((out) => (phone() ? cover(out ? 220 : PUSH) : null));

/** For what a screen of the phone covers: it waits under it instead of leaving a hole. */
export const covered = motion((out) => (out && phone() && (app.place === 'note' || (app.settingsOpen && app.pageOpen)) ? hold : null));

/** New content in a place that stays: a page of the settings, a tab of the panel. */
export const turn = motion((out) => (out ? null : drift(150, 0, 6)));

/** A pane of the note after a change of view. The editor only fades: it measures itself where it stands. */
export const pane = motion((out, node) => {
  if (out) return null;
  if (node.classList.contains('src')) return fade(130);
  const side = Math.sign(VIEWS.indexOf(app.shown) - VIEWS.indexOf(nav.view)) || 1;
  return drift(150, side * 12, 0);
});

export const row = motion((out) => fade(out ? 110 : 170));

/** Opens and closes in height, pushing what is below. */
export const unfold =
  (node: HTMLElement) =>
  ({ direction }: Way = IN): TransitionConfig =>
    still() ? NONE : slide(node, { duration: direction === 'out' ? 110 : 150, easing: cubicOut });

/** Moves a row of a list to its new place. A row that comes from far away just appears there. */
export function shift(_: Element, { from, to }: { from: DOMRect; to: DOMRect }): TransitionConfig {
  const [x, y] = [from.left - to.left, from.top - to.top];
  if (still() || (!x && !y) || Math.abs(y) > 1200) return NONE;
  return { duration: 200, easing: cubicOut, css: (_t, u) => `transform:translate(${u * x}px,${u * y}px)` };
}

/** Ends at once the leaving of something that is in the way. */
export function hurry(node: HTMLElement): void {
  if (!node.isConnected || !node.inert) return;
  for (const animation of node.getAnimations({ subtree: true })) {
    if (animation.effect?.getComputedTiming().endTime !== Infinity) animation.finish();
  }
  requestAnimationFrame(() => hurry(node));
}
